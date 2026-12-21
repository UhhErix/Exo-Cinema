using System.Diagnostics;
using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;
using ExoCinema.Jellyfin;
using ExoCinema.Library;
using ExoCinema.Mpv;
using Microsoft.UI.Dispatching;

namespace ExoCinema.Host;

internal sealed partial class CinemaHost : IPlayerSurface, IDisposable
{
    private static readonly DateTime ProcessStartTime = ReadProcessStartTime();

    private static DateTime ReadProcessStartTime()
    {
        using var proc = Process.GetCurrentProcess();
        return proc.StartTime;
    }

    private readonly LaunchArgs _launch;
    private readonly DispatcherQueue _dispatcher;
    private readonly IVideoUnderlay _video;
    private readonly IHostTransport _transport;
    private readonly Action? _requestExit;
    private readonly bool _enableMpv;
    private readonly AppLog _log = AppLog.Shared;
    private readonly CancellationTokenSource _watch = new();
    private readonly CinemaLibrary _library;
    private readonly ArtCache _art = new();
    private bool _libraryShown;
    private readonly Dictionary<string, object?> _props = [];
    private readonly RunningActivity _running = new(name => CrashReport.Running = name);
    private readonly Lock _mpvGate = new();
    private readonly Lock _timerGate = new();
    private int _offlineInARow;
    private Thread? _watchThread;
    private DispatcherQueueTimer? _pageWatch;
    private MpvPlayer? _mpv;
    private Timer? _gameWatch;
    private bool _gameOn;
    private volatile bool _closingWindow;
    private IntPtr _runeHwnd;
    private volatile bool _windowInView = true;
    private long _pageBeat;
    private volatile bool _pageReported;
    private string? _hiddenAddress;
    private string? _hiddenToken;

    internal IntPtr RuneHwnd => Volatile.Read(ref _runeHwnd);
    private IntPtr ActiveDisplayHwnd
    {
        get
        {
            var rune = Volatile.Read(ref _runeHwnd);
            return rune != IntPtr.Zero ? rune : _video.Hwnd;
        }
    }

    internal CinemaHost(
        LaunchArgs launch,
        DispatcherQueue dispatcher,
        IVideoUnderlay video,
        IHostTransport transport,
        Action? requestExit = null,
        bool enableMpv = true)
    {
        _launch = launch;
        _dispatcher = dispatcher;
        _video = video;
        _transport = transport;
        _requestExit = requestExit;
        _enableMpv = enableMpv;
        _mpvQueue = new MpvCommandQueue(e => _log.Write($"player: queued command failed ({AppLog.Kind(e)})"));

        _library = new CinemaLibrary(
            this,
            new JellyfinLibrary(this, new AccountStore(AppInfo.Data), () => PlayerTuning.Card),
            () => Watch.WatchStore.Ledger,
            ArtCache.SizeOnDisk,
            () => ArtCache.Clear() + ScrubStore.Clear());
        _library.Jellyfin.Log += message => _log.Write(message);
        _library.Jellyfin.PlayFailed += text => OnUi(() => Post(new { type = "event", name = "end-file", data = new { error = text } }));

        _transport.MessageReceived += OnRawTransportMessage;
    }

    private void OnRawTransportMessage(string json)
    {
        if (_closingWindow) return;
        JsonNode? parsed;
        try { parsed = JsonNode.Parse(json); }
        catch (JsonException) { return; }
        if (parsed is not JsonObject msg) return;
        var type = (string?)msg["cmd"] ?? (string?)msg["type"];
        switch (type)
        {
            case "heartbeat":
                Volatile.Write(ref _pageBeat, Stopwatch.GetTimestamp());
                _pageReported = false;
                return;
            case "glass":
                SetSubtitleLift(msg);
                return;
            case "play-intent":
                _ = _library.Jellyfin.PlayIntent((string?)msg["id"]);
                return;
            case "jf":
                _ = Task.Run(() => AnswerAsync(msg));
                return;
            default:
                OnUi(() => DispatchMessage(msg));
                return;
        }
    }

