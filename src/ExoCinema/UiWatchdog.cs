using System.Diagnostics;
using System.Threading.Channels;
using ExoCinema.Mpv;

namespace ExoCinema;

/// <summary>
/// Freezes: the UI thread not answering for five seconds. A thread of its own asks the UI thread to answer every second;
/// when the last answer is older than <see cref="Limit"/>, <c>onFreeze</c> is called once for that freeze, with how long
/// it has lasted and what was running (CrashReport.Running). A freeze that ends re-arms the watch.
/// </summary>
internal static class UiWatchdog
{
    public static readonly TimeSpan Limit = TimeSpan.FromSeconds(5);
    public static readonly TimeSpan Every = TimeSpan.FromSeconds(1);

    /// <summary>Whether the UI thread has been silent long enough to call it a freeze.</summary>
    public static bool Stuck(TimeSpan sinceAnswer) => sinceAnswer > Limit;

    private sealed class Beat
    {
        public long Answered = Stopwatch.GetTimestamp();
        public long AskedAt;
        public int Asking;
        public int Reported;
    }

    /// <param name="post">Runs an action on the UI thread (a dispatcher's TryEnqueue), returning false once the dispatcher has shut down.</param>
    /// <param name="running">What the UI thread was doing, by name.</param>
    /// <param name="onFreeze">Called once per freeze, with its length so far.</param>
    public static Thread Start(Func<Action, bool> post, Func<string> running, Action<TimeSpan, string> onFreeze, CancellationToken stop)
    {
        var beat = new Beat();
        var thread = new Thread(() =>
        {
            var lastTick = Stopwatch.GetTimestamp();
            while (!stop.IsCancellationRequested)
            {
                try
                {
                    if (stop.WaitHandle.WaitOne(Every)) return;
                }
                catch (ObjectDisposedException) { return; }
                if (stop.IsCancellationRequested) return;
                var now = Stopwatch.GetTimestamp();
                var wakeJump = Stopwatch.GetElapsedTime(lastTick, now) > Limit;
                lastTick = now;
                if (wakeJump)
                {
                    Volatile.Write(ref beat.AskedAt, now);
                    Volatile.Write(ref beat.Answered, now);
                }
                var justAsked = false;
                if (Interlocked.CompareExchange(ref beat.Asking, 1, 0) == 0)
                {
                    Volatile.Write(ref beat.AskedAt, now);
                    justAsked = true;
                    bool posted;
                    try
                    {
                        posted = post(() =>
                        {
                            Volatile.Write(ref beat.Answered, Stopwatch.GetTimestamp());
                            Volatile.Write(ref beat.Reported, 0);
                            Volatile.Write(ref beat.Asking, 0);
                        });
                    }
                    // The window closed under the watch (its dispatcher is gone, disposed or null): the watch ends.
                    // Nothing thrown here may leave this thread, where it would end the app as a crash.
                    catch (Exception e) when (e is not OutOfMemoryException) { return; }
                    if (!posted) return;
                }
                if (justAsked || stop.IsCancellationRequested || Volatile.Read(ref beat.Asking) == 0) continue;
                var since = Stopwatch.GetElapsedTime(Volatile.Read(ref beat.AskedAt), now);
                if (Stuck(since) && Interlocked.CompareExchange(ref beat.Reported, 1, 0) == 0)
                {
                    if (stop.IsCancellationRequested) return;
                    try { onFreeze(since, running()); }
                    catch (Exception e) when (e is not OutOfMemoryException) { }
                }
            }
        }) { IsBackground = true, Name = "UI watchdog" };
        thread.Start();
        return thread;
    }
}

/// <summary>Tracks active UI operations so overlapping work restores the remaining operation instead of "idle".</summary>
internal sealed class RunningActivity(Action<string> publish)
{
    private readonly Lock _gate = new();
    private readonly List<(long Id, string Name)> _active = [];
    private long _nextId;

    public long Begin(string name)
    {
        lock (_gate)
        {
            var id = ++_nextId;
            _active.Add((id, name));
            publish(name);
            return id;
        }
    }

