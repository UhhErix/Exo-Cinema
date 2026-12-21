using System.Net;
using System.Text;
using System.Text.Json.Nodes;

namespace ExoCinema.Tests;

[Collection("Shared log")]
public sealed class PrivacyTests
{
    private const string UserName = "Erix";
    private const string Profile = @"C:\Users\Erix";
    private const string Machine = "DESKTOP-K3J9";
    private const string LogLine = "[2026-11-05T19:42:10.1230000Z] WARN Player: could not open the file";

    private static string TempFolder()
    {
        var folder = Path.Combine(Path.GetTempPath(), "exo-cinema-tests", Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(folder);
        return folder;
    }

    private sealed class Restore(Action undo) : IDisposable
    {
        public void Dispose() => undo();
    }

    private sealed class FakeTransport : HttpMessageHandler
    {
        public List<(Uri? Uri, string Body)> Posts { get; } = [];

        protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken ct)
        {
            Posts.Add((request.RequestUri, request.Content is null ? "" : await request.Content.ReadAsStringAsync(ct)));
            return new HttpResponseMessage(HttpStatusCode.Accepted);
        }
    }

    private static IDisposable Isolated(out string folder)
    {
        folder = TempFolder();
        var previous = AppLog.Shared;
        AppLog.Shared = new AppLog(Path.Combine(folder, "app.log"));
        var allows = CrashReport.UserAllows;
        var logs = CrashReport.LogsOn;
        CrashReport.ForgetKeptThisRun();
        CrashReport.UserAllows = true;
        return new Restore(() =>
        {
            AppLog.Shared = previous;
            CrashReport.UserAllows = allows;
            CrashReport.LogsOn = logs;
        });
    }

    private static IDisposable FakeNetwork(FakeTransport transport)
    {
        CrashReport.FakeTransport = () => transport;
        return new Restore(() => CrashReport.FakeTransport = null);
    }

    private static void KeepFile(string folder, CrashReport.Payload payload)
    {
        var dir = CrashReport.PendingDir(folder);
        Directory.CreateDirectory(dir);
        File.WriteAllText(Path.Combine(dir, Guid.NewGuid().ToString("N") + ".json"), CrashReport.ToJson(payload), Encoding.UTF8);
    }

    [Fact]
    public void Reports_on_with_logs_off_carry_an_empty_excerpt_and_nothing_else_changes()
    {
        using var isolated = Isolated(out _);
        CrashReport.LogsOn = false;
        var payload = CrashReport.Build("Playback failed: SmokeTestException", LogLine, "1.6.0", "10.0.26300.0", UserName, Profile, Machine, []);
        Assert.Equal("", payload.Excerpt);
        Assert.Equal("SmokeTestException", payload.ErrorType);
        Assert.Equal("cinema", payload.App);
        Assert.True(CrashReport.Acceptable(payload));
        var body = JsonNode.Parse(CrashReport.ToJson(payload))!.AsObject();
        Assert.Equal("", (string?)body["excerpt"]);
        Assert.Equal("1.6.0", (string?)body["version"]);
    }

    [Fact]
    public async Task The_host_posts_an_empty_excerpt_for_a_report_kept_while_logs_were_on()
    {
        using var _ = Isolated(out var folder);
        var transport = new FakeTransport();
        using var __ = FakeNetwork(transport);
        CrashReport.LogsOn = false;
        KeepFile(folder, new CrashReport.Payload("cinema", "1.6.0", "10.0.26300.0", "PlaybackFailed", "21:21:27.019 mpv: loading failed"));

        Assert.Equal(1, await CrashReport.SendPendingAsync(folder, new DateTime(2026, 11, 5, 12, 0, 0, DateTimeKind.Utc), TestContext.Current.CancellationToken));
        var sent = Assert.Single(transport.Posts);
        Assert.Equal("", (string?)JsonNode.Parse(sent.Body)!["excerpt"]);
        Assert.Equal("PlaybackFailed", (string?)JsonNode.Parse(sent.Body)!["errorType"]);
    }

    [Fact]
    public async Task Both_switches_off_build_no_request()
    {
        using var _ = Isolated(out var folder);
        var transport = new FakeTransport();
        using var __ = FakeNetwork(transport);
        CrashReport.LogsOn = false;
        CrashReport.UserAllows = false;

        CrashReport.Keep("PlaybackFailed", "mpv ended the file with an error", [LogLine], folder, sendNow: true);
        await Task.Delay(150, TestContext.Current.CancellationToken);
        Assert.Empty(transport.Posts);
        Assert.Equal(0, await CrashReport.SendPendingAsync(folder, DateTime.UtcNow, TestContext.Current.CancellationToken));
        Assert.Empty(transport.Posts);
        Assert.Single(Directory.GetFiles(CrashReport.PendingDir(folder), "*.json"));
    }