    internal void Start()
    {
        var card = Task.Run(() => PlayerTuning.Card);
        _log.Mark("process", (DateTime.Now - ProcessStartTime).TotalMilliseconds);
        card.ContinueWith(t => _log.Write($"graphics: {t.Result}"), TaskContinuationOptions.OnlyOnRanToCompletion);

        if (_launch.Media is { } media && TryStartMpv()) Play(media, null, 0, null);

        _openCheck = Task.Run(CheckOnOpenAsync);
        _ = Task.Run(StartBackgroundAsync).ContinueWith(t => AppCrash.Write("start", t.Exception), TaskContinuationOptions.OnlyOnFaulted);
        CrashReport.UserAllows = _settings.ReportsOn;
        CrashReport.LogsOn = _settings.LogsOn;
        _ = CrashReport.SendPendingAsync(AppInfo.Data, DateTime.UtcNow).ContinueWith(_ => _log.Write("report: sending failed"), TaskContinuationOptions.OnlyOnFaulted);
        _watchThread = UiWatchdog.Start(
            run => _dispatcher.Post(run),
            () => CrashReport.Running,
            (since, running) => CrashReport.Keep("Hang.Ui", $"Hang.Ui: the UI thread didn't answer for {since.TotalSeconds:0} s; running: {running}",
                _log.Tail(200).Split('\n'), AppInfo.Data, sendNow: true),
            _watch.Token);
        StartPageWatch();
#if DEBUG
        if (AppInfo.OwnData && Environment.GetEnvironmentVariable("EXO_CINEMA_TEST_CRASH") == "1")
        {
            _dispatcher.Post(() => { throw new SmokeTestException("Forced by EXO_CINEMA_TEST_CRASH for the crash-report check."); });
        }
#endif
    }

    private async Task StartBackgroundAsync()
    {
        var startOp = BeginRunning("start");
        try
        {
            RecoverFilmHdr();
            _gameWatch = new Timer(_ =>
            {
                var on = GameRunning();
                if (on == _gameOn) return;
                _gameOn = on;
                OnUi(() => Post(new { type = "game", on }));
            }, null, 250, 2000);
            StartLeanWatch();
            await Task.Run(() =>
            {
                if (AppInfo.OwnData) _log.Write("shortcuts and installed apps: left alone (a test copy on its own data)");
                else
                {
                    try { if (ShortcutIdentity.Stamp() is > 0 and var n) _log.Write($"shortcuts: app ID set on {n}"); }
                    catch (Exception e) { _log.Write($"shortcuts: {AppLog.Kind(e)}"); }
                    try { if (InstalledAppsEntry.Refresh() is > 0 and var n) _log.Write($"installed apps: {n} values brought up to date"); }
                    catch (Exception e) { _log.Write($"installed apps: {AppLog.Kind(e)}"); }
                }
                LegacyData.Clear(AppInfo.Data);
            }).ConfigureAwait(false);
            if (_launch.Media is { } later && _playing is null && TryStartMpv()) Play(later, null, 0, null);
            else if (_enableMpv && !_closingWindow)
            {
                await Task.Delay(1500, _watch.Token).ConfigureAwait(false);
                if (!_closingWindow) TryStartMpv();
            }
            _ = Task.Delay(20_000, _watch.Token).ContinueWith(_ => OnUi(StartWarmup), TaskContinuationOptions.OnlyOnRanToCompletion);
        }
        catch (OperationCanceledException) { }
        finally
        {
            EndRunning(startOp);
        }
    }

    private void StartPageWatch()
    {
        var timer = _dispatcher.CreateTimer();
        _pageWatch = timer;
        timer.Interval = PageHeartbeat.Every;
        timer.Tick += (_, _) => UiGuard.Run(() =>
        {
            if (_closingWindow || _watch.IsCancellationRequested) { timer.Stop(); return; }
            var beat = Volatile.Read(ref _pageBeat);
            if (beat == 0) return;
            var inView = _windowInView;
            if (!inView) { Volatile.Write(ref _pageBeat, Stopwatch.GetTimestamp()); _pageReported = false; return; }
            var since = Stopwatch.GetElapsedTime(beat);
            if (PageHeartbeat.Stuck(since, inView) && !_pageReported)
            {
                _pageReported = true;
                CrashReport.Keep(PageHeartbeat.ErrorType, $"{PageHeartbeat.ErrorType}: the page didn't answer for {since.TotalSeconds:0} s",
                    _log.Tail(200).Split('\n'), AppInfo.Data, sendNow: true);
            }
        });
        timer.Start();
    }

    internal void RequestActivate(string? media = null)
    {
        OnUi(() =>
        {
            LeanNow();
            if (!string.IsNullOrWhiteSpace(media) && TryStartMpv()) Play(media, null, 0, null);
            Post(new { type = "activate", media });
        });
    }

