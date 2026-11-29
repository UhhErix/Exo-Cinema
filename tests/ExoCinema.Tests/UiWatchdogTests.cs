using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using ExoCinema.Jellyfin;
using ExoCinema.Library;
using ExoCinema.Mpv;

namespace ExoCinema.Tests;

/// <summary>
/// UI freeze watchdog behavior, off-UI-thread library cache ops, buffer hysteresis, serialized mpv command queue,
/// UI activity tracking, and UI/player thread-safety invariants.
/// </summary>
public sealed partial class UiWatchdogTests
{
    [Fact]
    public void Returning_false_from_post_exits_watchdog_cleanly_without_onFreeze()
    {
        var froze = 0;
        using var stop = new CancellationTokenSource();
        var thread = UiWatchdog.Start(
            _ => false,
            () => "idle",
            (_, _) => Interlocked.Increment(ref froze),
            stop.Token);

        Assert.True(thread.Join(UiWatchdog.Every + TimeSpan.FromSeconds(4)), "watchdog kept running after post returned false");
        Assert.Equal(0, froze);
    }

    [Fact]
    public void Returning_false_after_normal_beats_exits_cleanly_without_onFreeze()
    {
        var ticks = 0;
        var froze = 0;
        using var stop = new CancellationTokenSource();
        var thread = UiWatchdog.Start(
            run =>
            {
                if (Interlocked.Increment(ref ticks) <= 2)
                {
                    run();
                    return true;
                }
                return false;
            },
            () => "idle",
            (_, _) => Interlocked.Increment(ref froze),
            stop.Token);

        Assert.True(thread.Join(TimeSpan.FromSeconds(7)), "watchdog kept running after post started returning false");
        Assert.Equal(0, froze);
        Assert.Equal(3, ticks);
    }

    [Fact]
    public async Task Normal_freeze_detection_fires_onFreeze_once_when_post_succeeds_and_stalls()
    {
        var froze = 0;
        var seen = new TaskCompletionSource<(TimeSpan Since, string Running)>(TaskCreationOptions.RunContinuationsAsynchronously);
        Action? pendingBeat = null;
        using var stop = new CancellationTokenSource();
        var thread = UiWatchdog.Start(
            run =>
            {
                Volatile.Write(ref pendingBeat, run);
                return true;
            },
            () => "jf meta",
            (since, running) =>
            {
                Interlocked.Increment(ref froze);
                seen.TrySetResult((since, running));
            },
            stop.Token);

        try
        {
            var hit = await seen.Task.WaitAsync(UiWatchdog.Limit + TimeSpan.FromSeconds(4), TestContext.Current.CancellationToken);
            Assert.True(hit.Since > UiWatchdog.Limit);
            Assert.Equal("jf meta", hit.Running);

            // While still stuck on the same beat, onFreeze must not fire again.
            await Task.Delay(TimeSpan.FromSeconds(1.3), TestContext.Current.CancellationToken);
            Assert.Equal(1, Volatile.Read(ref froze));

            // Completing the beat re-arms cleanly, and Cancel stops the thread promptly.
            Volatile.Read(ref pendingBeat)?.Invoke();
        }
        finally
        {
            stop.Cancel();
            Assert.True(thread.Join(TimeSpan.FromSeconds(3)), "watchdog did not exit after cancellation");
        }
    }

    [Fact]
    public async Task Cancelling_before_limit_exits_promptly_without_firing_onFreeze()
    {
        var froze = 0;
        using var stop = new CancellationTokenSource();
        var thread = UiWatchdog.Start(
            _ => true,
            () => "web tracks",
            (_, _) => Interlocked.Increment(ref froze),
            stop.Token);

        await Task.Delay(TimeSpan.FromMilliseconds(1300), TestContext.Current.CancellationToken);
        stop.Cancel();
        Assert.True(thread.Join(TimeSpan.FromSeconds(2)), "watchdog did not exit promptly on cancellation");
        Assert.Equal(0, froze);
    }

