using System.Buffers.Binary;
using System.Collections.Concurrent;
using System.IO.Pipes;
using System.Text;
using System.Text.Json.Nodes;
using Exo.Identity;
using ExoCinema.Host;
using ExoCinema.Library;
using ExoCinema.Mpv;
using Microsoft.UI.Dispatching;

namespace ExoCinema.Tests;

[Collection("Shared log")]
public sealed class RuneHostTests
{
    [Fact]
    public async Task NamedPipeHostTransport_frame_codec_roundtrips_utf8_and_enforces_limits()
    {
        var ct = TestContext.Current.CancellationToken;
        using var ms = new MemoryStream();
        var msg1 = Encoding.UTF8.GetBytes("{\"type\":\"ready\",\"hwnd\":12345}");
        var msg2 = Encoding.UTF8.GetBytes("{\"type\":\"mark\",\"what\":\"first-frame\",\"label\":\"caf\u00E9\"}");

        await NamedPipeHostTransport.WriteFrameAsync(ms, msg1, ct);
        await NamedPipeHostTransport.WriteFrameAsync(ms, msg2, ct);
        ms.Position = 0;

        var read1 = await NamedPipeHostTransport.ReadFrameAsync(ms, NamedPipeHostTransport.MaxMessageBytes, ct);
        var read2 = await NamedPipeHostTransport.ReadFrameAsync(ms, NamedPipeHostTransport.MaxMessageBytes, ct);
        var eof = await NamedPipeHostTransport.ReadFrameAsync(ms, NamedPipeHostTransport.MaxMessageBytes, ct);

        Assert.Equal(msg1, read1);
        Assert.Equal(msg2, read2);
        Assert.Null(eof);

        using var zeroFrame = new MemoryStream(new byte[4]);
        await Assert.ThrowsAsync<InvalidDataException>(() =>
            NamedPipeHostTransport.ReadFrameAsync(zeroFrame, 1024, ct));

        var tooLargeHeader = new byte[4];
        BinaryPrimitives.WriteUInt32LittleEndian(tooLargeHeader, 2048);
        using var oversize = new MemoryStream(tooLargeHeader);
        await Assert.ThrowsAsync<InvalidDataException>(() =>
            NamedPipeHostTransport.ReadFrameAsync(oversize, 1024, ct));
    }

    [Fact]
    public async Task NamedPipeHostTransport_serves_bidirectional_framed_json_and_reconnects()
    {
        var ct = TestContext.Current.CancellationToken;
        var pipeName = $"exo-cinema-test-{Guid.NewGuid():N}";
        using var transport = new NamedPipeHostTransport(pipeName);
        var received = new ConcurrentQueue<string>();
        var firstReceived = new TaskCompletionSource<string>(TaskCreationOptions.RunContinuationsAsynchronously);
        var secondReceived = new TaskCompletionSource<string>(TaskCreationOptions.RunContinuationsAsynchronously);
        var count = 0;
        transport.MessageReceived += json =>
        {
            received.Enqueue(json);
            var n = Interlocked.Increment(ref count);
            if (n == 1) firstReceived.TrySetResult(json);
            if (n == 2) secondReceived.TrySetResult(json);
        };
        transport.Start();

        using (var client1 = new NamedPipeClientStream(".", pipeName, PipeDirection.InOut, PipeOptions.Asynchronous))
        {
            await client1.ConnectAsync(3000, ct);
            var outbound = "{\"type\":\"ready\",\"hwnd\":99}";
            await NamedPipeHostTransport.WriteFrameAsync(client1, Encoding.UTF8.GetBytes(outbound), ct);
            var got = await firstReceived.Task.WaitAsync(TimeSpan.FromSeconds(3), ct);
            Assert.Equal(outbound, got);

            var reply = "{\"type\":\"hello\",\"version\":\"2.0.0\"}";
            transport.PostJson(reply);
            var fromHost = await NamedPipeHostTransport.ReadFrameAsync(client1, NamedPipeHostTransport.MaxMessageBytes, ct);
            Assert.NotNull(fromHost);
            Assert.Equal(reply, Encoding.UTF8.GetString(fromHost!));
        }

        using (var client2 = new NamedPipeClientStream(".", pipeName, PipeDirection.InOut, PipeOptions.Asynchronous))
        {
            await client2.ConnectAsync(3000, ct);
            var ping = "{\"type\":\"heartbeat\"}";
            await NamedPipeHostTransport.WriteFrameAsync(client2, Encoding.UTF8.GetBytes(ping), ct);
            var got2 = await secondReceived.Task.WaitAsync(TimeSpan.FromSeconds(3), ct);
            Assert.Equal(ping, got2);
        }

        transport.Detach();
        Assert.Equal(2, received.Count);
    }

