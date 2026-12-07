namespace ExoCinema;

internal static class PrivacyData
{
    internal static IReadOnlyList<string> Delete(string folder)
    {
        var removed = new List<string>();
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
        foreach (var name in new[] { "reports-state.json", "crash.log", "app.log", "app.prev.log" })
            Remove(Path.Combine(folder, name), folder, removed);
        AppLog.ForgetShared();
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
