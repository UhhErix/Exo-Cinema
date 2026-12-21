namespace ExoCinema;

/// <summary>
/// Files from earlier builds, cleared as the app starts: the browser data a test build kept for an import, the Jellyfin
/// sign-in from before 1.5, and the Exo account's leftovers (its sealed session, its sync copy and this PC's device id for
/// it). Today's jellyfin.json is never one of these.
/// </summary>
internal static class LegacyData
{
    /// <summary>What <see cref="Clear"/> removes under <paramref name="data"/>: these files, and nothing else.</summary>
    internal static string[] Paths(string data) =>
    [
        Path.Combine(data, "import"),
        Path.Combine(data, "accounts.json"),
        Path.Combine(data, "account-session.bin"),
        Path.Combine(data, "account-sync.json"),
        Path.Combine(data, "device-id.txt"),
    ];

    internal static void Clear(string data)
    {
        foreach (var path in Paths(data))
        {
            try
            {
                if (Directory.Exists(path)) Directory.Delete(path, true);
                else File.Delete(path);
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        }
    }
}