    [Fact]
    public async Task Logs_on_alone_sends_nothing()
    {
        using var _ = Isolated(out var folder);
        var transport = new FakeTransport();
        using var __ = FakeNetwork(transport);
        CrashReport.LogsOn = true;
        CrashReport.UserAllows = false;

        CrashReport.Keep("PlaybackFailed", "mpv ended the file with an error", [LogLine], folder, sendNow: true);
        await Task.Delay(150, TestContext.Current.CancellationToken);
        Assert.Empty(transport.Posts);
        Assert.Equal(0, await CrashReport.SendPendingAsync(folder, DateTime.UtcNow, TestContext.Current.CancellationToken));
        Assert.Empty(transport.Posts);
    }

    [Fact]
    public async Task Whats_sent_shows_the_pending_report_as_it_would_be_posted_and_the_sent_one_as_posted()
    {
        using var _ = Isolated(out var folder);
        var transport = new FakeTransport();
        using var __ = FakeNetwork(transport);
        var payload = new CrashReport.Payload("cinema", "1.6.0", "10.0.26300.0", "PlaybackFailed", "21:21:27.019 mpv: loading failed");
        KeepFile(folder, payload);

        CrashReport.LogsOn = true;
        var (pending, sent) = CrashReport.WhatsSent(folder);
        Assert.Single(pending);
        Assert.Empty(sent);
        Assert.Contains("mpv: loading failed", pending[0]);

        CrashReport.LogsOn = false;
        (pending, sent) = CrashReport.WhatsSent(folder);
        Assert.Single(pending);
        Assert.Equal("", (string?)JsonNode.Parse(pending[0])!["excerpt"]);

        Assert.Equal(1, await CrashReport.SendPendingAsync(folder, new DateTime(2026, 11, 5, 12, 0, 0, DateTimeKind.Utc), TestContext.Current.CancellationToken));
        (pending, sent) = CrashReport.WhatsSent(folder);
        Assert.Empty(pending);
        Assert.Single(sent);
        var stored = JsonNode.Parse(sent[0])!.AsObject();
        Assert.Equal("", (string?)stored["excerpt"]);
        Assert.Equal("cinema", (string?)stored["app"]);
        Assert.Equal("", (string?)JsonNode.Parse(transport.Posts[0].Body)!["excerpt"]);
    }

    [Fact]
    public void Whats_sent_is_empty_on_a_pc_that_has_sent_nothing()
    {
        using var _ = Isolated(out var folder);
        var (pending, sent) = CrashReport.WhatsSent(folder);
        Assert.Empty(pending);
        Assert.Empty(sent);
    }

    [Fact]
    public void Delete_my_data_removes_the_reports_the_state_and_the_logs_and_leaves_the_sign_in()
    {
        var folder = TempFolder();
        try
        {
            var reports = CrashReport.PendingDir(folder);
            Directory.CreateDirectory(reports);
            File.WriteAllText(Path.Combine(reports, "a.json"), "{}");
            foreach (var name in new[] { "reports-state.json", "crash.log", "app.log", "app.prev.log", "jellyfin.json", "settings.json" })
                File.WriteAllText(Path.Combine(folder, name), "{}");

            var removed = PrivacyData.Delete(folder);

            Assert.False(Directory.Exists(reports));
            foreach (var name in new[] { "reports-state.json", "crash.log", "app.log", "app.prev.log" })
                Assert.False(File.Exists(Path.Combine(folder, name)), name);
            Assert.True(File.Exists(Path.Combine(folder, "jellyfin.json")));
            Assert.True(File.Exists(Path.Combine(folder, "settings.json")));
            Assert.Contains("reports-state.json", removed);
            Assert.Contains("crash.log", removed);
            Assert.Contains("app.log", removed);
            Assert.Contains("app.prev.log", removed);
            Assert.Contains("reports", removed);
            Assert.Contains(removed, name => name.EndsWith("a.json", StringComparison.OrdinalIgnoreCase));
        }
        finally
        {
            try { Directory.Delete(folder, true); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        }
    }

    [Fact]
    public void Delete_my_data_on_a_pc_with_nothing_kept_removes_nothing_and_says_so()
    {
        var folder = TempFolder();
        try
        {
            Assert.Empty(PrivacyData.Delete(folder));
        }
        finally
        {
            try { Directory.Delete(folder, true); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        }
    }

    [Fact]
    public void The_settings_start_with_both_switches_off()
    {
        var settings = new AppSettings();
        Assert.False(settings.ReportsOn);
        Assert.False(settings.LogsOn);
    }
}
