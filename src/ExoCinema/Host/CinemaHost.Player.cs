using System.Globalization;
using System.Runtime.InteropServices;
using System.Text.Json.Nodes;
using ExoCinema.Library;
using ExoCinema.Mpv;
using ExoCinema.Sync;

namespace ExoCinema.Host;

internal sealed partial class CinemaHost
{
    private static readonly (string, MpvNative.Format)[] ObservedProperties =
    [
        ("pause", MpvNative.Format.Flag),
        ("duration", MpvNative.Format.Double),
        ("time-pos", MpvNative.Format.Double),
        ("demuxer-cache-time", MpvNative.Format.Double),
        ("cache-speed", MpvNative.Format.Double),
        ("paused-for-cache", MpvNative.Format.Flag),
        ("eof-reached", MpvNative.Format.Flag),
        ("volume", MpvNative.Format.Double),
        ("mute", MpvNative.Format.Flag),
        ("speed", MpvNative.Format.Double),
        ("frame-drop-count", MpvNative.Format.Int64),
        ("media-title", MpvNative.Format.String),
        ("video-codec", MpvNative.Format.String),
        ("hwdec-current", MpvNative.Format.String),
        ("video-params/gamma", MpvNative.Format.String),
        ("video-params/primaries", MpvNative.Format.String),
        ("video-params/w", MpvNative.Format.Int64),
        ("video-params/h", MpvNative.Format.Int64),
        ("container-fps", MpvNative.Format.Double),
        ("audio-codec-name", MpvNative.Format.String),
        ("audio-out-params/format", MpvNative.Format.String),
        ("audio-params/channels", MpvNative.Format.String),
        ("audio-out-params/channel-count", MpvNative.Format.Int64),
        ("track-list/count", MpvNative.Format.Int64),
        ("seeking", MpvNative.Format.Flag),
        ("seekable", MpvNative.Format.Flag),
        ("core-idle", MpvNative.Format.Flag),
        ("video-params/pixelformat", MpvNative.Format.String),
        ("video-params/hw-pixelformat", MpvNative.Format.String),
        ("video-format", MpvNative.Format.String),
        ("osd-dimensions", MpvNative.Format.None),
    ];

    private readonly MpvCommandQueue _mpvQueue;
    private int _playGen;
    private int _nextStartGen;
    private int _activeEventGen;
    private bool _mpvRestarting;
    private double _volumeState = double.NaN;
    private int _muteState = -1;

    private void QueueMpv(Action work)
    {
        if (_closingWindow) return;
        _mpvQueue.Enqueue(work);
    }

    private double _loadAt = -1, _seekAt = -1;
    private volatile bool _firstFrameSeen;
    private volatile bool _reconfigSeen;
    private double _lastTimePost;
    private double _lastCacheTimePost;
    private double _lastCacheSpeedPost;

    private sealed record PlayingItem(string Url, string? Auth);
    private volatile PlayingItem? _playing;
    private volatile string? _playingTitle;
    private FramePeek? _peek;

    private volatile string? _playingVia, _playOptions;

    public void Play(string url, string? authHeader, double startSeconds, string? title)
    {
        if (!Volatile.Read(ref _mpvRestarting) && !TryStartMpv())
            throw new LibraryException("The player couldn't start. If your graphics driver is being updated, try again when it's done.");
        var gen = Interlocked.Increment(ref _playGen);
        _playing = new PlayingItem(url, authHeader);
        _playingTitle = title;
        _animeWaitLogged = false;
        if (_warmup is { } running && !running.Cancelled)
        {
            running.Cancel();
            _warmupWhenIdle = true;
            _log.Write("shaders: paused, a film started; the compile resumes when playback stops");
        }
        _peek?.Stop(forget: true);
        ScrubStore.ClearFrameFiles();
        _seekAfterPeek = null;
        _intentAfterPeek = null;
        _setAfterPeek.Clear();
        _anime = false;
        _animeOff = false;
        Volatile.Write(ref _loadAt, MpvPlayer.Now);
        _firstFrameSeen = false;
        _reconfigSeen = false;
        var options = startSeconds > 0 ? $"start={startSeconds.ToString("0.###", CultureInfo.InvariantCulture)}" : "";
        if (!url.Contains("://") || url.StartsWith("file:", StringComparison.OrdinalIgnoreCase))
            options = string.Join(',', new[] { options, "cache=no,demuxer-readahead-secs=10,demuxer-max-bytes=64MiB,demuxer-max-back-bytes=16MiB" }.Where(o => o.Length > 0));
        if (Interlocked.Exchange(ref _playingVia, null) is { } oldVia) PlayStream.Unregister(oldVia);
        var via = PlayStream.Suits(url) && (Volatile.Read(ref _mpv)?.OwnStreams ?? true) ? PlayStream.Register(url, authHeader, _log.Write) : null;
        _playingVia = via;
        _playOptions = options;
        _readAheadNetwork = !options.Contains("cache=no");
        var startMuted = CinemaSettings.StartMuted(SyncedSettings.Items.Get("setting", "start-muted")?.Body);
        lock (_readAheadGate) { _readAheadSet = (-1, -1); _readAheadLow = false; }
        Post(new { type = "playing", title });
        QueueMpv(() =>
        {
            if (gen != Volatile.Read(ref _playGen) || _closingWindow)
            {
                if (via != null) { Interlocked.CompareExchange(ref _playingVia, null, via); PlayStream.Unregister(via); }
                return;
            }
            if (!TryStartMpv() || Volatile.Read(ref _mpv) is not { } mpv)
            {
                if (via != null) { Interlocked.CompareExchange(ref _playingVia, null, via); PlayStream.Unregister(via); }
                if (!_closingWindow && gen == Volatile.Read(ref _playGen))
                    OnUi(() => { if (gen == Volatile.Read(ref _playGen)) Post(new { type = "event", name = "end-file", data = new { error = "The player couldn't start." } }); });
                return;
            }
            ResetBuffer(mpv);
            LogPlan();
            mpv.Command("change-list", "http-header-fields", "clr", "");
            if (authHeader != null) mpv.Command("change-list", "http-header-fields", "append", "Authorization: " + authHeader);
            mpv.Set("force-media-title", title ?? "");
            mpv.Set("pause", "no");
            mpv.Set("mute", startMuted ? "yes" : "no");
            ChoosePassthrough(mpv);
            var loadTarget = via ?? url;
            if (via != null && !mpv.OwnStreams)
            {
                PlayStream.Unregister(via);
                Interlocked.CompareExchange(ref _playingVia, null, via);
                loadTarget = url;
            }
            if (gen != Volatile.Read(ref _playGen) || _closingWindow)
            {
                if (via != null) { Interlocked.CompareExchange(ref _playingVia, null, via); PlayStream.Unregister(via); }
                return;
            }
            Volatile.Write(ref _nextStartGen, gen);
            mpv.Command("loadfile", loadTarget, "replace", "-1", options);
            ReadAheadTick();
        });
    }