    public void End(long id)
    {
        lock (_gate)
        {
            for (var i = _active.Count - 1; i >= 0; i--)
            {
                if (_active[i].Id == id)
                {
                    _active.RemoveAt(i);
                    break;
                }
            }
            publish(_active.Count > 0 ? _active[^1].Name : "idle");
        }
    }
}

/// <summary>
/// Single-consumer FIFO command queue backed by <see cref="Channel{T}"/> for off-UI libmpv work.
/// </summary>
internal sealed class MpvCommandQueue
{
    private readonly Channel<Action> _channel =
        Channel.CreateUnbounded<Action>(new UnboundedChannelOptions
        {
            SingleReader = true,
            AllowSynchronousContinuations = false,
        });
    private readonly Action<Exception>? _onError;
    private readonly Task _consumer;
    private volatile bool _closed;
    private volatile bool _dropPending;

    public MpvCommandQueue(Action<Exception>? onError = null)
    {
        _onError = onError;
        _consumer = Task.Run(RunAsync);
    }

    public bool Enqueue(Action work) => !_closed && _channel.Writer.TryWrite(work);

    public void Complete(bool dropPending = false)
    {
        _closed = true;
        if (dropPending) _dropPending = true;
        _channel.Writer.TryComplete();
    }

    public bool Wait(int millisecondsTimeout)
    {
        try { return _consumer.Wait(millisecondsTimeout); }
        catch (AggregateException) { return true; }
    }

    public Task Completion => _consumer;

    private async Task RunAsync()
    {
        await foreach (var work in _channel.Reader.ReadAllAsync().ConfigureAwait(false))
        {
            if (_dropPending) break;
            try { work(); }
            catch (Exception e) when (e is not OutOfMemoryException) { _onError?.Invoke(e); }
        }
    }
}

/// <summary>
/// Hysteresis and rate limiting for <see cref="StartBuffer.Plan"/> updates: after the first settled estimate, wait at
/// least <see cref="UpdateIntervalMs"/> between updates unless <c>TooSlow</c> changes, require at least
/// <see cref="HysteresisSeconds"/> delta, and suppress duplicate log lines when rounded seconds and <c>TooSlow</c> match.
/// </summary>
internal sealed class BufferHysteresis
{
    public const double UpdateIntervalMs = 5_000;
    public const double HysteresisSeconds = 3;

    private double _wait = StartBuffer.UnknownSeconds;
    private bool _slow;
    private double _updatedAt = -1;
    private long _loggedWait = -1;
    private bool _loggedSlow;

    public double Wait => Volatile.Read(ref _wait);
    public bool Slow => Volatile.Read(ref _slow);

    public void Reset()
    {
        Volatile.Write(ref _wait, StartBuffer.UnknownSeconds);
        Volatile.Write(ref _slow, false);
        _updatedAt = -1;
        _loggedWait = -1;
        _loggedSlow = false;
    }

    public bool TryUpdate(StartBuffer.Plan plan, double nowMs, out double wait, out bool slow, out bool shouldLog)
    {
        // Hysteresis around MaxSeconds keeps oscillation near the cap from flipping TooSlow back and forth.
        slow = plan.TooSlow || (_slow && plan.WaitSeconds > StartBuffer.MaxSeconds - HysteresisSeconds);
        wait = slow ? StartBuffer.MaxSeconds : plan.WaitSeconds;
        var slowChanged = slow != _slow;
        if (_updatedAt >= 0)
        {
            if (!slowChanged && Math.Abs(wait - _wait) < HysteresisSeconds)
            {
                shouldLog = false;
                return false;
            }
            if (!slowChanged && nowMs - _updatedAt < UpdateIntervalMs)
            {
                shouldLog = false;
                return false;
            }
        }
        Volatile.Write(ref _wait, wait);
        Volatile.Write(ref _slow, slow);
        _updatedAt = nowMs;
        var rounded = (long)Math.Round(wait);
        shouldLog = rounded != _loggedWait || slow != _loggedSlow;
        if (shouldLog)
        {
            _loggedWait = rounded;
            _loggedSlow = slow;
        }
        return true;
    }
}
