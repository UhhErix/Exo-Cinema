namespace ExoCinema;

internal static class PrivacyData
{
    internal static IReadOnlyList<string> Delete(string folder)
    {
        var removed = new List<string>();
        var isAppData = string.Equals(
            Path.TrimEndingDirectorySeparator(Path.GetFullPath(folder)),
            Path.TrimEndingDirectorySeparator(Path.GetFullPath(AppInfo.Data)),
            StringComparison.OrdinalIgnoreCase);
        if (isAppData) AppLog.ForgetShared();
        var dir = CrashReport.PendingDir(folder);
        if (Directory.Exists(dir))
        {
            foreach (var file in Directory.GetFiles(dir, "*.json").OrderBy(f => f, StringComparer.Ordinal)) Remove(file, folder, removed);
            try
            {
                Directory.Delete(dir, recursive: false);
                removed.Add(Path.GetRelativePath(folder, dir));
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        }
        foreach (var name in new[] { "reports-state.json", "crash.log", "crash.prev.log", "app.log", "app.prev.log" })
            Remove(Path.Combine(folder, name), folder, removed);
        var cacheDir = Path.Combine(folder, "cache");
        Remove(Path.Combine(cacheDir, "library.json"), folder, removed);
        if (Directory.Exists(cacheDir))
        {
            try
            {
                foreach (var cover in Directory.EnumerateFiles(cacheDir, "now-playing-*.jpg"))
                    Remove(cover, folder, removed);
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        }
        if (isAppData)
        {
            if (Library.ArtCache.SizeOnDisk() > 0) removed.Add(Path.Combine("cache", "art"));
            Library.ArtCache.Clear();
            if (Mpv.ScrubStore.SizeOnDisk() > 0) removed.Add(Path.Combine("cache", "scrub"));
            Mpv.ScrubStore.Clear();
        }
        else
        {
            var art = new Library.ArtStore(Path.Combine(folder, "cache", "art"));
            if (art.Size() > 0) removed.Add(Path.Combine("cache", "art"));
            art.Clear();
        }
        return removed;
    }

    private static void Remove(string path, string folder, List<string> removed)
    {
        try
        {
            if (!File.Exists(path)) return;
            File.Delete(path);
            removed.Add(Path.GetRelativePath(folder, path));
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }
}