    public void Stop()
    {
        var gen = Interlocked.Increment(ref _playGen);
        RestoreFilmHdr("the player stopped");
        _playing = null;
        _playingTitle = null;
        _readAheadNetwork = false;
        if (Interlocked.Exchange(ref _playingVia, null) is { } via) PlayStream.Unregister(via);
        _peek?.Dispose();
        _peek = null;
        ScrubStore.ClearFrameFiles();
        OnUi(() => _video.Hide());
        QueueMpv(() =>
        {
            if (gen != Volatile.Read(ref _playGen) || _closingWindow) return;
            Volatile.Read(ref _mpv)?.Command("stop");
        });
        if (_restartWhenIdle) QueueMpv(RestartMpv);
        if (_warmupWhenIdle && _warmup is null) { _warmupWhenIdle = false; StartWarmup(); }
    }

    private static string[] AnimeShaderFiles => AnimeChain().Select(f => Path.Combine(AnimeShaders, f)).ToArray();
    private volatile bool _mpvWarm, _restartWhenIdle, _animeWaitLogged;
    private bool _warmupWhenIdle, _warmupFailed;
    private ShaderWarmup? _warmup;

    private void StartWarmup()
    {
        if (_warmupFailed) return;
        var step = WarmupPlan.Next(new WarmupPlan.Input(_closingWindow, PlayerTuning.Strong, _warmup != null, _mpvWarm,
            Directory.Exists(AnimeShaders), GameRunning(), _lean, ShaderWarmup.Ready(AnimeShaderFiles), _playing != null));
        if (step == WarmupPlan.Step.None) return;
        if (step == WarmupPlan.Step.RestartWhenIdle) { RestartWhenIdle(); return; }
        if (step == WarmupPlan.Step.CompileWhenIdle) { _warmupWhenIdle = true; return; }
        WarmupPriority(true);
        var warmup = ShaderWarmup.Start(AnimeShaderFiles, _log.Write, OnUi);
        _warmup = warmup;
        warmup.Done.ContinueWith(t => OnUi(() => WarmupEnded(warmup, t.Result)));
    }

    private void WarmupEnded(ShaderWarmup warmup, bool ok)
    {
        _warmup = null;
        WarmupPriority(false);
        if (ok)
        {
            if (_playing is not null) _log.Write("shaders: ready; the film playing goes on without ArtCNN, the next film gets it");
            RestartWhenIdle();
        }
        else if (!warmup.Cancelled) _warmupFailed = true;
        if (_warmupWhenIdle && _playing is null) { _warmupWhenIdle = false; StartWarmup(); }
    }

    private void WarmupPriority(bool low)
    {
        if (_leanOn) return;
        try { using var me = System.Diagnostics.Process.GetCurrentProcess(); me.PriorityClass = low ? System.Diagnostics.ProcessPriorityClass.BelowNormal : System.Diagnostics.ProcessPriorityClass.Normal; }
        catch (Exception e) when (e is InvalidOperationException or System.ComponentModel.Win32Exception) { }
    }

    private void RestartWhenIdle()
    {
        if (_playing is null) QueueMpv(RestartMpv);
        else _restartWhenIdle = true;
    }

    private void RestartMpv()
    {
        _restartWhenIdle = false;
        if (_closingWindow || _playing != null || Volatile.Read(ref _mpv) is null) return;
        if (!_pictureGate.TryEnter())
        {
            _restartWhenIdle = true;
            _ = Task.Delay(300).ContinueWith(_ => OnUi(RestartWhenIdle));
            return;
        }
        Volatile.Write(ref _mpvRestarting, true);
        try
        {
            try
            {
                if (_closingWindow) return;
                if (_playing != null) { _restartWhenIdle = true; return; }
                var old = Interlocked.Exchange(ref _mpv, null);
                if (old is null) return;
                old.PropertyChanged -= OnProperty;
                old.EventRaised -= OnMpvEvent;
                old.Log -= OnMpvLog;
                old.Dispose();
                _shaderList = null;
                _animeChain = [];
                _vppFilter = "";
                _upscaleScale = 0;
                _vppHdr = false;
                _smoothOn = false;
                _pictureHigh = PlayerTuning.Strong;
                _subPos = "";
                _spdif = "";
                _soundSaid = "";
                _dialogue = "";
            }
            finally { _pictureGate.Exit(); }
            if (_closingWindow || !TryStartMpv() || Volatile.Read(ref _mpv) is not { } fresh) return;
            var volume = Volatile.Read(ref _volumeState);
            if (!double.IsNaN(volume)) fresh.Set("volume", volume.ToString(CultureInfo.InvariantCulture));
            var mute = Volatile.Read(ref _muteState);
            if (mute >= 0) fresh.Set("mute", mute == 1 ? "yes" : "no");
            _log.Write("player: started again with the anime upscaler compiled");
        }
        finally { Volatile.Write(ref _mpvRestarting, false); }
    }

    private (double To, string Mode)? _seekAfterPeek;
    private readonly List<(string Name, string Value)> _setAfterPeek = [];
    private bool _peekLetting;
    private double? _intentAfterPeek;

    private void Seek(double to, string mode)
    {
        _peek?.Hold(3_000);
        if (_peekLetting || _peek is { Holding: true })
        {
            _seekAfterPeek = (to, mode);
            LetPeekGo();
            return;
        }
        SeekNow(to, mode);
    }

    private static bool OpensTrack(string name) => name is "aid" or "vid" or "sid" or "secondary-sid";

    private void SetTrack(string name, string value)
    {
        _peek?.Hold(3_000);
        if (_peekLetting || _peek is { Holding: true })
        {
            _setAfterPeek.Add((name, value));
            LetPeekGo();
            return;
        }
        var gen = Volatile.Read(ref _playGen);
        QueueMpv(() =>
        {
            if (gen != Volatile.Read(ref _playGen) || _closingWindow) return;
            Volatile.Read(ref _mpv)?.Set(name, value);
        });
    }