    private bool TryStartMpv()
    {
        if (!_enableMpv) return false;
        if (Volatile.Read(ref _mpv) != null) return true;
        lock (_mpvGate)
        {
            if (Volatile.Read(ref _mpv) != null) return true;
            if (_closingWindow) return false;
            try
            {
                StartMpv();
                if (Volatile.Read(ref _mpv) is null) return false;
                QueueSubtitlePosition();
                return true;
            }
            catch (Exception e)
            {
                Interlocked.Exchange(ref _mpv, null)?.Dispose();
                _log.Write($"player: can't start yet: {AppLog.Kind(e)}");
                return false;
            }
        }
    }

    private void StartMpv()
    {
        _mpvWarm = ShaderWarmup.Ready(AnimeShaderFiles);
        _pictureHigh = PlayerTuning.Strong;
        var started = Stopwatch.GetTimestamp();
        var mpv = new MpvPlayer(_video.Hwnd, PlayerTuning.Options(), OnMpvLog, deferEvents: true);
        if (_closingWindow)
        {
            mpv.Dispose();
            return;
        }
        mpv.PropertyChanged += OnProperty;
        mpv.EventRaised += OnMpvEvent;
        foreach (var (name, format) in ObservedProperties) mpv.Observe(name, format);
        mpv.StartEvents();
        Volatile.Write(ref _mpv, mpv);
        if (_closingWindow)
        {
            Interlocked.Exchange(ref _mpv, null)?.Dispose();
            return;
        }
        WatchPerformance();
        WatchReadAhead();
        _log.Mark("mpv", Stopwatch.GetElapsedTime(started).TotalMilliseconds);
    }

    private long BeginRunning(string name) => _running.Begin(name);

    private void EndRunning(long id) => _running.End(id);

    internal void OnTransportMessage(string json)
    {
        if (_closingWindow) return;
        JsonNode? parsed;
        try { parsed = JsonNode.Parse(json); }
        catch (JsonException) { return; }
        if (parsed is not JsonObject msg) return;
        DispatchMessage(msg);
    }

