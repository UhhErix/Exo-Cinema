namespace ExoCinema;

internal static class AppCrash
{
    private static readonly string CrashLog = Path.Combine(AppInfo.Data, "crash.log");

    internal static void Write(string where, Exception? e)
    {
        try
        {
            Directory.CreateDirectory(Path.GetDirectoryName(CrashLog)!);
            File.AppendAllText(CrashLog, AppLog.Clean($"{DateTime.Now:yyyy-MM-dd HH:mm:ss} {where}: {AppLog.Trace(e)}\n\n"));
        }
        catch (IOException) { }
        try
        {
            CrashReport.Keep(null, $"{where}: {AppLog.Trace(e)}", AppLog.Shared.Tail(200).Split('\n'), AppInfo.Data);
        }
        catch (Exception) { }
    }
}

#if DEBUG
internal sealed class SmokeTestException(string message) : Exception(message);
#endif
