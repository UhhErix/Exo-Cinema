using System.Text.Json;
using ExoCinema.Mpv;

namespace ExoCinema.Host;

internal sealed partial class CinemaHost
{
    private readonly object _filmHdrLock = new();
    private DisplayHdr.Screen? _filmHdrOn;
    private ushort[]? _filmRamp;
    private int _filmSwitching;
    private FilmHdrHold? _filmHold;

    private static string FilmMarkerPath => Path.Combine(AppInfo.Data, HdrFilms.MarkerFile);

    private sealed class FilmHdrHold
    {
        public readonly long SinceMs = Environment.TickCount64;
        public bool NextIsHdr;
    }

    private void FollowFilmHdr(string name, object? value)
    {
        if (name == "eof-reached" && value is true) { EndFilmTitle(); return; }
        if (name != "video-params/gamma" || value is not string gamma || !PictureRules.Hdr(gamma)) return;
        TitleWantsHdr(sdrToHdr: false);
    }

    private void TitleWantsHdr(bool sdrToHdr)
    {
        lock (_filmHdrLock)
        {
            if (_filmHold is not null) _filmHold.NextIsHdr = true;
            if (_filmHdrOn is not null) return;
        }
        if (Interlocked.Exchange(ref _filmSwitching, 1) == 1) return;
        var gen = Volatile.Read(ref _playGen);
        var mpv = Volatile.Read(ref _mpv);
        var pausedHere = mpv is not null && !_firstFrameSeen && mpv.Get("pause") == "no";
        if (pausedHere) mpv!.Set("pause", "yes");
        Task.Run(() =>
        {
            try { SwitchFilmHdrOn(sdrToHdr); }
            finally
            {
                if (sdrToHdr) ApplyPicture();
                if (pausedHere && !_closingWindow && gen == Volatile.Read(ref _playGen))
                    Volatile.Read(ref _mpv)?.Set("pause", "no");
                Interlocked.Exchange(ref _filmSwitching, 0);
            }
        });
    }

    private void SwitchFilmHdrOn(bool sdrToHdr)
    {
        if (HostMode.IsDisposable) return;
        var screen = DisplayHdr.ForWindow(ActiveDisplayHwnd);
        var gaming = GameRunning();
        if (!HdrFilms.ShouldSwitchOn(titleIsHdr: true, screenSupportsHdr: screen?.Supported == true, screenHdrOn: screen?.Enabled == true, gameRunning: gaming))
        {
            if (screen is { Supported: true, Enabled: true }) _log.Write("hdr: this screen is already in HDR; left as it is");
            else if (gaming) _log.Write("hdr: not switched, a game is running");
            else if (screen is { Supported: false }) _log.Write("hdr: this screen can't show HDR; the title plays in SDR");
            return;
        }
        lock (_filmHdrLock)
        {
            var ramp = DisplayHdr.ReadRamp(screen!.GdiName);
            AtomicFile.WriteAllText(FilmMarkerPath, HdrFilms.MarkerJson(screen.DevicePath, screen.GdiName));
            if (!DisplayHdr.Set(screen, true))
            {
                DeleteFilmMarker();
                _log.Write("hdr: Windows did not switch HDR on for this screen");
                return;
            }
            _filmHdrOn = screen;
            _filmRamp = ramp;
        }
        var reached = WaitForFilmHdr(screen.DevicePath, true);
        _log.Write(reached
            ? $"hdr: HDR on for this film's screen ({screen.RefreshHz:0} Hz), before the first frame{(sdrToHdr ? ", for RTX Video HDR" : "")}"
            : "hdr: the screen did not report HDR in time; the film starts anyway and HDR goes off when it ends");
    }

    private static bool WaitForFilmHdr(string devicePath, bool want)
    {
        var until = Environment.TickCount64 + HdrFilms.SwitchWaitMs;
        while (true)
        {
            if (HdrFilms.Reached(want, DisplayHdr.Find(devicePath)?.Enabled)) return true;
            if (Environment.TickCount64 >= until) return false;
            Thread.Sleep(200);
        }
    }

    private void EndFilmTitle()
    {
        lock (_filmHdrLock)
        {
            if (_filmHdrOn is null) return;
            var hold = new FilmHdrHold();
            _filmHold = hold;
            _log.Write("hdr: the title ended; HDR stays on a moment, for a next HDR title");
            _ = WatchFilmHold(hold);
        }
    }