    [Fact]
    public void BufferHysteresis_applies_first_settled_estimate_and_rate_limits_subsequent_updates()
    {
        var tracker = new BufferHysteresis();
        Assert.Equal(StartBuffer.UnknownSeconds, tracker.Wait);
        Assert.False(tracker.Slow);

        // First settled estimate is accepted immediately and logged.
        Assert.True(tracker.TryUpdate(new StartBuffer.Plan(20, false), 10_000, out var wait, out var slow, out var shouldLog));
        Assert.Equal(20, wait);
        Assert.False(slow);
        Assert.True(shouldLog);

        // Small delta (< 3 s) is ignored even after the 5 s interval.
        Assert.False(tracker.TryUpdate(new StartBuffer.Plan(22.9, false), 20_000, out _, out _, out _));

        // Large delta (>= 3 s) within < 5 s with unchanged TooSlow is rate-limited.
        Assert.False(tracker.TryUpdate(new StartBuffer.Plan(30, false), 14_999, out _, out _, out _));

        // Once >= 5 s have passed and delta >= 3 s, the update applies and logs.
        Assert.True(tracker.TryUpdate(new StartBuffer.Plan(30, false), 15_000, out wait, out slow, out shouldLog));
        Assert.Equal(30, wait);
        Assert.False(slow);
        Assert.True(shouldLog);
    }

    [Fact]
    public void BufferHysteresis_suppresses_TooSlow_cap_oscillation_and_allows_real_TooSlow_transitions_immediately()
    {
        var tracker = new BufferHysteresis();

        // Settled at the cap with TooSlow = true (as seen in Exo-Reports #26).
        Assert.True(tracker.TryUpdate(new StartBuffer.Plan(StartBuffer.MaxSeconds, true), 10_000, out var wait, out var slow, out var shouldLog));
        Assert.Equal(StartBuffer.MaxSeconds, wait);
        Assert.True(slow);
        Assert.True(shouldLog);

        // Oscillation just below MaxSeconds (within 3 s hysteresis band) stays TooSlow without firing updates or duplicate logs.
        Assert.False(tracker.TryUpdate(new StartBuffer.Plan(88.5, false), 16_000, out _, out _, out _));
        Assert.False(tracker.TryUpdate(new StartBuffer.Plan(StartBuffer.MaxSeconds, true), 22_000, out _, out _, out _));
        Assert.False(tracker.TryUpdate(new StartBuffer.Plan(87.1, false), 28_000, out _, out _, out _));
        Assert.True(tracker.Slow);
        Assert.Equal(StartBuffer.MaxSeconds, tracker.Wait);

        // Dropping clearly out of the hysteresis band (<= MaxSeconds - 3) clears TooSlow immediately without waiting 5 s.
        Assert.True(tracker.TryUpdate(new StartBuffer.Plan(85, false), 11_000, out wait, out slow, out shouldLog));
        Assert.Equal(85, wait);
        Assert.False(slow);
        Assert.True(shouldLog);

        // Jumping back to TooSlow = true fires immediately even within < 5 s.
        Assert.True(tracker.TryUpdate(new StartBuffer.Plan(StartBuffer.MaxSeconds, true), 12_000, out wait, out slow, out shouldLog));
        Assert.Equal(StartBuffer.MaxSeconds, wait);
        Assert.True(slow);
        Assert.True(shouldLog);
    }

    [Fact]
    public void BufferHysteresis_reset_clears_state_for_next_video()
    {
        var tracker = new BufferHysteresis();
        Assert.True(tracker.TryUpdate(new StartBuffer.Plan(StartBuffer.MaxSeconds, true), 10_000, out _, out _, out _));

        tracker.Reset();
        Assert.Equal(StartBuffer.UnknownSeconds, tracker.Wait);
        Assert.False(tracker.Slow);

        // After Reset, the first settled estimate on the new film applies and logs immediately regardless of timestamps.
        Assert.True(tracker.TryUpdate(new StartBuffer.Plan(StartBuffer.MaxSeconds, true), 10_500, out var wait, out var slow, out var shouldLog));
        Assert.Equal(StartBuffer.MaxSeconds, wait);
        Assert.True(slow);
        Assert.True(shouldLog);
    }

