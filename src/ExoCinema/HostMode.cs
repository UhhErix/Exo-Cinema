namespace ExoCinema;

public static class HostMode
{
    public const string Refusal = "A test instance changes nothing on this PC.";

    private static readonly AsyncLocal<bool?> s_forced = new();

    internal static bool TestRun { get; set; }

    public static bool IsDisposable =>
        s_forced.Value ?? (!TestRun && (AppInfo.OwnData || !string.IsNullOrWhiteSpace(Environment.GetEnvironmentVariable(AppInfo.DataOverrideVariable))));

    internal static IDisposable ForceForTest(bool value)
    {
        var previous = s_forced.Value;
        s_forced.Value = value;
        return new Restore(previous);
    }

    private sealed class Restore(bool? previous) : IDisposable
    {
        public void Dispose() => s_forced.Value = previous;
    }
}