    internal void DispatchMessage(JsonObject msg)
    {
        var type = (string?)msg["cmd"] ?? (string?)msg["type"];
        var opId = type is null or "heartbeat" or "viewport" ? 0 : BeginRunning("rpc " + type);
        try
        {
            if (type is "toggle-pause" or "seek" or "set" or "command" or "load" or "tracks" or "chapters" or "get"
                && !Volatile.Read(ref _mpvRestarting) && !TryStartMpv()) return;
            switch (type)
            {
                case "heartbeat":
                    Volatile.Write(ref _pageBeat, Stopwatch.GetTimestamp());
                    _pageReported = false;
                    break;
                case "mark":
                    if ((string?)msg["what"] is { Length: > 0 and <= 32 } what && what.All(c => char.IsAsciiLetterLower(c) || c == '-'))
                    {
                        if (what is "library-snapshot" or "library-live")
                        {
                            if (!_libraryShown)
                            {
                                _libraryShown = true;
                                var elapsedMs = (long)(DateTime.Now - ProcessStartTime).TotalMilliseconds;
                                _log.Write($"library first frame: {elapsedMs} ms, snapshot={what == "library-snapshot"}");
                            }
                        }
                        else if (what is "snapshot-truncated" or "snapshot-schema" or "snapshot-corrupt" or "snapshot-owner" or "snapshot-oversize")
                            _log.Write(what);
                        else if (msg["elapsedMs"] is JsonValue elapsed && elapsed.TryGetValue<long>(out var ms) && ms >= 0)
                            _log.Write($"jellyfin {what}{RowNumber(msg)}: {ms} ms");
                        else _log.Mark(what, (DateTime.Now - ProcessStartTime).TotalMilliseconds);
                    }
                    break;
                case "ready":
                    HandleReady(msg);
                    break;
                case "viewport":
                    HandleViewport(msg);
                    break;
                case "toggle-pause":
                {
                    var gen = Volatile.Read(ref _playGen);
                    QueueMpv(() => { if (gen == Volatile.Read(ref _playGen)) Volatile.Read(ref _mpv)?.Command("cycle", "pause"); });
                    break;
                }
                case "seek":
                    if (TryReadDouble(msg["to"], out var to))
                        Seek(to, (string?)msg["mode"] ?? "absolute+keyframes");
                    break;
                case "set":
                {
                    var name = (string?)msg["name"];
                    var value = ReadMpvStringValue(msg["value"]);
                    if (name is null || value is null) break;
                    if (OpensTrack(name)) SetTrack(name, value);
                    else QueueMpv(() => Volatile.Read(ref _mpv)?.Set(name, value));
                    break;
                }
                case "command":
                {
                    if (msg["args"] is not JsonArray arr) break;
                    var args = arr.Select(a => ReadMpvStringValue(a) ?? "").ToArray();
                    QueueMpv(() => Volatile.Read(ref _mpv)?.Command(args));
                    break;
                }
                case "load":
                    if ((string?)msg["url"] is { Length: > 0 } url)
                    {
                        var start = TryReadDouble(msg["start"], out var s) ? s : 0;
                        Play(url, null, start, (string?)msg["title"]);
                    }
                    break;
                case "tracks":
                {
                    var gen = Volatile.Read(ref _playGen);
                    QueueMpv(() =>
                    {
                        if (gen != Volatile.Read(ref _playGen) || Volatile.Read(ref _mpv) is not { } mpv) return;
                        var list = Tracks(mpv);
                        OnUi(() => { if (gen == Volatile.Read(ref _playGen)) Post(new { type = "tracks", list }); });
                    });
                    break;
                }
                case "chapters":
                {
                    var gen = Volatile.Read(ref _playGen);
                    QueueMpv(() =>
                    {
                        if (gen != Volatile.Read(ref _playGen) || Volatile.Read(ref _mpv) is not { } mpv) return;
                        var list = Chapters(mpv);
                        OnUi(() => { if (gen == Volatile.Read(ref _playGen)) Post(new { type = "chapters", list }); });
                    });
                    break;
                }
                case "get":
                {
                    var name = (string?)msg["name"];
                    if (name is null) break;
                    QueueMpv(() =>
                    {
                        if (Volatile.Read(ref _mpv) is not { } mpv) return;
                        var value = mpv.Get(name);
                        OnUi(() => Post(new { type = "value", name, value }));
                    });
                    break;
                }
                case "glass":
                    SetSubtitleLift(msg);
                    break;
                case "peek":
                    Peek(msg);
                    break;
                case "peek-ahead":
                    PeekAhead(msg);
                    break;
                case "seek-intent":
                    SeekIntent(msg);
                    break;
                case "play-intent":
                    _ = _library.Jellyfin.PlayIntent((string?)msg["id"]);
                    break;
                case "sync-put":
                    SyncPut(msg);
                    break;
                case "anime":
                    SetAnime((bool?)msg["on"] == true);
                    break;
                case "smooth":
                    SetSmooth((bool?)msg["on"] == true);
                    break;
                case "media":
                    SetMedia(msg);
                    break;
                case "open-url":
                    OpenAllowedLink((string?)msg["link"] ?? (string?)msg["url"]);
                    break;
                case "jf":
                    _ = Task.Run(() => AnswerAsync(msg));
                    break;
                case "app":
                    _ = Task.Run(() => AnswerAppAsync(msg));
                    break;
            }
        }
        finally
        {
            if (opId != 0) EndRunning(opId);
        }
    }

    private void HandleReady(JsonObject msg)
    {
        if (TryParseHwnd(msg["hwnd"], out var runeHwnd) && runeHwnd != IntPtr.Zero)
            Volatile.Write(ref _runeHwnd, runeHwnd);

        var info = Info();
        var bounds = _launch.Bounds is { } b
            ? new JsonObject { ["x"] = b.X, ["y"] = b.Y, ["w"] = b.Width, ["h"] = b.Height }
            : null;
        var hello = new JsonObject
        {
            ["type"] = "hello",
            ["version"] = AppInfo.Version,
            ["media"] = _launch.Media,
            ["bounds"] = bounds,
            ["fullscreen"] = _launch.FullScreen,
            ["appInfo"] = info,
            ["app"] = info.DeepClone(),
            ["videoHwnd"] = _video.Hwnd.ToInt64(),
            ["tuning"] = JsonSerializer.SerializeToNode(PlayerTuning.Describe()),
            ["picture"] = _pictureSaid,
            ["motion"] = _motionPosted,
            ["timings"] = JsonSerializer.SerializeToNode(_log.MarksSnapshot()),
        };
        PostJson(hello.ToJsonString());
        PostStoredSettings();
        if (_playing != null) Post(new { type = "playing", title = _playingTitle ?? "", started = _firstFrameSeen });
        Post(new { type = "game", on = _gameOn });
        if (_streaming) Post(new { type = "streaming", on = true });
        foreach (var (name, value) in _props) Post(new { type = "prop", name, value });
    }