    private void LetPeekGo()
    {
        if (_peekLetting || _peek is not { } peek) return;
        _peekLetting = true;
        var asked = MpvPlayer.Now;
        Task.Run(() => peek.Release(800)).ContinueWith(_ => OnUi(() =>
        {
            _peekLetting = false;
            var gen = Volatile.Read(ref _playGen);
            foreach (var (name, value) in _setAfterPeek)
            {
                var n = name;
                var v = value;
                QueueMpv(() => { if (gen == Volatile.Read(ref _playGen) && !_closingWindow) Volatile.Read(ref _mpv)?.Set(n, v); });
            }
            _setAfterPeek.Clear();
            if (_intentAfterPeek is { } intent && _playingVia != null) PlayStream.Intent(intent);
            _intentAfterPeek = null;
            if (_seekAfterPeek is not { } wanted) return;
            _seekAfterPeek = null;
            _log.Write($"seek: after the hover pictures let go ({MpvPlayer.Now - asked:0} ms)");
            SeekNow(wanted.To, wanted.Mode);
        }));
    }

    private void SeekNow(double to, string mode)
    {
        if (Volatile.Read(ref _mpv) is null && !Volatile.Read(ref _mpvRestarting)) return;
        var gen = Volatile.Read(ref _playGen);
        Volatile.Write(ref _seekAt, MpvPlayer.Now);
        QueueMpv(() =>
        {
            if (gen != Volatile.Read(ref _playGen) || _closingWindow || Volatile.Read(ref _mpv) is not { } mpv) return;
            mpv.Command("seek", to.ToString(CultureInfo.InvariantCulture), mode);
        });
    }

    private void Peek(JsonNode msg)
    {
        var t = TryReadDouble(msg["t"], out var tv) ? tv : TryReadDouble(msg["time"], out var timeV) ? timeV : 0;
        var v = ReadInt(msg["v"] ?? msg["id"]);
        if (_playing is not { } now || now.Url.Contains(".m3u8", StringComparison.OrdinalIgnoreCase))
        {
            Post(new { type = "peek", id = v, path = (string?)null, time = t, t, v, none = true });
            return;
        }
        var w = ReadInt(msg["w"]);
        var h = ReadInt(msg["h"]);
        if (w <= 0) w = 320;
        if (h <= 0) h = 180;
        var d = TryReadDouble(msg["d"], out var dv) ? dv : 0;
        if (_peek is { } existing)
        {
            existing.Request(now.Url, now.Auth, t, w, h, d, v);
            return;
        }
        var gen = Volatile.Read(ref _playGen);
        QueueMpv(() =>
        {
            if (gen != Volatile.Read(ref _playGen) || _closingWindow || Volatile.Read(ref _mpv) is not { } mpv) return;
            var target = PictureRules.PeekTarget(mpv.Get("video-target-params/gamma"), mpv.Get("video-target-params/primaries"), mpv.Get("video-target-params/max-luma"));
            OnUi(() =>
            {
                if (gen != Volatile.Read(ref _playGen) || _closingWindow || _playing?.Url != now.Url) return;
                _peek ??= NewPeek(target);
                _peek.Request(now.Url, now.Auth, t, w, h, d, v);
            });
        });
    }

    private void SeekIntent(JsonNode msg)
    {
        if (_playingVia is null) return;
        var t = TryReadDouble(msg["t"], out var tv) ? tv : TryReadDouble(msg["time"], out var timeV) ? timeV : 0;
        _peek?.Hold(3_000);
        if (_peekLetting || _peek is { Holding: true })
        {
            _intentAfterPeek = t;
            LetPeekGo();
            return;
        }
        PlayStream.Intent(t);
    }

    private void PeekAhead(JsonNode msg)
    {
        if (_playing is not { } now || now.Url.Contains(".m3u8", StringComparison.OrdinalIgnoreCase) || (Volatile.Read(ref _mpv) is null && !Volatile.Read(ref _mpvRestarting))) return;
        var d = TryReadDouble(msg["d"], out var dv) ? dv : 0;
        var step = TryReadDouble(msg["step"], out var sv) ? sv : 10;
        var w = ReadInt(msg["w"]);
        var h = ReadInt(msg["h"]);
        if (w <= 0) w = 320;
        if (h <= 0) h = 180;
        var v = ReadInt(msg["v"] ?? msg["id"]);
        var gen = Volatile.Read(ref _playGen);
        QueueMpv(() =>
        {
            if (gen != Volatile.Read(ref _playGen) || _closingWindow || Volatile.Read(ref _mpv) is not { } mpv) return;
            var bytes = long.TryParse(mpv.Get("file-size"), out var size) ? size : 0;
            var target = PictureRules.PeekTarget(mpv.Get("video-target-params/gamma"), mpv.Get("video-target-params/primaries"), mpv.Get("video-target-params/max-luma"));
            OnUi(() =>
            {
                if (gen != Volatile.Read(ref _playGen) || _closingWindow || _playing?.Url != now.Url) return;
                _peek ??= NewPeek(target);
                _peek.MakeAhead(now.Url, now.Auth, d, step, w, h, v, bytes);
            });
        });
    }

    private volatile bool _spare;
    private double _cachedTo, _at, _length;
    private bool _starved, _jumping;
    private long _rangesReadAt, _joinSeenAt;

    private void FollowSpare(string name, object? value)
    {
        switch (name)
        {
            case "time-pos": _at = value as double? ?? 0; break;
            case "demuxer-cache-time": _cachedTo = value as double? ?? 0; break;
            case "duration": _length = value as double? ?? 0; break;
            case "paused-for-cache": _starved = value is true; break;
            case "seeking": _jumping = value is true; break;
            default: return;
        }
        var now = Environment.TickCount64;
        if (Volatile.Read(ref _peek) is not null && now - _rangesReadAt >= 500)
        {
            _rangesReadAt = now;
            if (CacheState.NewRequestComing(Volatile.Read(ref _mpv)?.Get("demuxer-cache-state"))) _joinSeenAt = now;
        }
        _spare = !_starved && !_jumping && now - _joinSeenAt >= 3_000 && _cachedTo - _at >= Math.Min(Math.Max(20, _buffer.Wait), Math.Max(0, _length - _at - 1));
    }

    private const double SpeedSettleMs = 10_000;
    private readonly Lock _bufferGate = new();
    private readonly BufferHysteresis _buffer = new();
    private double _speedBps = -1, _speedSince = -1;
    private long _fileBytes;
    private bool _speedMeasured;

    private void ResetBuffer(MpvPlayer mpv)
    {
        lock (_bufferGate)
        {
            _speedBps = -1;
            _speedSince = -1;
            _speedMeasured = false;
            _fileBytes = 0;
            _buffer.Reset();
        }
        mpv.Set("cache-pause-wait", StartBuffer.UnknownSeconds.ToString("0.###", CultureInfo.InvariantCulture));
    }