    [Fact]
    public void NamedPipeHostTransport_overflow_never_blocks_and_keeps_a_bounded_stream()
    {
        using var transport = new NamedPipeHostTransport($"exo-cinema-test-{Guid.NewGuid():N}");
        var watch = System.Diagnostics.Stopwatch.StartNew();
        for (var i = 0; i < 20_000; i++) transport.PostJson($"{{\"type\":\"prop\",\"name\":\"time-pos\",\"value\":{i}}}");
        watch.Stop();
        Assert.True(watch.ElapsedMilliseconds < 5_000, $"20,000 posts took {watch.ElapsedMilliseconds} ms");
        Assert.True(transport.StreamQueued <= NamedPipeHostTransport.StreamQueueCapacity);
        var frames = 0;
        while (transport.TryTake(out _)) frames++;
        Assert.Equal(NamedPipeHostTransport.StreamQueueCapacity, frames);
    }

    [Fact]
    public void NamedPipeHostTransport_control_frames_leave_ahead_of_a_stream_backlog()
    {
        using var transport = new NamedPipeHostTransport($"exo-cinema-test-{Guid.NewGuid():N}");
        for (var i = 0; i < 300; i++) transport.PostStreamJson($"{{\"type\":\"prop\",\"value\":{i}}}");
        transport.PostPriorityJson("{\"type\":\"heartbeat\"}");
        Assert.True(transport.TryTake(out var first));
        Assert.Equal("{\"type\":\"heartbeat\"}", Encoding.UTF8.GetString(first));
        transport.PostJson("{\"type\":\"reply\",\"ok\":true}");
        Assert.True(transport.TryTake(out var second));
        Assert.Equal("{\"type\":\"reply\",\"ok\":true}", Encoding.UTF8.GetString(second));
        var stream = 0;
        while (transport.TryTake(out _)) stream++;
        Assert.Equal(NamedPipeHostTransport.StreamQueueCapacity, stream);
    }

    [Fact]
    public async Task Win32SingleInstance_roundtrips_args_and_forwards_activation()
    {
        var ct = TestContext.Current.CancellationToken;
        var encoded = Win32SingleInstance.EncodeArgs(["--fullscreen", "sample.mkv"]);
        Assert.Equal(["--fullscreen", "sample.mkv"], Win32SingleInstance.DecodeArgs(encoded));
        Assert.Empty(Win32SingleInstance.DecodeArgs([]));

        var key = $"test.{Guid.NewGuid():N}";
        using var primary = Win32SingleInstance.Acquire(key);
        Assert.True(primary.IsPrimary);

        var received = new TaskCompletionSource<string[]>(TaskCreationOptions.RunContinuationsAsynchronously);
        primary.Activated += forwarded => received.TrySetResult(forwarded);

        using var secondary = Win32SingleInstance.Acquire(key);
        Assert.False(secondary.IsPrimary);
        Assert.True(secondary.TryForwardActivation(["movie.mp4", "--fullscreen"]));

        var args = await received.Task.WaitAsync(TimeSpan.FromSeconds(3), ct);
        Assert.Equal(["movie.mp4", "--fullscreen"], args);
    }

