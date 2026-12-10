using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Documents;
using Microsoft.Win32;

namespace JournalDesk;

internal static class SavedOutput
{
    /// <summary>The status is replaced as a unit when the owning view next writes Text.</summary>
    internal static void Show(TextBlock status, string path, string summary)
    {
        string name = Path.GetFileName(path);
        string command = L.T("폴더에서 보기", "Show in folder");
        var reveal = new Hyperlink(new Run(command)) { ToolTip = path, Focusable = true };
        reveal.SetResourceReference(TextElement.ForegroundProperty, "Desk.Link");
        AutomationProperties.SetName(reveal, command + " · " + name);
        reveal.Click += (_, _) =>
        {
            try
            {
                ShowInFolder(path);
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException or COMException or ArgumentException)
            {
                status.Text = L.T("파일 위치를 열 수 없습니다. {0}", "Could not show the file location. {0}", path);
            }
        };
        string copyCommand = L.T("저장 경로 복사", "Copy saved path");
        var copy = new Hyperlink(new Run(copyCommand)) { ToolTip = path, Focusable = true };
        copy.SetResourceReference(TextElement.ForegroundProperty, "Desk.Link");
        AutomationProperties.SetName(copy, copyCommand + " · " + name);
        copy.Click += (_, _) =>
        {
            try
            {
                Clipboard.SetText(path);
            }
            catch (ExternalException)
            {
                copy.ToolTip = L.T("클립보드를 사용할 수 없습니다. 다시 시도해 주세요.", "Clipboard unavailable. Try again.");
            }
        };
        status.Inlines.Clear();
        status.Inlines.Add(reveal);
        status.Inlines.Add(new Run("  ·  "));
        status.Inlines.Add(copy);
        status.Inlines.Add(new Run("   " + summary + "  ·  " + name) { ToolTip = path });
        status.Visibility = Visibility.Visible;
    }

    internal static void RequireNewCsvName(SaveFileDialog dialog)
    {
        dialog.FileOk += (_, args) =>
        {
            if (!File.Exists(dialog.FileName))
                return;
            args.Cancel = true;
            MessageBox.Show(L.T("같은 이름의 파일이 있습니다. 새로운 CSV 파일 이름을 지정해 주세요.",
                "A file with this name already exists. Choose a new CSV file name."),
                dialog.Title, MessageBoxButton.OK, MessageBoxImage.Information);
        };
    }

    // A single absolute shell item and zero children selects the file in its parent folder.
    internal static void ShowInFolder(string path)
    {
        if (!File.Exists(path))
            throw new FileNotFoundException(null, path);
        Marshal.ThrowExceptionForHR(SHParseDisplayName(Path.GetFullPath(path), IntPtr.Zero, out var item, 0, out _));
        try
        {
            Marshal.ThrowExceptionForHR(SHOpenFolderAndSelectItems(item, 0, IntPtr.Zero, 0));
        }
        finally { Marshal.FreeCoTaskMem(item); }
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
    private static extern int SHParseDisplayName(string path, IntPtr context, out IntPtr item, uint attributes, out uint result);

    [DllImport("shell32.dll", ExactSpelling = true)]
    private static extern int SHOpenFolderAndSelectItems(IntPtr item, uint count, IntPtr children, uint flags);
}