    private void FollowBuffer(string name, object? value)
    {
        double speedBps, length, at;
        long fileBytes;
        bool logSpeed;
        lock (_bufferGate)
        {
            if (name == "cache-speed")
            {
                if (value is double s && s > 0)
                {
                    if (_speedSince < 0) _speedSince = MpvPlayer.Now;
                    _speedBps = _speedBps < 0 ? s : 0.8 * _speedBps + 0.2 * s;
                }
            }
            else if (name != "duration") return;
            length = _length;
            if (length <= 0) return;
            fileBytes = _fileBytes;
            speedBps = _speedBps;
            if (_speedSince < 0 || MpvPlayer.Now - _speedSince < SpeedSettleMs) return;
            at = _at;
            logSpeed = !_speedMeasured;
            if (logSpeed) _speedMeasured = true;
        }
        if (logSpeed)
        {
            var recorded = speedBps * 8 / 1e6;
            _ = Task.Run(() => LinkSpeed.Record(recorded));
        }
        if (fileBytes <= 0 && long.TryParse(Volatile.Read(ref _mpv)?.Get("file-size"), out var size) && size > 0)
        {
            lock (_bufferGate) { if (_fileBytes <= 0) _fileBytes = size; fileBytes = _fileBytes; }
        }
        if (fileBytes <= 0) return;
        var plan = StartBuffer.Estimate(fileBytes / length, speedBps, Math.Max(0, length - at));
        var now = MpvPlayer.Now;
        double wait;
        bool slow, shouldLog;
        lock (_bufferGate)
        {
            if (_speedSince < 0) return;
            if (!_buffer.TryUpdate(plan, now, out wait, out slow, out shouldLog)) return;
        }
        Volatile.Read(ref _mpv)?.Set("cache-pause-wait", wait.ToString("0.###", CultureInfo.InvariantCulture));
        var link = speedBps * 8 / 1e6;
        if (shouldLog)
        {
            var rate = fileBytes / length * 8 / 1e6;
            _log.Write($"buffer: waits {wait:0} s of read-ahead; the link gives {link:0.0} Mb/s, the file averages {rate:0.0} Mb/s{(slow ? "; too slow for the rest of this film even at the longest wait" : "")}");
        }
        OnUi(() => Post(new { type = "buffer", wait, slow, link }));
    }

    private string SourceKind()
    {
        if (_playing is not { } p) return "no video";
        if (_playingVia != null) return "exoplay reader";
        if (!p.Url.Contains("://") || p.Url.StartsWith("file:", StringComparison.OrdinalIgnoreCase)) return "local file";
        return p.Url.Contains(".m3u8", StringComparison.OrdinalIgnoreCase) ? "hls" : "direct http";
    }

    private void SetAnime(bool on)
    {
        if (on == _anime) return;
        _anime = on;
        QueuePicture();
    }

    private FramePeek NewPeek((string Trc, string Prim, string Peak) target)
    {
        var peek = new FramePeek(target, () => _spare, _log.Write, OnUi);
        peek.Ready += (asked, at, jpeg, v, gone) =>
        {
            if (jpeg is null)
            {
                OnUi(() =>
                {
                    if (_peek != peek) return;
                    Post(new { type = "peek", id = v, path = (string?)null, time = asked, t = asked, v, none = gone });
                });
                return;
            }
            var path = ScrubStore.WriteFrameFile(v, at, jpeg);
            OnUi(() =>
            {
                if (_peek != peek) return;
                Post(new { type = "peek", id = v, path, time = at, t = asked, v, at, none = path is null });
            });
        };
        return peek;
    }

    private static object Tracks(MpvPlayer mpv)
    {
        var count = int.TryParse(mpv.Get("track-list/count"), out var n) ? n : 0;
        var list = new List<object>();
        for (var i = 0; i < count; i++)
        {
            string? F(string field) => mpv.Get($"track-list/{i}/{field}");
            list.Add(new
            {
                type = F("type"), id = F("id"), lang = F("lang"), title = F("title"), codec = F("codec"),
                selected = F("selected") == "yes", external = F("external") == "yes", forced = F("forced") == "yes",
                channels = F("demux-channel-count"), profile = F("codec-profile"),
                isDefault = F("default") == "yes", hearing = F("hearing-impaired") == "yes",
            });
        }
        return list;
    }

    private static object Chapters(MpvPlayer mpv)
    {
        var count = int.TryParse(mpv.Get("chapter-list/count"), out var n) ? n : 0;
        var list = new List<object>();
        for (var i = 0; i < count; i++)
            list.Add(new { title = mpv.Get($"chapter-list/{i}/title"), time = double.TryParse(mpv.Get($"chapter-list/{i}/time"), NumberStyles.Float, CultureInfo.InvariantCulture, out var t) ? t : 0 });
        return list;
    }

    private static readonly EventWaitHandle? PlayingSignal = AppInfo.OwnData ? null : new(false, EventResetMode.ManualReset, @"Local\ExoCinema.Playing");

    private void SignalPlaying(bool on)
    {
        if (on != _playingNow)
        {
            _playingNow = on;
            LeanNow();
        }
        try { if (on) PlayingSignal?.Set(); else PlayingSignal?.Reset(); }
        catch (ObjectDisposedException) { }
    }

    private void OnProperty(string name, object? value)
    {
        if (_closingWindow) return;
        if (name == "core-idle") SignalPlaying(value is false);
        if (name == "osd-dimensions")
        {
            QueueSubtitlePosition();
            ScheduleUpscaleRecheck(400);
            return;
        }
        FollowSpare(name, value);
        FollowBuffer(name, value);
        FollowFilmHdr(name, value);
        if (name == "paused-for-cache") LogBuffering(value is true);
        if (name == "audio-out-params/format") OnSoundFormat(value as string);
        if (name is "audio-params/channels" or "audio-out-params/channel-count" or "audio-out-params/format") QueueDialogue();
        if (name == "time-pos")
        {
            var now = MpvPlayer.Now;
            if (now - _lastTimePost < 100) return;
            _lastTimePost = now;
            if (value is double pos) _library.Jellyfin.OnTime(pos);
        }
        else if (name == "demuxer-cache-time")
        {
            var now = MpvPlayer.Now;
            if (now - _lastCacheTimePost < 250) return;
            _lastCacheTimePost = now;
        }
        else if (name == "cache-speed")
        {
            var now = MpvPlayer.Now;
            if (now - _lastCacheSpeedPost < 250) return;
            _lastCacheSpeedPost = now;
        }
        OnUi(() =>
        {
            if (name == "pause" && value is bool paused) _library.Jellyfin.OnPause(paused);
            if (name == "volume" && value is double vol) Volatile.Write(ref _volumeState, vol);
            else if (name == "mute" && value is bool muted) Volatile.Write(ref _muteState, muted ? 1 : 0);
            _props[name] = value;
            MediaFollow(name);
            Post(new { type = "prop", name, value });
        });
    }

