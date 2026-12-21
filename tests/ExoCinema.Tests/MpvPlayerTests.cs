namespace ExoCinema.Tests;

public sealed class MpvPlayerTests
{
    [Fact]
    public void A_failed_start_destroys_the_native_context_before_rethrowing()
    {
        var dir = new DirectoryInfo(AppContext.BaseDirectory);
        while (dir is not null && !File.Exists(Path.Combine(dir.FullName, "src", "ExoCinema", "Mpv", "MpvPlayer.cs"))) dir = dir.Parent;
        Assert.True(dir is not null, "the source folder src/ExoCinema wasn't found beside the tests");

        var source = File.ReadAllText(Path.Combine(dir!.FullName, "src", "ExoCinema", "Mpv", "MpvPlayer.cs"));
        var ctor = source[source.IndexOf("public MpvPlayer(", StringComparison.Ordinal)..source.IndexOf("public void Observe(", StringComparison.Ordinal)];

        Assert.True(ctor.IndexOf("try", StringComparison.Ordinal) < ctor.IndexOf("SetOptionString(_ctx, \"wid\"", StringComparison.Ordinal),
            "setting wid must be inside the try, so its failure is cleaned up");
        var destroy = ctor.IndexOf("MpvNative.TerminateDestroy(_ctx);", StringComparison.Ordinal);
        Assert.True(destroy > ctor.IndexOf("Initialize(_ctx)", StringComparison.Ordinal),
            "a failed initialize must destroy the context created for it");
        Assert.True(destroy > 0 && destroy < ctor.IndexOf("_events.Start()", StringComparison.Ordinal),
            "the context must be destroyed on the failure path, before the event thread starts");
        Assert.True(ctor.IndexOf("_ctx = IntPtr.Zero;", destroy, StringComparison.Ordinal) > destroy,
            "the destroyed context must be cleared");
        Assert.True(ctor.IndexOf("throw;", destroy, StringComparison.Ordinal) > destroy,
            "the failure must still reach the caller, so the retry-and-report path sees it");
    }
}