    [Fact]
    public void RuneHostSession_parses_pipe_ui_path_and_launch_args_cleanly()
    {
        var warnings = new List<string>();
        var headless = RuneHostSession.TryParse(
            ["--host-pipe", "custom-pipe-1", "--bounds", "10,20,1280,720", "--fullscreen", "demo.mkv"],
            readEnv: _ => null,
            onWarning: warnings.Add);

        Assert.NotNull(headless);
        Assert.Equal("custom-pipe-1", headless!.PipeName);
        Assert.False(headless.SpawnUi);
        Assert.Null(headless.UiExecutableOverride);
        Assert.Equal("demo.mkv", headless.Launch.Media);
        Assert.Equal(new LaunchBounds(10, 20, 1280, 720), headless.Launch.Bounds);
        Assert.True(headless.Launch.FullScreen);
        Assert.Empty(warnings);

        var invalid = RuneHostSession.TryParse(["--host-pipe=bad/pipe\\name"], readEnv: _ => null, onWarning: warnings.Add);
        Assert.Null(invalid);
        Assert.Single(warnings);

        var envUi = RuneHostSession.TryParse([], readEnv: name => name == "EXO_CINEMA_RUNE_UI_PATH" ? @"C:\fake\exo-cinema-ui.exe" : null);
        Assert.NotNull(envUi);
        Assert.True(envUi!.SpawnUi);
        Assert.StartsWith("exo-cinema-rpc-", envUi.PipeName);
        Assert.Equal(@"C:\fake\exo-cinema-ui.exe", envUi.UiExecutableOverride);

        var explicitUi = RuneHostSession.TryParse(["--rune-ui-path=C:\\ui\\exo-cinema-ui.exe", "clip.mp4"], readEnv: _ => null);
        Assert.NotNull(explicitUi);
        Assert.True(explicitUi!.SpawnUi);
        Assert.Equal(@"C:\ui\exo-cinema-ui.exe", explicitUi.UiExecutableOverride);
        Assert.Equal("clip.mp4", explicitUi.Launch.Media);

        Assert.Equal(
            Path.Combine(@"C:\app", "exo-cinema-ui.exe"),
            RuneHostSession.ResolveUiExecutable(null, @"C:\app", p => p.EndsWith("exo-cinema-ui.exe", StringComparison.OrdinalIgnoreCase)));
        Assert.Null(RuneHostSession.ResolveUiExecutable(null, @"C:\app", _ => false));

        var psi = RuneHostSession.BuildUiStartInfo(@"C:\app\exo-cinema-ui.exe", "pipe-42");
        Assert.Equal(@"C:\app\exo-cinema-ui.exe", psi.FileName);
        Assert.Equal(["--pipe", "pipe-42"], psi.ArgumentList);
        Assert.False(psi.UseShellExecute);
        Assert.True(psi.CreateNoWindow);
    }

    [Fact]
    public void VideoUnderlayWindow_enforces_visibility_bounds_and_z_order_under_rune_hwnd()
    {
        Assert.True(VideoUnderlayWindow.ShouldShow(10, 20, 1920, 1080, playing: true, visible: true, minimized: false));
        Assert.False(VideoUnderlayWindow.ShouldShow(10, 20, 1920, 1080, playing: false, visible: true, minimized: false));
        Assert.False(VideoUnderlayWindow.ShouldShow(10, 20, 1920, 1080, playing: true, visible: false, minimized: false));
        Assert.False(VideoUnderlayWindow.ShouldShow(10, 20, 1920, 1080, playing: true, visible: true, minimized: true));
        Assert.False(VideoUnderlayWindow.ShouldShow(10, 20, 0, 1080, playing: true, visible: true, minimized: false));
        Assert.False(VideoUnderlayWindow.ShouldShow(10, 20, 1920, 0, playing: true, visible: true, minimized: false));

        var posCalls = new List<(IntPtr Hwnd, IntPtr After, int X, int Y, int W, int H, uint Flags)>();
        var showCalls = new List<(IntPtr Hwnd, int Cmd)>();
        var fakeVideoHwnd = new IntPtr(0x1111);
        var fakeRuneHwnd = new IntPtr(0x2222);

        using var underlay = VideoUnderlayWindow.CreateForTest(
            fakeVideoHwnd,
            (h, after, x, y, w, height, flags) => posCalls.Add((h, after, x, y, w, height, flags)),
            (h, cmd) => showCalls.Add((h, cmd)));

        underlay.SyncViewport(fakeRuneHwnd, 100, 200, 1280, 720, playing: true, visible: true, minimized: false);
        Assert.True(underlay.IsShown);
        var pos = Assert.Single(posCalls);
        Assert.Equal(fakeVideoHwnd, pos.Hwnd);
        Assert.Equal(fakeRuneHwnd, pos.After);
        Assert.Equal((100, 200, 1280, 720), (pos.X, pos.Y, pos.W, pos.H));
        Assert.Equal(0x0010u | 0x0040u | 0x4000u, pos.Flags);
        Assert.Empty(showCalls);

        underlay.SyncViewport(fakeRuneHwnd, 100, 200, 1280, 720, playing: true, visible: true, minimized: true);
        Assert.False(underlay.IsShown);
        var hide = Assert.Single(showCalls);
        Assert.Equal((fakeVideoHwnd, 0), hide);

        underlay.SyncViewport(fakeRuneHwnd, 100, 200, 1280, 720, playing: false, visible: true, minimized: false);
        Assert.Single(showCalls);
    }