    private void OnMpvEvent(string name, object? data)
    {
        try { OnMpvEventCore(name, data); }
        catch (Exception e) when (e is not OutOfMemoryException)
        {
            _log.Write($"mpv: an event ({name}) failed ({e.GetType().Name})");
            CrashReport.Keep(null, $"mpv event {name} failed: {AppLog.Trace(e)}", _log.Tail(200).Split('\n'), AppInfo.Data, sendNow: true);
        }
    }

    private void OnMpvEventCore(string name, object? data)
    {
        var endFile = name == "end-file" && data is MpvEndFile ef ? ef : (MpvEndFile?)null;
        var endError = endFile?.Error;
        var endReason = endFile?.Reason;
        if (name == "end-file")
        {
            if (endError is not null) _log.Write($"mpv: the file ended with an error ({endError}; reason {endReason})");
            else _log.Write($"mpv: the file ended (reason {endReason})");
        }
        if (name == "start-file")
        {
            _activeEventGen = Volatile.Read(ref _nextStartGen);
            _firstFrameSeen = false;
            _reconfigSeen = false;
            _lighterForThisVideo = false;
            _smoothOff = false;
            _videoHdrAsked = false;
            _vppHdr = false;
        }
        var eventGen = _activeEventGen;
        var firstFrame = _firstFrameSeen;
        var now = MpvPlayer.Now;
        object? timing = null;
        double? landed = null;
        if (name == "playback-restart")
        {
            landed = double.TryParse(Volatile.Read(ref _mpv)?.Get("time-pos"), NumberStyles.Float, CultureInfo.InvariantCulture, out var pos) ? pos : null;
            data = new { pos = landed };
            if (eventGen == Volatile.Read(ref _playGen))
            {
                var loadAt = Volatile.Read(ref _loadAt);
                var seekAt = Volatile.Read(ref _seekAt);
                if (!_firstFrameSeen && loadAt >= 0)
                {
                    _firstFrameSeen = true;
                    timing = new { what = "first-frame", ms = Math.Round(now - loadAt, 1) };
                    _log.Mark("first-frame", now - loadAt);
                }
                else if (seekAt >= 0)
                {
                    timing = new { what = "seek", ms = Math.Round(now - seekAt, 1) };
                    _log.Mark("seek", now - seekAt);
                    Volatile.Write(ref _seekAt, -1);
                }
            }
        }
        else if (name == "file-loaded")
        {
            var loadAt = Volatile.Read(ref _loadAt);
            if (loadAt >= 0 && eventGen == Volatile.Read(ref _playGen)) _log.Mark("file-loaded", now - loadAt);
        }
        else if (name == "video-reconfig")
        {
            var loadAt = Volatile.Read(ref _loadAt);
            if (loadAt >= 0 && !_reconfigSeen && eventGen == Volatile.Read(ref _playGen))
            {
                _reconfigSeen = true;
                _log.Mark("video-reconfig", now - loadAt);
            }
            QueuePicture();
        }
        else if (name == "audio-reconfig")
        {
            QueueDialogue();
            if (_smoothChosen) QueuePicture();
        }
        OnUi(() =>
        {
            if (_closingWindow) return;
            if (name == "end-file")
            {
                if (eventGen != Volatile.Read(ref _playGen)) return;
                if (endError is null && endReason == 2 && _playing is not null) return;
                if (endError is string failure && _playing is { } direct)
                {
                    if (!firstFrame && Interlocked.Exchange(ref _playingVia, null) is { } via)
                    {
                        PlayStream.Unregister(via);
                        _log.Write($"stream: Exo's reader couldn't open the video ({failure}), FFmpeg's instead");
                        var options = _playOptions ?? "";
                        QueueMpv(() =>
                        {
                            if (eventGen != Volatile.Read(ref _playGen) || _closingWindow || Volatile.Read(ref _mpv) is not { } mpv) return;
                            Volatile.Write(ref _nextStartGen, eventGen);
                            mpv.Command("loadfile", direct.Url, "replace", "-1", options);
                        });
                        return;
                    }
                    if (!firstFrame && _library.Jellyfin.TryNextVersion(failure)) return;
                    CrashReport.Keep("PlaybackFailed", $"PlaybackFailed: mpv ended the file with an error: {failure}",
                        _log.Tail(200).Split('\n'), AppInfo.Data, sendNow: true);
                }
                _library.Jellyfin.OnEnded();
            }
            if (name == "playback-restart")
            {
                if (eventGen != Volatile.Read(ref _playGen)) return;
                if (landed is { } at)
                {
                    _library.Jellyfin.OnTime(at);
                    _props["time-pos"] = at;
                }
                _library.Jellyfin.OnPlaybackRestart();
                MediaFollow("seek");
            }
            if (name == "file-loaded" && eventGen == Volatile.Read(ref _playGen))
            {
                var subs = _library.Jellyfin.TakePendingSubtitles();
                if (subs.Count > 0)
                {
                    QueueMpv(() =>
                    {
                        if (eventGen != Volatile.Read(ref _playGen) || _closingWindow || Volatile.Read(ref _mpv) is not { } mpv) return;
                        foreach (var (url, title, lang) in subs)
                            mpv.Command("sub-add", url, "auto", title, lang);
                    });
                }
            }
            Post(new { type = "event", name, data });
            if (timing != null) Post(new { type = "timing", timing });
        });
    }

    private bool _upscaleOffNoted, _videoHdrOffNoted, _videoHdrScreenNoted;
    private volatile bool _videoHdrAsked;
    private string _vppFilter = "";
    private Timer? _upscaleRecheck;
    private double _upscaleScale;
    private volatile bool _vppHdr;

    private void ScheduleUpscaleRecheck(int delayMs)
    {
        lock (_timerGate)
        {
            if (_closingWindow) return;
            try { (_upscaleRecheck ??= new Timer(_ => QueuePicture())).Change(delayMs, Timeout.Infinite); }
            catch (ObjectDisposedException) { }
        }
    }

