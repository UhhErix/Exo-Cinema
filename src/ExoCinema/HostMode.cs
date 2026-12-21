namespace ExoCinema;

public static class HostMode
{
    public const string Refusal = "A test instance changes nothing on this PC.";

    internal static bool TestRun { get; set; }

    public static bool IsDisposable =>
        !TestRun && (AppInfo.OwnData || !string.IsNullOrWhiteSpace(Environment.GetEnvironmentVariable(AppInfo.DataOverrideVariable)));
}
