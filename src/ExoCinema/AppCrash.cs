namespace ExoCinema;

internal static class AppCrash
{
    private const long MaxBytes = 512 * 1024;
    private static readonly Lock Gate = new();
    private static readonly string CrashLog = Path.Combine(AppInfo.Data, "crash.log");

    internal static void Write(string where, Exception? e)
    {
        try
        {
            lock (Gate)
            {
                Directory.CreateDirectory(Path.GetDirectoryName(CrashLog)!);
                if (File.Exists(CrashLog) && new FileInfo(CrashLog).Length > MaxBytes)
                {
                    var prev = Path.Combine(Path.GetDirectoryName(CrashLog)!, "crash.prev.log");
                    try { File.Move(CrashLog, prev, overwrite: true); } catch (IOException) { } catch (UnauthorizedAccessException) { }
                }
                File.AppendAllText(CrashLog, AppLog.Clean($"{DateTime.Now:yyyy-MM-dd HH:mm:ss} {where}: {AppLog.Trace(e)}\n\n"));
            }
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { }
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