    private void HandleViewport(JsonObject msg)
    {
        if (TryParseHwnd(msg["hwnd"], out var hwnd) && hwnd != IntPtr.Zero)
            Volatile.Write(ref _runeHwnd, hwnd);
        var x = ReadInt(msg["x"]);
        var y = ReadInt(msg["y"]);
        var w = ReadInt(msg["w"]);
        var h = ReadInt(msg["h"]);
        var playing = (bool?)msg["playing"] ?? (_playing is not null);
        var visible = (bool?)msg["visible"] ?? true;
        var minimized = (bool?)msg["minimized"] ?? false;
        var inView = visible && !minimized;
        if (inView != _windowInView)
        {
            _windowInView = inView;
            LeanNow();
        }
        _video.SyncViewport(Volatile.Read(ref _runeHwnd), x, y, w, h, playing, visible, minimized);
    }

    private static string RowNumber(JsonNode? args) =>
        args?["row"] is JsonValue row && row.TryGetValue<int>(out var n) && n > 0 ? $" row {n}" : "";

    private async Task AnswerAsync(JsonNode msg)
    {
        var started = Stopwatch.GetTimestamp();
        var id = ReadInt(msg["id"]);
        HideServer();
        var op = (string?)msg["op"] ?? "";
        var runningId = BeginRunning("jf " + op);

        if ((string?)msg["args"]?["server"] is { } server)
        {
            _log.Hide(server);
            CrashReport.Note(server);
        }
        try
        {
            JsonNode? data;
            if (op == "art-fetch")
            {
                data = await HandleArtFetchAsync(msg["args"]);
            }
            else
            {
                data = await _library.HandleAsync(op, msg["args"]);
            }
            HideServer();
            NoteServer(unreachable: data is JsonObject answer && answer["offline"]?.ToJsonString() == "true", op, null);
            PostJson($"{{\"type\":\"reply\",\"id\":{id},\"ok\":true,\"data\":{data?.ToJsonString() ?? "null"}}}");
        }
        catch (Exception e)
        {
            var ms = (long)Stopwatch.GetElapsedTime(started).TotalMilliseconds;
            var label = op == "catalog" ? op + RowNumber(msg["args"]) : op;
            if (e is JellyfinException je)
            {
                je.ElapsedMs ??= ms;
                _library.Jellyfin.Note(label, je);
                NoteServer(unreachable: je.Transient && je.Retried, op, e);
            }
            else _log.Write($"jf {label}: {AppLog.Kind(e)}, {ms} ms");
            HideServer();
            Post(new { type = "reply", id, ok = false, error = e is LibraryException ? e.Message : "Something went wrong." });
        }
        finally
        {
            EndRunning(runningId);
        }
    }

    private async Task<JsonNode> HandleArtFetchAsync(JsonNode? args)
    {
        var url = (string?)args?["url"] ?? "";
        var width = (int?)args?["w"] ?? (int?)args?["width"];
        if (string.IsNullOrWhiteSpace(url))
            throw new LibraryException("Missing artwork URL.");
        var bucket = Math.Clamp((int?)args?["bucket"] ?? 0, 0, 32);
        var path = await _art.GetPathAsync(url, width, bucket).ConfigureAwait(false);
        return new JsonObject { ["path"] = path };
    }

    private void NoteServer(bool unreachable, string op, Exception? e)
    {
        if (!unreachable)
        {
            Interlocked.Exchange(ref _offlineInARow, 0);
            return;
        }
        if (Interlocked.Increment(ref _offlineInARow) < 3) return;
        Interlocked.Exchange(ref _offlineInARow, 0);
        var why = e is null ? "offline" : AppLog.Kind(e);
        CrashReport.Keep("ServerUnreachable", $"ServerUnreachable: the server didn't answer three times in a row ({op}; {why})",
            _log.Tail(200).Split('\n'), AppInfo.Data, sendNow: true);
    }