    [Fact]
    public async Task CinemaHost_handles_ready_viewport_app_profile_sync_and_art_fetch_over_transport()
    {
        var ct = TestContext.Current.CancellationToken;
        var controller = DispatcherQueueController.CreateOnDedicatedThread();
        var transport = new MemoryTransport();
        var posCalls = new List<(IntPtr After, int X, int Y, int W, int H)>();
        var fakeVideo = VideoUnderlayWindow.CreateForTest(
            new IntPtr(0x3333),
            (_, after, x, y, w, h, _) => posCalls.Add((after, x, y, w, h)),
            (_, _) => { });

        var launch = new LaunchArgs("sample.mkv", new LaunchBounds(50, 60, 1600, 900), true);
        using var host = new CinemaHost(launch, controller.DispatcherQueue, fakeVideo, transport, enableMpv: false);
        try
        {
            transport.Inject("{\"type\":\"ready\",\"hwnd\":291}");
            var hello = await transport.WaitForTypeAsync("hello", ct);
            Assert.Equal(AppInfo.Version, (string?)hello["version"]);
            Assert.Equal("sample.mkv", (string?)hello["media"]);
            Assert.True((bool?)hello["fullscreen"]);
            Assert.Equal(0x3333L, (long?)hello["videoHwnd"]);
            Assert.Equal(50, (int?)hello["bounds"]?["x"]);
            Assert.NotNull(hello["appInfo"]);
            Assert.Equal(new IntPtr(291), host.RuneHwnd);

            transport.Inject("{\"type\":\"viewport\",\"x\":12,\"y\":34,\"w\":1000,\"h\":560,\"scale\":1.25,\"playing\":true,\"visible\":true,\"minimized\":false}");
            await WaitUntilAsync(() => posCalls.Count == 1, ct);
            Assert.Equal((new IntPtr(291), 12, 34, 1000, 560), posCalls[0]);

            transport.Inject("{\"type\":\"app\",\"id\":1,\"op\":\"settings\"}");
            var settingsReply = await transport.WaitForReplyAsync(1, ct);
            Assert.True((bool?)settingsReply["ok"]);
            Assert.Equal(AppInfo.Version, (string?)settingsReply["data"]?["version"]);

            transport.Inject("{\"type\":\"app\",\"id\":2,\"op\":\"logs\"}");
            var logsReply = await transport.WaitForReplyAsync(2, ct);
            Assert.True((bool?)logsReply["ok"]);
            Assert.NotNull(logsReply["data"]?["text"]);

            transport.Inject("{\"type\":\"app\",\"id\":3,\"op\":\"profile-save\",\"args\":{\"displayName\":\"Cinema Tester\",\"bio\":\"Synthetic bio\",\"accent\":\"#112233\"}}");
            var savedProfile = await transport.WaitForReplyAsync(3, ct);
            Assert.True((bool?)savedProfile["ok"]);
            Assert.Equal("Cinema Tester", (string?)savedProfile["data"]?["displayName"]);

            transport.Inject("{\"type\":\"app\",\"id\":4,\"op\":\"profile-get\"}");
            var loadedProfile = await transport.WaitForReplyAsync(4, ct);
            Assert.True((bool?)loadedProfile["ok"]);
            Assert.Equal("Cinema Tester", (string?)loadedProfile["data"]?["displayName"]);

            var samplePng = Path.Combine(Path.GetTempPath(), $"exo-cinema-avatar-{Guid.NewGuid():N}.png");
            try
            {
                File.WriteAllBytes(samplePng, [0x89, (byte)'P', (byte)'N', (byte)'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4]);
                var saveWithAvatar = new JsonObject
                {
                    ["type"] = "app",
                    ["id"] = 5,
                    ["op"] = "profile-save",
                    ["args"] = new JsonObject { ["avatarSourcePath"] = samplePng },
                };
                transport.Inject(saveWithAvatar.ToJsonString());
                var avatarSaved = await transport.WaitForReplyAsync(5, ct);
                Assert.True((bool?)avatarSaved["ok"]);
                var avatarPath = (string?)avatarSaved["data"]?["avatarPath"];
                Assert.False(string.IsNullOrWhiteSpace(avatarPath));
                Assert.True(File.Exists(avatarPath!));

                transport.Inject("{\"type\":\"app\",\"id\":6,\"op\":\"profile-avatar-path\"}");
                var avatarPathReply = await transport.WaitForReplyAsync(6, ct);
                Assert.True((bool?)avatarPathReply["ok"]);
                Assert.Equal(avatarPath, (string?)avatarPathReply["data"]?["path"]);
            }
            finally
            {
                try { File.Delete(samplePng); } catch { }
            }

            Directory.CreateDirectory(ArtCache.Dir);
            var fakeArtUrl = $"https://media.example.invalid/Items/{Guid.NewGuid():N}/Images/Primary";
            var cachedArtFile = Path.Combine(ArtCache.Dir, ArtCache.Key(fakeArtUrl));
            try
            {
                File.WriteAllBytes(cachedArtFile, [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]);
                var artFetch = new JsonObject
                {
                    ["type"] = "jf",
                    ["id"] = 7,
                    ["op"] = "art-fetch",
                    ["args"] = new JsonObject { ["url"] = fakeArtUrl },
                };
                transport.Inject(artFetch.ToJsonString());
                var artReply = await transport.WaitForReplyAsync(7, ct);
                Assert.True((bool?)artReply["ok"]);
                Assert.Equal(cachedArtFile, (string?)artReply["data"]?["path"]);
            }
            finally
            {
                try { File.Delete(cachedArtFile); } catch { }
            }

            transport.Inject("{\"type\":\"jf\",\"id\":8,\"op\":\"art-fetch\",\"args\":{}}");
            var missingArt = await transport.WaitForReplyAsync(8, ct);
            Assert.False((bool?)missingArt["ok"]);

            transport.Inject("{\"type\":\"sync-put\",\"itemType\":\"setting\",\"id\":\"material\",\"body\":\"solid\"}");
            transport.Inject("{\"cmd\":\"sync-put\",\"syncType\":\"setting\",\"itemType\":\"setting\",\"id\":\"motion\",\"body\":\"on\"}");
            transport.Inject("{\"type\":\"sync-seed\",\"items\":[{\"type\":\"setting\",\"id\":\"smooth\",\"body\":\"on\"}]}");
            transport.Inject("{\"cmd\":\"app\",\"id\":9,\"op\":\"unknown-op\"}");
            var unknownReply = await transport.WaitForReplyAsync(9, ct);
            Assert.False((bool?)unknownReply["ok"]);

            lock (CinemaHost.SyncedSettings.Items)
            {
                Assert.Equal("solid", (string?)CinemaHost.SyncedSettings.Items.Get("setting", "material")?.Body);
                Assert.Equal("on", (string?)CinemaHost.SyncedSettings.Items.Get("setting", "motion")?.Body);
                Assert.Equal("on", (string?)CinemaHost.SyncedSettings.Items.Get("setting", "smooth")?.Body);
            }

            Assert.Equal("https://getexo.app/privacy", CinemaHost.ResolveAllowedUrl("privacy"));
            Assert.Equal("https://getexo.app/help", CinemaHost.ResolveAllowedUrl("https://getexo.app/help"));
            Assert.Null(CinemaHost.ResolveAllowedUrl("https://evil.example.invalid/phish"));

            var framePath = ScrubStore.WriteFrameFile(77, 12.5, [0xFF, 0xD8, 0xFF, 0xD9]);
            Assert.False(string.IsNullOrWhiteSpace(framePath));
            Assert.True(File.Exists(framePath!));
            ScrubStore.ClearFrameFiles();
            Assert.False(File.Exists(framePath!));

            host.RequestActivate();
            var activate = await transport.WaitForTypeAsync("activate", ct);
            Assert.Equal("activate", (string?)activate["type"]);
        }
        finally
        {
            host.Shutdown();
            await controller.ShutdownQueueAsync().AsTask();
        }
    }

    private static async Task WaitUntilAsync(Func<bool> condition, CancellationToken ct)
    {
        var deadline = DateTime.UtcNow.AddSeconds(3);
        while (!condition())
        {
            if (DateTime.UtcNow >= deadline) throw new TimeoutException("Condition was not satisfied in time.");
            await Task.Delay(15, ct);
        }
    }

    private sealed class MemoryTransport : IHostTransport
    {
        private readonly ConcurrentQueue<JsonObject> _posted = new();
        private readonly SemaphoreSlim _signal = new(0);

        public event Action<string>? MessageReceived;
        public event Action? ClientConnected;
        public event Action? ClientDisconnected;

        public void Start() => ClientConnected?.Invoke();

        public void Inject(string json) => MessageReceived?.Invoke(json);

        public void PostJson(string json)
        {
            if (JsonNode.Parse(json) is JsonObject obj)
            {
                _posted.Enqueue(obj);
                _signal.Release();
            }
        }

        public async Task<JsonObject> WaitForTypeAsync(string expectedType, CancellationToken ct)
        {
            var deadline = DateTime.UtcNow.AddSeconds(5);
            var skipped = new List<JsonObject>();
            try
            {
                while (true)
                {
                    while (_posted.TryDequeue(out var msg))
                    {
                        if ((string?)msg["type"] == expectedType) return msg;
                        skipped.Add(msg);
                    }
                    var remaining = deadline - DateTime.UtcNow;
                    if (remaining <= TimeSpan.Zero) throw new TimeoutException($"Did not receive message of type '{expectedType}'.");
                    await _signal.WaitAsync(remaining, ct);
                }
            }
            finally
            {
                foreach (var s in skipped) _posted.Enqueue(s);
            }
        }

        public async Task<JsonObject> WaitForReplyAsync(int id, CancellationToken ct)
        {
            var deadline = DateTime.UtcNow.AddSeconds(5);
            var skipped = new List<JsonObject>();
            try
            {
                while (true)
                {
                    while (_posted.TryDequeue(out var msg))
                    {
                        if ((string?)msg["type"] == "reply" && (int?)msg["id"] == id) return msg;
                        skipped.Add(msg);
                    }
                    var remaining = deadline - DateTime.UtcNow;
                    if (remaining <= TimeSpan.Zero) throw new TimeoutException($"Did not receive reply for id={id}.");
                    await _signal.WaitAsync(remaining, ct);
                }
            }
            finally
            {
                foreach (var s in skipped) _posted.Enqueue(s);
            }
        }

        public void Detach() => ClientDisconnected?.Invoke();

        public void Dispose()
        {
            Detach();
            _signal.Dispose();
        }
    }
}