    private async Task WatchFilmHold(FilmHdrHold hold)
    {
        try
        {
            while (true)
            {
                await Task.Delay(250);
                var playingHdr = HdrTitlePlayingNow();
                lock (_filmHdrLock)
                {
                    if (!ReferenceEquals(_filmHold, hold)) return;
                    switch (HdrFilms.Hold(hold.NextIsHdr || playingHdr, hold.SinceMs, Environment.TickCount64))
                    {
                        case HdrFilms.HoldStep.Keep:
                            _filmHold = null;
                            _log.Write("hdr: the next title is HDR too; HDR stays on");
                            return;
                        case HdrFilms.HoldStep.Restore:
                            RestoreFilmHdr("no HDR title followed");
                            return;
                    }
                }
            }
        }
        catch (Exception ex)
        {
            _log.Write("hdr: hold: " + ex.GetType().Name);
            try { RestoreFilmHdr("the hold failed"); } catch (Exception) { }
        }
    }

    private bool HdrTitlePlayingNow()
    {
        try
        {
            var mpv = Volatile.Read(ref _mpv);
            return mpv is not null && HdrFilms.HdrTitlePlaying(mpv.Get("idle-active"), mpv.Get("eof-reached"), mpv.Get("video-params/gamma"), _vppHdr);
        }
        catch (ObjectDisposedException) { return false; }
    }

    private void RestoreFilmHdr(string why)
    {
        if (TryRestoreFilmHdr(why)) return;
        _ = RetryRestoreFilmHdr(why);
    }

    private bool TryRestoreFilmHdr(string why)
    {
        lock (_filmHdrLock)
        {
            _filmHold = null;
            if (_filmHdrOn is not { } owned) return true;
            var now = DisplayHdr.Find(owned.DevicePath);
            if (now is not null && now.Enabled && !DisplayHdr.Set(now, false))
            {
                _log.Write($"hdr: Windows did not turn HDR off ({why}); will try again");
                return false;
            }
            if (now is not null && _filmRamp is { } ramp) DisplayHdr.WriteRamp(now.GdiName, ramp);
            _filmHdrOn = null;
            _filmRamp = null;
            DeleteFilmMarker();
            _log.Write($"hdr: HDR back off for this screen, {why}");
            return true;
        }
    }

    private async Task RetryRestoreFilmHdr(string why)
    {
        try
        {
            for (var attempt = 2; HdrFilms.HasRetryLeft(attempt); attempt++)
            {
                await Task.Delay(HdrFilms.RestoreRetryMs);
                if (HdrTitlePlayingNow())
                {
                    _log.Write("hdr: an HDR title is playing; HDR stays on until it ends");
                    return;
                }
                if (TryRestoreFilmHdr($"{why}, try {attempt} of {HdrFilms.RestoreAttempts}")) return;
            }
            _log.Write("hdr: Windows still refuses to turn HDR off; the marker stays and the next start tries again");
        }
        catch (Exception ex) { _log.Write("hdr: restore: " + ex.GetType().Name); }
    }

    private void RecoverFilmHdr()
    {
        if (HostMode.IsDisposable) return;
        try
        {
            if (!File.Exists(FilmMarkerPath)) return;
            var marker = HdrFilms.ParseMarker(File.ReadAllText(FilmMarkerPath));
            var screen = marker is null ? null : DisplayHdr.Find(marker.DevicePath);
            var action = HdrFilms.AtStart(true, screen is not null, screen?.Enabled == true);
            if (action == HdrFilms.StartAction.TurnOff)
            {
                if (!DisplayHdr.Set(screen!, false))
                {
                    _log.Write("hdr: Windows did not turn HDR off at start; tried again next start");
                    return;
                }
                _log.Write("hdr: HDR turned back off; the last run ended before it could");
            }
            DeleteFilmMarker();
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException) { _log.Write("hdr: marker: " + ex.GetType().Name); }
    }

    private static void DeleteFilmMarker()
    {
        try { File.Delete(FilmMarkerPath); } catch (IOException) { } catch (UnauthorizedAccessException) { }
    }

    private void LogPlan()
    {
        try
        {
            var (total, free) = SystemMemory.Read();
            var now = DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
            var measured = LinkSpeed.MeasuredAt;
            var screen = DisplayHdr.ForWindow(ActiveDisplayHwnd);
            var plan = PlaybackPlan.Decide(new PlaybackPlan.Input(
                PlayerTuning.Card, PlayerTuning.OnBattery(), GameRunning(), total, free,
                LinkSpeed.Fresh(now), measured is > 0 and var at ? (now - at) / 86_400_000.0 : null,
                NeedMbps: null, BytesPerSecond: null, RemainingSeconds: 0,
                RefreshHz: screen?.RefreshHz, DisplayHdr: screen?.Supported));
            _log.Write(plan.Line);
        }
        catch (Exception e) { _log.Write("plan: " + AppLog.Kind(e)); }
    }
}