    private readonly Lock _pictureGate = new();
    private int _pictureRuns;
    private bool _pictureHigh;
    private volatile bool _lighterForThisVideo;
    private string _pictureSaid = "";
    private static readonly (string, string)[] Balanced = [("scale", "spline36"), ("cscale", "spline36"), ("dscale", "mitchell"), ("deband", "no")];

    private void QueuePicture()
    {
        if (_closingWindow) return;
        if (Interlocked.Increment(ref _pictureRuns) == 1) Task.Run(RunApplyPicture);
    }

    private void RunApplyPicture()
    {
        do
        {
            Volatile.Write(ref _pictureRuns, 1);
            if (_closingWindow) break;
            try { ApplyPicture(); }
            catch (Exception e) when (e is not OutOfMemoryException) { _log.Write($"picture: {AppLog.Kind(e)}"); }
        }
        while (Interlocked.CompareExchange(ref _pictureRuns, 0, 1) != 1);
    }

    private void ApplyPicture(string why = "")
    {
        if (Volatile.Read(ref _mpv) is not { } mpv || _closingWindow) return;
        lock (_pictureGate)
        {
            var high = PictureRules.High(PlayerTuning.Card, PlayerTuning.OnBattery(), _lighterForThisVideo);
            if (high != _pictureHigh)
            {
                if (high) { mpv.Command("apply-profile", "high-quality"); mpv.Set("dscale", PlayerTuning.HighDownscale); }
                else foreach (var (name, value) in Balanced) mpv.Set(name, value);
                _pictureHigh = high;
                _log.Write($"picture: {(high ? "high quality" : "balanced")}{why}");
            }
            ApplyAnime(mpv);
            ApplyVideoProcessor(mpv);
            ApplyMotion(mpv);
            var said = (_pictureHigh ? "High quality" : "Balanced")
                + (_animeChain.Length > 0 ? " · ArtCNN" : _upscaleScale > 0 ? (PlayerTuning.Card.SuperResolution == "intel" ? " · Intel Super Resolution" : " · RTX Super Resolution") : "")
                + (_vppHdr ? " · RTX Video HDR" : "");
            if (said != _pictureSaid)
            {
                _pictureSaid = said;
                OnUi(() => Post(new { type = "picture", text = said }));
            }
            if (_motionSaid != _motionPosted)
            {
                var motion = _motionPosted = _motionSaid;
                OnUi(() => Post(new { type = "motion", text = motion }));
            }
        }
    }

    private volatile bool _smoothChosen, _smoothOff;
    private bool _smoothOn, _motionInterpolate;
    private string _motionSaid = "", _motionPosted = "";

    private void SetSmooth(bool on)
    {
        if (on == _smoothChosen) return;
        _smoothChosen = on;
        _log.Write($"motion: smooth motion {(on ? "chosen" : "not chosen")}");
        if (Volatile.Read(ref _mpv) is not null) QueuePicture();
    }

    private void ApplyMotion(MpvPlayer mpv)
    {
        try
        {
            static double Num(string? s) => double.TryParse(s, NumberStyles.Float, CultureInfo.InvariantCulture, out var v) ? v : 0;
            var playing = mpv.Get("idle-active") == "no";
            var fps = Num(mpv.Get("container-fps")) is > 0 and var c ? c : Num(mpv.Get("estimated-vf-fps"));
            var hz = Num(mpv.Get("display-fps"));
            var battery = PlayerTuning.OnBattery();
            var game = GameRunning();
            var on = playing && PictureRules.SmoothMotion(_smoothChosen, _smoothOff, battery, game, fps, hz);
            var passthrough = mpv.Get("audio-out-params/format")?.StartsWith("spdif", StringComparison.Ordinal) == true;
            var sync = on ? passthrough ? "display-vdrop" : "display-resample" : "audio";
            var interpolate = on && !(hz > 240 || fps > 0 && hz / fps > 10);
            if (on != _smoothOn || on && mpv.Get("video-sync") != sync || interpolate != _motionInterpolate)
            {
                mpv.Set("tscale", interpolate ? "oversample" : "linear");
                mpv.Set("video-sync", sync);
                mpv.Set("interpolation", interpolate ? "yes" : "no");
                _smoothOn = on;
                _motionInterpolate = interpolate;
                _log.Write(on ? $"motion: smooth, {fps:0.###} fps on a {hz:0.###} Hz screen ({sync})" : "motion: as filmed");
            }
            if (_smoothChosen && playing && !on && fps <= 0) ScheduleUpscaleRecheck(2000);
            _motionSaid = on ? $"Smooth · {fps:0.###} fps on {hz:0} Hz"
                : !_smoothChosen || !playing ? ""
                : _smoothOff ? "Off for this video"
                : game ? "Off while a game runs"
                : battery ? "Off on battery"
                : "";
        }
        catch (Exception e) { _log.Write($"motion: {AppLog.Kind(e)}"); }
    }

    private static readonly string AnimeShaders = Path.Combine(AppContext.BaseDirectory, "Shaders", "ArtCNN");
    private volatile bool _anime, _animeOff;
    private string[] _animeChain = [];
    private string? _shaderList;

    private static string[] AnimeChain() => ["Exo_Supersample_ArtCNN_C4F16_DS.glsl", "Exo_Supersample_Downscale.glsl"];

    private void ApplyAnime(MpvPlayer mpv)
    {
        try
        {
            if (!_anime && string.IsNullOrEmpty(_shaderList)) return;
            static double Num(string? s) => double.TryParse(s, NumberStyles.Float, CultureInfo.InvariantCulture, out var v) ? v : 0;
            string[] chain = [];
            var height = Num(mpv.Get("video-params/h"));
            if (_anime && !_mpvWarm)
            {
                OnUi(StartWarmup);
                if (_playing is not null && !_animeWaitLogged)
                {
                    _animeWaitLogged = true;
                    _log.Write("anime: this film plays without ArtCNN (its shaders aren't ready); the next film gets it, or the next start");
                }
            }
            if (_anime && _mpvWarm && _pictureHigh && !_animeOff && height > 0)
            {
                var shownH = Num(mpv.Get("osd-dimensions/h")) - Num(mpv.Get("osd-dimensions/mt")) - Num(mpv.Get("osd-dimensions/mb"));
                if (PictureRules.AnimeUpscale(_anime, _mpvWarm, _pictureHigh, _animeOff, GameRunning(), height, mpv.Get("video-params/gamma"), shownH)) chain = AnimeChain();
            }
            var list = string.Join(";", chain.Select(f => Path.Combine(AnimeShaders, f)));
            _shaderList ??= "";
            if (list == _shaderList) return;
            if (mpv.Set("glsl-shaders", list) < 0) { _log.Write("anime: mpv refused the shaders"); return; }
            _shaderList = list;
            _animeChain = chain;
            _log.Write(chain.Length > 0 ? $"anime: ArtCNN, {height:0}p" : "anime: off");
        }
        catch (Exception e) { _log.Write($"anime: {AppLog.Kind(e)}"); }
    }

