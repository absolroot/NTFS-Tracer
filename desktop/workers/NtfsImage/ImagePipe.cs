using System.Buffers.Binary;
using System.IO;
using System.Text.Json;
using EvidenceImage;

namespace JournalDesk;

// One request per process. The desktop owns the unpublished destination until it
// has checked the returned files, so cancelling never publishes a partial case.
internal static class ImagePipe
{
    private static readonly JsonSerializerOptions Options = new() { PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower };
    private static readonly (string Key, string Path)[] Artifacts =
        [("journal", @"\$Extend\$UsnJrnl:$J"), ("mft", @"\$MFT"), ("logFile", @"\$LogFile")];

    internal static async Task<int> RunAsync()
    {
        using var input = Console.OpenStandardInput();
        using var output = Console.OpenStandardOutput();
        var header = new byte[5];
        object result;
        try
        {
            await input.ReadExactlyAsync(header.AsMemory(0, 4)).ConfigureAwait(false);
            int length = BinaryPrimitives.ReadInt32LittleEndian(header);
            if (length is < 1 or > 1048576)
                return 2;
            var bytes = new byte[length];
            await input.ReadExactlyAsync(bytes).ConfigureAwait(false);
            using var doc = JsonDocument.Parse(bytes);
            result = await ExecuteAsync(doc.RootElement).ConfigureAwait(false);
        }
        catch (Exception ex) when (ex is IOException or InvalidDataException or ArgumentException or
                                  UnauthorizedAccessException or NotSupportedException or InvalidOperationException or
                                  KeyNotFoundException or JsonException or DllNotFoundException)
        {
            result = new
            {
                error = ex.Message
            };
        }
        var response = JsonSerializer.SerializeToUtf8Bytes(result, Options);
        BinaryPrimitives.WriteInt32LittleEndian(header, response.Length + 1);
        await output.WriteAsync(header).ConfigureAwait(false);
        await output.WriteAsync(response).ConfigureAwait(false);
        await output.FlushAsync().ConfigureAwait(false);
        return 0;
    }

    private static async Task<object> ExecuteAsync(JsonElement request)
    {
        var op = request.GetProperty("op").GetString();
        var path = request.GetProperty("image").GetString() ?? "";
        if (request.GetProperty("version").GetInt32() != 1 || op is not ("image_scan" or "image_extract")
            || !Path.IsPathFullyQualified(path) || !File.Exists(path))
            throw new InvalidDataException("Invalid disk image request.");
        using var session = await JournalImageSession.OpenAsync(path).ConfigureAwait(false);
        var probe = session.Probe;
        var source = new FileInfo(path);
        string Id(ImageVolume v) => FormattableString.Invariant($"{v.Id}/{v.Offset}/{v.Length}/{source.Length}/{source.LastWriteTimeUtc.Ticks}");
        var id = request.GetProperty("volume_id").GetString();
        var selected = id == null ? probe.Volumes.FirstOrDefault(v => v.Artifacts.Contains("journal")) ?? (probe.Volumes.Count == 0 ? null : probe.Volumes[0])
                                  : probe.Volumes.FirstOrDefault(v => Id(v) == id);
        if (selected == null)
            return new
            {
                error = "No matching volume.",
                errorCode = id == null ? "ntfs-missing" : "results-changed"
            };
        var available = Artifacts.Where(a => selected.Artifacts.Contains(a.Key)).ToArray();
        if (op == "image_scan")
        {
            return new
            {
                id = Id(selected),
                probe.Format,
                probe.Warnings,
                unreadEntries = 0,
                entire = false,
                volumes = probe.Volumes.Select(v => new { id = Id(v), v.Label, v.Offset, v.Length }),
                files = available.Select(a => new { a.Path, length = 0, fileReference = 0 })
            };
        }
        var destination = request.GetProperty("destination").GetString() ?? "";
        var wanted = request.GetProperty("chosen").EnumerateArray().Select(entry => entry.GetProperty("path").GetString()).ToArray();
        var keys = available.Where(a => wanted.Contains(a.Path)).Select(a => a.Key).ToArray();
        if (id == null || keys.Length == 0 || keys.Length != wanted.Length || !Path.IsPathFullyQualified(destination)
            || !Directory.Exists(destination) || Directory.EnumerateFileSystemEntries(destination).Any())
            throw new InvalidDataException("Check the selection and the extraction directory.");
        var result = await session.ExtractAsync(selected.Id, destination, keys).ConfigureAwait(false);
        var files = new List<object>();
        foreach (string key in keys)
        {
            var extracted = key switch
            {
                "journal" => result.JournalPath,
                "mft" => result.MftPath,
                _ => result.LogFilePath
            };
            if (extracted == null)
                throw new InvalidDataException("Missing artifact.");
            using var stream = File.OpenRead(extracted);
            var digest = session.GetVerifiedSha256(stream) ?? throw new InvalidDataException("Unverified artifact.");
            files.Add(new
            {
                path = extracted,
                origin = new
                {
                    imagePath = path,
                    volumeOffset = selected.Offset,
                    filePath = Artifacts.Single(a => a.Key == key).Path,
                    fileReference = "",
                    result.ManifestPath,
                    extractedSha256 = digest
                }
            });
        }
        return files;
    }
}