    [Fact]
    public void RunningActivity_tracks_overlapping_operations_and_restores_idle_when_all_finish()
    {
        var current = "start";
        var activity = new RunningActivity(name => current = name);

        var op1 = activity.Begin("jf rows");
        Assert.Equal("jf rows", current);

        var op2 = activity.Begin("web seek");
        Assert.Equal("web seek", current);

        var op3 = activity.Begin("jf play");
        Assert.Equal("jf play", current);

        // Ending an inner op keeps the newest remaining op.
        activity.End(op2);
        Assert.Equal("jf play", current);

        // Ending the newest op falls back to the still-running earlier op (never "idle" prematurely).
        activity.End(op3);
        Assert.Equal("jf rows", current);

        // Ending the last op restores "idle".
        activity.End(op1);
        Assert.Equal("idle", current);
    }

    [Fact]
    public async Task MpvCommandQueue_preserves_fifo_order_off_caller_thread_and_survives_exceptions()
    {
        var errors = new List<Exception>();
        var queue = new MpvCommandQueue(e => { lock (errors) errors.Add(e); });
        var callerThread = Environment.CurrentManagedThreadId;
        var seen = new List<int>();
        var onDifferentThread = true;
        var done = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);

        for (var i = 1; i <= 5; i++)
        {
            var step = i;
            Assert.True(queue.Enqueue(() =>
            {
                if (Environment.CurrentManagedThreadId == callerThread) onDifferentThread = false;
                if (step == 3) throw new InvalidOperationException("synthetic mpv fault");
                seen.Add(step);
                if (step == 5) done.TrySetResult();
            }));
        }

        await done.Task.WaitAsync(TimeSpan.FromSeconds(5), TestContext.Current.CancellationToken);
        queue.Complete();
        await queue.Completion.WaitAsync(TimeSpan.FromSeconds(5), TestContext.Current.CancellationToken);