    private void ApplyVideoProcessor(MpvPlayer mpv)
    {
        try
        {
            static double Num(string? s) => double.TryParse(s, NumberStyles.Float, CultureInfo.InvariantCulture, out var v) ? v : 0;
            var inv = CultureInfo.InvariantCulture;
            var parts = new List<string>();
            var height = Num(mpv.Get("video-params/h"));
            var card = PlayerTuning.Card;
            var hwdec = mpv.Get("hwdec-current");
            var gamma = mpv.Get("video-params/gamma");
            var anime = _animeChain.Length > 0;
            var game = GameRunning();
            double V(string name) => Num(mpv.Get(name));
            var scale = height > 0
                ? PictureRules.SuperResolutionScale(card, _pictureHigh, PlayerTuning.OnBattery(), anime, hwdec, gamma, game,
                    V("video-params/dw"), V("video-params/dh"),
                    V("osd-dimensions/w") - V("osd-dimensions/ml") - V("osd-dimensions/mr"), V("osd-dimensions/h") - V("osd-dimensions/mt") - V("osd-dimensions/mb"), _upscaleScale)
                : 0;
            var mode = card.SuperResolution;
            var setting = scale > 0 && mode is not null ? mode == "nvidia" ? NvidiaVideo.SuperResolutionSetting() : 1 : null;
            if (scale > 0 && mode is not null)
            {
                if (setting > 0) parts.Add($"scaling-mode={mode}:scale={scale.ToString("0.####", inv)}");
                else if (!_upscaleOffNoted)
                {
                    _upscaleOffNoted = true;
                    _log.Write($"upscaling: RTX Video Super Resolution is {(setting == 0 ? "off" : "unreadable")} in the driver; mpv scales instead");
                }
            }
            var upscaled = parts.Count > 0;

            var hdr = false;
            if (card.VideoHdr && height > 0 && !PictureRules.Hdr(gamma))
            {
                var driverOn = NvidiaVideo.VideoHdrOn();
                if (PictureRules.VideoHdrWanted(card, _pictureHigh, anime, hwdec, gamma, game, driverOn))
                {
                    var screen = DisplayHdr.ForWindow(ActiveDisplayHwnd);
                    hdr = PictureRules.VideoHdrRuns(true, screen?.Enabled == true);
                    if (!hdr && !_videoHdrAsked && !_firstFrameSeen && screen is { Supported: true })
                    {
                        _videoHdrAsked = true;
                        TitleWantsHdr(sdrToHdr: true);
                    }
                    else if (!hdr && !_videoHdrScreenNoted)
                    {
                        _videoHdrScreenNoted = true;
                        _log.Write(screen is { Supported: true }
                            ? "hdr: RTX Video HDR waits for the screen to be in HDR; the film plays in SDR"
                            : "hdr: this screen can't show HDR; RTX Video HDR is not used");
                    }
                }
                else if (driverOn != true && !_videoHdrOffNoted)
                {
                    _videoHdrOffNoted = true;
                    _log.Write($"hdr: RTX Video HDR is {(driverOn == false ? "off" : "unreadable")} in the driver; SDR films stay SDR");
                }
            }
            if (hdr) parts.Add("nvidia-true-hdr");

            var want = parts.Count > 0 ? "@exo-vpp:d3d11vpp=" + string.Join(":", parts) : "";
            if (want == _vppFilter)
            {
                _vppHdr = hdr && want.Length > 0;
                return;
            }
            if (_vppFilter.Length > 0) mpv.Command("vf", "remove", "@exo-vpp");
            if (want.Length > 0 && mpv.Command("vf", "add", want) < 0)
            {
                _log.Write($"video processor: mpv refused {want}");
                want = "";
            }
            _vppFilter = want;
            _upscaleScale = want.Length > 0 && upscaled ? scale : 0;
            _vppHdr = want.Length > 0 && hdr;
            var said = new List<string>();
            if (_upscaleScale > 0) said.Add($"{(mode == "nvidia" ? $"RTX Video Super Resolution (driver quality {setting})" : "Intel Video Super Resolution")}, {height:0}p x{scale:0.##} in a {V("osd-dimensions/w"):0}x{V("osd-dimensions/h"):0} window");
            if (_vppHdr) said.Add($"RTX Video HDR, {height:0}p SDR to HDR10");
            _log.Write(said.Count > 0 ? $"video processor: {string.Join("; ", said)}" : "video processor: off");
            if (_vppHdr) lock (_filmHdrLock) { if (_filmHold is not null) _filmHold.NextIsHdr = true; }
        }
        catch (Exception e) { _log.Write($"video processor: {AppLog.Kind(e)}"); }
    }

    private static bool GameRunning()
    {
        var handle = OpenEventW(0x00100000, false, @"Local\ExoLauncher.GameRunning");
        if (handle == IntPtr.Zero) return false;
        try { return WaitForSingleObject(handle, 0) == 0; }
        finally { CloseHandle(handle); }
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr OpenEventW(uint access, bool inherit, string name);

    [DllImport("kernel32.dll")]
    private static extern uint WaitForSingleObject(IntPtr handle, uint milliseconds);

    [DllImport("kernel32.dll")]
    private static extern bool CloseHandle(IntPtr handle);

    private Timer? _performance;
    private long _drops, _late;

    private void WatchPerformance()
    {
        lock (_timerGate)
        {
            if (_closingWindow) return;
            _performance ??= new Timer(_ => { LogPerformance(); QueuePicture(); }, null, 60_000, 60_000);
        }
    }

    private Timer? _readAheadWatch;
    private readonly Lock _readAheadGate = new();
    private volatile bool _readAheadNetwork;
    private (long Forward, long Back) _readAheadSet = (-1, -1);
    private long _readAheadAt;
    private bool _readAheadLow;

    private void WatchReadAhead()
    {
        lock (_timerGate)
        {
            if (_closingWindow) return;
            _readAheadWatch ??= new Timer(_ => ReadAheadTick(), null, 5_000, 5_000);
        }
    }

    private void ReadAheadTick()
    {
        if (_closingWindow || Volatile.Read(ref _mpv) is not { } mpv || !_readAheadNetwork) return;
        lock (_readAheadGate)
        {
            if (_closingWindow || Volatile.Read(ref _mpv) is not { } current || !_readAheadNetwork) return;
            var (total, available) = SystemMemory.Read();
            if (total <= 0) return;
            var cached = CacheState.CachedBytes(current.Get("demuxer-cache-state"));
            var plan = ReadAhead.Size(total, available, cached);
            var last = _readAheadSet;
            if (plan.ForwardBytes == last.Forward && plan.BackBytes == last.Back && plan.Low == _readAheadLow) return;
            var now = Environment.TickCount64;
            if (last.Forward >= 0)
            {
                var changed = Math.Abs(plan.ForwardBytes - last.Forward) / (double)last.Forward;
                if (changed <= 0.25 && plan.Low == _readAheadLow) return;
                var shrinking = plan.ForwardBytes < last.Forward;
                if (!shrinking && (now - _readAheadAt < 30_000 || _lean || GameRunning())) return;
                if (shrinking && !plan.Low && now - _readAheadAt < 120_000) return;
            }
            var inv = CultureInfo.InvariantCulture;
            current.Set("demuxer-max-bytes", plan.ForwardBytes.ToString(inv));
            current.Set("demuxer-max-back-bytes", plan.BackBytes.ToString(inv));
            var was = _readAheadSet.Forward < 0 ? "" : $" (was {_readAheadSet.Forward / (double)ReadAhead.Gib:0.00} GiB ahead, {_readAheadSet.Back / (double)ReadAhead.Gib:0.00} GiB behind)";
            _log.Write($"read-ahead: {plan.ForwardBytes / (double)ReadAhead.Gib:0.00} GiB ahead, {plan.BackBytes / (double)ReadAhead.Gib:0.00} GiB behind; "
                + $"{available / (double)ReadAhead.Gib:0.0} of {total / (double)ReadAhead.Gib:0.0} GiB free{(plan.Low ? "; memory short, at the floors" : "")}{was}");
            _readAheadSet = (plan.ForwardBytes, plan.BackBytes);
            _readAheadLow = plan.Low;
            _readAheadAt = now;
        }
    }

    private const int DropsThatLighten = 60;

    private void LogPerformance()
    {
        if (Volatile.Read(ref _mpv) is not { } mpv || _closingWindow) return;
        try
        {
            long N(string name) => long.TryParse(mpv.Get(name), out var v) ? v : 0;
            long drops = N("frame-drop-count"), late = N("vo-delayed-frame-count");
            if (drops < _drops || late < _late) (_drops, _late) = (0, 0);
            var (newDrops, newLate) = (drops - _drops, late - _late);
            (_drops, _late) = (drops, late);
            if (mpv.Get("pause") != "no" || mpv.Get("idle-active") == "yes") return;
            if (newDrops >= DropsThatLighten)
            {
                if (_pictureHigh && !_lighterForThisVideo && _animeChain.Length > 0)
                {
                    _animeOff = true;
                    _log.Write($"anime: ArtCNN off for this video, after {newDrops} dropped frames in a minute");
                    ApplyPicture();
                }
                else if (_pictureHigh && !_lighterForThisVideo)
                {
                    _lighterForThisVideo = true;
                    ApplyPicture($" for this video, after {newDrops} dropped frames in a minute");
                }
                else if (_smoothOn && !_smoothOff)
                {
                    _smoothOff = true;
                    _log.Write($"motion: smooth motion off for this video, after {newDrops} dropped frames in a minute");
                    ApplyPicture();
                }
            }
            static double Num(string? s) => double.TryParse(s, NumberStyles.Float, CultureInfo.InvariantCulture, out var v) ? v : 0;
            var link = Num(mpv.Get("cache-speed")) * 8 / 1e6;
            var bitrate = (Num(mpv.Get("video-bitrate")) + Num(mpv.Get("audio-bitrate"))) / 1e6;
            if (bitrate > 0 && link > bitrate * 1.5) LinkSpeed.Record(link);
            var fps = double.TryParse(mpv.Get("container-fps"), NumberStyles.Float, CultureInfo.InvariantCulture, out var f) ? f : 0;
            var motion = _smoothOn ? $" · smooth on {Num(mpv.Get("display-fps")):0.###} Hz, {mpv.Get("mistimed-frame-count") ?? "0"} mistimed" : "";
            var output = _vppHdr ? $" · out {mpv.Get("video-out-params/gamma")} to a {mpv.Get("video-target-params/gamma")} screen" : "";
            _log.Write($"playing: {newDrops} dropped, {newLate} late in the last minute · {mpv.Get("hwdec-current")} · {mpv.Get("video-params/w")}x{mpv.Get("video-params/h")} {mpv.Get("video-format")} {mpv.Get("video-params/gamma")} · {fps:0.###} fps{motion}{output}");
        }
        catch (Exception e) { _log.Write($"playing: {AppLog.Kind(e)}"); }
    }

    private double _bufferingSince = -1;

    private void LogBuffering(bool waiting)
    {
        if (Volatile.Read(ref _mpv) is not { } mpv) return;
        if (waiting) { _bufferingSince = MpvPlayer.Now; return; }
        if (_bufferingSince < 0) return;
        var seconds = (MpvPlayer.Now - _bufferingSince) / 1000;
        _bufferingSince = -1;
        static double Num(string? s) => double.TryParse(s, NumberStyles.Float, CultureInfo.InvariantCulture, out var v) ? v : 0;
        var speed = Num(mpv.Get("cache-speed")) * 8 / 1e6;
        var needs = (Num(mpv.Get("video-bitrate")) + Num(mpv.Get("audio-bitrate"))) / 1e6;
        var ahead = Num(mpv.Get("demuxer-cache-duration"));
        var size = Num(mpv.Get("file-size"));
        var length = Num(mpv.Get("duration"));
        var rate = length > 0 ? size * 8 / length / 1e6 : 0;
        _log.Write($"buffering: {seconds:0.0} s; {ahead:0.0} s read ahead; the link gave {speed:0.0} Mb/s, the video needs {needs:0.0} Mb/s, the file averages {rate:0.0} Mb/s; wait {_buffer.Wait:0} s; {SourceKind()}; hwdec {mpv.Get("hwdec-current") ?? "none"}; {mpv.Get("frame-drop-count") ?? "0"} frames dropped so far");
        if (seconds >= 1)
        {
            var recorded = speed;
            _ = Task.Run(() => LinkSpeed.Record(recorded));
        }
    }
}
