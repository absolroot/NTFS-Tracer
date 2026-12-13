if (args is ["--journal-image-pipe"] && Console.IsInputRedirected)
    return await JournalDesk.ImagePipe.RunAsync();
return 2;