        Assert.Equal([1, 2, 4, 5], seen);
        Assert.True(onDifferentThread);
        Assert.Single(errors);
        Assert.False(queue.Enqueue(() => { }));
    }

    [Fact]
    public async Task MpvCommandQueue_generation_guard_skips_stale_commands_and_dropPending_stops_cleanly()
    {
        var queue = new MpvCommandQueue();
        using var gate = new ManualResetEventSlim(false);
        var executed = new List<string>();
        var playGen = 1;

        queue.Enqueue(() =>
        {
            gate.Wait(TimeSpan.FromSeconds(5));
            executed.Add("first");
        });

        var staleGen = playGen;
        queue.Enqueue(() => { if (staleGen == Volatile.Read(ref playGen)) executed.Add("stale"); });

        Interlocked.Increment(ref playGen);
        var freshGen = playGen;
        var freshDone = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        queue.Enqueue(() =>
        {
            if (freshGen == Volatile.Read(ref playGen)) executed.Add("fresh");
            freshDone.TrySetResult();
        });

        gate.Set();
        await freshDone.Task.WaitAsync(TimeSpan.FromSeconds(5), TestContext.Current.CancellationToken);

        // Completing with dropPending rejects new items and drops queued backlog on close.
        using var closeGate = new ManualResetEventSlim(false);
        var entered = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        queue.Enqueue(() =>
        {
            entered.TrySetResult();
            closeGate.Wait(TimeSpan.FromSeconds(5));
        });
        await entered.Task.WaitAsync(TimeSpan.FromSeconds(5), TestContext.Current.CancellationToken);
        queue.Enqueue(() => executed.Add("after-close"));

        queue.Complete(dropPending: true);
        Assert.False(queue.Enqueue(() => executed.Add("rejected")));
        closeGate.Set();
        await queue.Completion.WaitAsync(TimeSpan.FromSeconds(5), TestContext.Current.CancellationToken);

        Assert.Equal(["first", "fresh"], executed);
    }

    [Fact]
    public async Task CinemaLibrary_cache_size_and_clear_run_off_caller_thread()
    {
        var folder = Path.Combine(Path.GetTempPath(), "exo-cinema-lib-test-" + Guid.NewGuid().ToString("N"));
        try
        {
            using var allowSize = new ManualResetEventSlim(false);
            using var allowClear = new ManualResetEventSlim(false);
            var sizeOnPool = false;
            var clearOnPool = false;
            var jellyfin = new JellyfinLibrary(new NullPlayer(), new AccountStore(folder), () => GraphicsCard.Unknown);
            var cinema = new CinemaLibrary(
                new NullPlayer(),
                jellyfin,
                () => new Watch.WatchLedger(),
                () =>
                {
                    sizeOnPool = Thread.CurrentThread.IsThreadPoolThread;
                    allowSize.Wait(TimeSpan.FromSeconds(5));
                    return 1234;
                },
                () =>
                {
                    clearOnPool = Thread.CurrentThread.IsThreadPoolThread;
                    allowClear.Wait(TimeSpan.FromSeconds(5));
                    return 56;
                });

            // Start both on a dedicated non-ThreadPool thread so synchronous execution would block and fail IsCompleted.
            var startSize = new TaskCompletionSource<(Task<JsonNode?> Pending, bool WasCompleted)>(TaskCreationOptions.RunContinuationsAsynchronously);
            var startClear = new TaskCompletionSource<(Task<JsonNode?> Pending, bool WasCompleted)>(TaskCreationOptions.RunContinuationsAsynchronously);
            var ui = new Thread(() =>
            {
                var t1 = cinema.HandleAsync("cache-size", null);
                startSize.SetResult((t1, t1.IsCompleted));
                var t2 = cinema.HandleAsync("cache-clear", null);
                startClear.SetResult((t2, t2.IsCompleted));
            }) { IsBackground = true };
            ui.Start();

            var s = await startSize.Task.WaitAsync(TimeSpan.FromSeconds(5), TestContext.Current.CancellationToken);
            var c = await startClear.Task.WaitAsync(TimeSpan.FromSeconds(5), TestContext.Current.CancellationToken);
            Assert.False(s.WasCompleted);
            Assert.False(c.WasCompleted);

            allowSize.Set();
            allowClear.Set();

            var sizeRes = await s.Pending.WaitAsync(TimeSpan.FromSeconds(5), TestContext.Current.CancellationToken);
            var clearRes = await c.Pending.WaitAsync(TimeSpan.FromSeconds(5), TestContext.Current.CancellationToken);
            Assert.Equal(1234, (long?)sizeRes?["bytes"]);
            Assert.Equal(56, (long?)clearRes?["bytes"]);
            Assert.True(sizeOnPool);
            Assert.True(clearOnPool);
            Assert.True(ui.Join(TimeSpan.FromSeconds(2)));
        }
        finally
        {
            if (Directory.Exists(folder)) Directory.Delete(folder, true);
        }
    }

    [Fact]
    public void MainWindow_and_caches_keep_shutdown_reporting_and_thread_safety_invariants()
    {
        var window = Source("MainWindow.xaml.cs");
        var player = Source("MainWindow.Player.cs");
        var sound = Source("MainWindow.Sound.cs");
        var lean = Source("MainWindow.Lean.cs");
        var sharedWeb = Source("MainWindow.SharedWeb.cs");
        var artCache = Source("Library", "ArtCache.cs");

        // 1. Watchdog & timer shutdown in OnClosing.
        var onClosing = window[window.IndexOf("private void OnClosing(", StringComparison.Ordinal)..];
        var cancelIdx = onClosing.IndexOf("_watch.Cancel();", StringComparison.Ordinal);
        Assert.True(cancelIdx > 0 && cancelIdx < onClosing.IndexOf("_log.Write(\"closing\")", StringComparison.Ordinal));
        Assert.Contains("_pageWatch?.Stop();", onClosing);
        Assert.Contains("_watch.Dispose();", onClosing);
        Assert.Contains("DisposePlayerTimers();", onClosing);
        Assert.Contains("_soundWatch?.Dispose();", window);

        // 2. All named CrashReport.Keep headlines in MainWindow.xaml.cs and MainWindow.Player.cs start with their errorType.
        foreach (var src in new[] { window, player })
        {
            foreach (Match m in NamedKeepHeadline().Matches(src))
            {
                var errorType = m.Groups[1].Value;
                var headline = m.Groups[2].Value;
                Assert.True(headline.StartsWith(errorType + ":", StringComparison.Ordinal)
                    || headline.StartsWith("{PageHeartbeat.ErrorType}:", StringComparison.Ordinal),
                    $"Keep({errorType}) headline missing prefix: {headline}");
            }
        }
        Assert.Contains("PageHeartbeat.ErrorType, $\"{PageHeartbeat.ErrorType}:", window);

        // 3. OnMpvEvent does not touch CrashReport.Running or emit premature PlaybackFailed before fallbacks.
        Assert.DoesNotContain("CrashReport.Running = \"mpv", player);
        var keepPlaybackIdx = player.IndexOf("CrashReport.Keep(\"PlaybackFailed\"", StringComparison.Ordinal);
        var ffmpegFallbackIdx = player.IndexOf("Exo's reader couldn't open the video", StringComparison.Ordinal);
        var nextVersionIdx = player.IndexOf("TryNextVersion(", StringComparison.Ordinal);
        Assert.True(keepPlaybackIdx > ffmpegFallbackIdx && keepPlaybackIdx > nextVersionIdx,
            "PlaybackFailed must be reported only after FFmpeg and TryNextVersion fallbacks");

        // 4. OnMpvEventCore offloads video-reconfig -> QueuePicture and OnSoundFormat uses QueueMpv.
        Assert.Contains("QueuePicture();", player);
        Assert.DoesNotContain("OnUi(ApplyDialogue)", player);
        Assert.DoesNotContain("OnUi(WatchSound)", sound);

        // 5. FollowBuffer uses BufferHysteresis rate limiting and hysteresis.
        Assert.Contains("BufferHysteresis", player);
        Assert.Contains("_buffer.TryUpdate(", player);

        // 6. BrowserProcess reads cached _browserProcessId instead of STA COM _core.BrowserProcessId.
        var browserProc = lean[lean.IndexOf("private Process? BrowserProcess()", StringComparison.Ordinal)..];
        browserProc = browserProc[..browserProc.IndexOf('}')];
        Assert.DoesNotContain("BrowserProcessId", browserProc);
        Assert.Contains("_browserProcessId", browserProc);
        Assert.Contains("core.BrowserProcessId", window);

        // 7. Offloaded disk I/O in SharedWeb & ArtCache.
        Assert.Contains("Task.Run(() => CarryLocalStorage", sharedWeb);
        Assert.DoesNotContain("File.ReadAllBytes(", artCache);
        Assert.Contains("WriteCacheFileAsync(", artCache);
    }

    private static string Source(params string[] parts)
    {
        for (var dir = new DirectoryInfo(AppContext.BaseDirectory); dir is not null; dir = dir.Parent)
        {
            var file = Path.Combine([dir.FullName, "src", "ExoCinema", .. parts]);
            if (File.Exists(file)) return File.ReadAllText(file);
        }
        throw new InvalidOperationException("src\\ExoCinema not found above " + AppContext.BaseDirectory);
    }

    [GeneratedRegex(@"CrashReport\.Keep\(\s*""([^""]+)""\s*,\s*\$?""([^""]+)""")]
    private static partial Regex NamedKeepHeadline();

    private sealed class NullPlayer : IPlayerSurface
    {
        public void Play(string url, string? authHeader, double startSeconds, string? title) { }
        public void Stop() { }
    }
}