    private void HideServer()
    {
        var address = _library.Jellyfin.Address;
        var token = _library.Jellyfin.Token;
        if (!string.Equals(address, Volatile.Read(ref _hiddenAddress), StringComparison.Ordinal))
        {
            Volatile.Write(ref _hiddenAddress, address);
            _log.Hide(address);
            CrashReport.Note(address);
        }
        if (!string.Equals(token, Volatile.Read(ref _hiddenToken), StringComparison.Ordinal))
        {
            Volatile.Write(ref _hiddenToken, token);
            _log.HideText(token);
            CrashReport.Note(token);
        }
    }

    private void Post(object message) => PostJson(JsonSerializer.Serialize(message));

    private void PostJson(string json)
    {
        if (_closingWindow) return;
        try { _transport.PostJson(json); } catch { }
    }

    private void OnUi(Action action)
    {
        if (!_closingWindow) _dispatcher.Post(action);
    }

    private static bool TryParseHwnd(JsonNode? node, out IntPtr hwnd)
    {
        hwnd = IntPtr.Zero;
        if (node is null) return false;
        if (node is JsonValue v)
        {
            if (v.TryGetValue<long>(out var l))
            {
                hwnd = new IntPtr(l);
                return true;
            }
            if (v.TryGetValue<string>(out var s))
            {
                s = s.Trim();
                if (s.StartsWith("0x", StringComparison.OrdinalIgnoreCase) && long.TryParse(s[2..], NumberStyles.HexNumber, CultureInfo.InvariantCulture, out var hex))
                {
                    hwnd = new IntPtr(hex);
                    return true;
                }
                if (long.TryParse(s, NumberStyles.Integer, CultureInfo.InvariantCulture, out var dec))
                {
                    hwnd = new IntPtr(dec);
                    return true;
                }
            }
        }
        return false;
    }

    private static int ReadInt(JsonNode? node)
    {
        if (node is JsonValue v)
        {
            if (v.TryGetValue<int>(out var i)) return i;
            if (v.TryGetValue<double>(out var d)) return (int)Math.Round(d);
            if (v.TryGetValue<long>(out var l)) return (int)l;
        }
        return 0;
    }

    private static bool TryReadDouble(JsonNode? node, out double value)
    {
        value = 0;
        if (node is JsonValue v)
        {
            if (v.TryGetValue<double>(out value)) return true;
            if (v.TryGetValue<long>(out var l)) { value = l; return true; }
            if (v.TryGetValue<string>(out var s) && double.TryParse(s, NumberStyles.Float, CultureInfo.InvariantCulture, out value)) return true;
        }
        return false;
    }

    private static string? ReadMpvStringValue(JsonNode? node)
    {
        if (node is null) return null;
        if (node is JsonValue v)
        {
            if (v.TryGetValue<string>(out var s)) return s;
            if (v.TryGetValue<bool>(out var b)) return b ? "yes" : "no";
            if (v.TryGetValue<double>(out var d)) return d.ToString(CultureInfo.InvariantCulture);
            if (v.TryGetValue<long>(out var l)) return l.ToString(CultureInfo.InvariantCulture);
        }
        return node.ToJsonString();
    }

    internal void Shutdown()
    {
        if (_closingWindow) return;
        _watch.Cancel();
        _closingWindow = true;
        _pageWatch?.Stop();
        _log.Write("closing");
        if (Interlocked.Exchange(ref _playingVia, null) is { } via) PlayStream.Unregister(via);
        _mpvQueue.Complete(dropPending: true);
        RestoreFilmHdr("Exo closed");
        SignalPlaying(false);
        _video.Hide();
        _gameWatch?.Dispose();
        _leanWatch?.Dispose();
        Task.Run(_library.Jellyfin.CancelPlayAsync).Wait(500);
        Watch.WatchStore.Save();
        SyncedSettings.Save();
        DisposePlayerTimers();
        if (_media != null) _media.IsEnabled = false;
        _warmup?.Cancel();
        _peek?.Dispose();
        Interlocked.Exchange(ref _mpv, null)?.Dispose();
        _mpvQueue.Wait(500);
        Interlocked.Exchange(ref _mpv, null)?.Dispose();
        DisposePlayerTimers();
        _watchThread?.Join(500);
        _watch.Dispose();
        _log.Flush();
    }

    public void Dispose() => Shutdown();

    private void DisposePlayerTimers()
    {
        lock (_timerGate)
        {
            _performance?.Dispose();
            _performance = null;
            _readAheadWatch?.Dispose();
            _readAheadWatch = null;
            _upscaleRecheck?.Dispose();
            _upscaleRecheck = null;
            _soundWatch?.Dispose();
            _soundWatch = null;
        }
    }
}
