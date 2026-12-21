using System.Globalization;
using System.Runtime.InteropServices.WindowsRuntime;
using System.Text.Json.Nodes;
using Windows.Media;
using Windows.Storage.Streams;

namespace ExoCinema.Host;

internal sealed partial class CinemaHost
{
    private SystemMediaTransportControls? _media;
    private bool _mediaOn;
    private int _mediaItem;
    private double _mediaTimelineAt = -1;

    private SystemMediaTransportControls? Media()
    {
        if (_media != null) return _media;
        if (_video.Hwnd == IntPtr.Zero) return null;
        try
        {
            var media = SystemMediaTransportControlsInterop.GetForWindow(_video.Hwnd);
            media.IsPlayEnabled = media.IsPauseEnabled = true;
            media.IsFastForwardEnabled = media.IsRewindEnabled = true;
            media.ButtonPressed += (_, e) => OnUi(() => OnMediaButton(e.Button));
            media.PlaybackPositionChangeRequested += (_, e) => OnUi(() => MediaSeek(e.RequestedPlaybackPosition.TotalSeconds, "absolute"));
            _media = media;
        }
        catch (Exception e) { _log.Write($"media controls: {AppLog.Kind(e)}"); }
        return _media;
    }

    private async void SetMedia(JsonNode msg)
    {
        try
        {
            if (Media() is not { } media) return;
            if ((bool?)msg["off"] == true)
            {
                _mediaOn = false;
                _mediaItem++;
                media.PlaybackStatus = MediaPlaybackStatus.Closed;
                media.DisplayUpdater.ClearAll();
                media.DisplayUpdater.Update();
                media.IsEnabled = false;
                return;
            }
            if (msg["next"] is JsonValue nextVal && nextVal.TryGetValue<bool>(out var next))
            {
                media.IsNextEnabled = next;
                return;
            }
            var item = ++_mediaItem;
            _mediaOn = true;
            _mediaTimelineAt = -1;
            media.IsEnabled = true;
            media.IsNextEnabled = false;
            media.PlaybackStatus = _props.GetValueOrDefault("pause") is true ? MediaPlaybackStatus.Paused : MediaPlaybackStatus.Playing;
            var shown = media.DisplayUpdater;
            shown.ClearAll();
            shown.Type = MediaPlaybackType.Video;
            shown.VideoProperties.Title = (string?)msg["title"] ?? "";
            shown.VideoProperties.Subtitle = (string?)msg["subtitle"] ?? "";
            shown.Update();
            if ((string?)msg["image"] is not { Length: > 0 } image
                || !Uri.TryCreate(image, UriKind.Absolute, out var cover) || cover.Scheme is not ("http" or "https")) return;
            if (await _art.GetAsync(cover.AbsoluteUri).ConfigureAwait(false) is not { } bytes || item != _mediaItem) return;
            var file = await CoverFileAsync(bytes, item).ConfigureAwait(false);
            if (item != _mediaItem) return;
            var storageFile = await Windows.Storage.StorageFile.GetFileFromPathAsync(file);
            OnUi(() =>
            {
                if (item != _mediaItem || _closingWindow) return;
                try
                {
                    shown.Thumbnail = RandomAccessStreamReference.CreateFromFile(storageFile);
                    shown.Update();
                }
                catch (Exception e) { _log.Write($"media controls: {AppLog.Kind(e)}"); }
            });
        }
        catch (Exception e) { _log.Write($"media controls: {AppLog.Kind(e)}"); }
    }

    private static async Task<string> CoverFileAsync(byte[] bytes, int item)
    {
        var dir = Path.Combine(AppInfo.Data, "cache");
        Directory.CreateDirectory(dir);
        foreach (var old in Directory.EnumerateFiles(dir, "now-playing-*.jpg")) try { File.Delete(old); } catch (IOException) { }
        using var input = new InMemoryRandomAccessStream();
        await input.WriteAsync(bytes.AsBuffer());
        input.Seek(0);
        var decoder = await Windows.Graphics.Imaging.BitmapDecoder.CreateAsync(input);
        var scale = Math.Min(1, 480.0 / decoder.PixelHeight);
        var transform = new Windows.Graphics.Imaging.BitmapTransform
        {
            ScaledWidth = (uint)Math.Max(1, Math.Round(decoder.PixelWidth * scale)),
            ScaledHeight = (uint)Math.Max(1, Math.Round(decoder.PixelHeight * scale)),
            InterpolationMode = Windows.Graphics.Imaging.BitmapInterpolationMode.Fant,
        };
        var pixels = await decoder.GetPixelDataAsync(Windows.Graphics.Imaging.BitmapPixelFormat.Bgra8, Windows.Graphics.Imaging.BitmapAlphaMode.Ignore,
            transform, Windows.Graphics.Imaging.ExifOrientationMode.RespectExifOrientation, Windows.Graphics.Imaging.ColorManagementMode.ColorManageToSRgb);
        using var output = new InMemoryRandomAccessStream();
        var quality = new Windows.Graphics.Imaging.BitmapPropertySet { ["ImageQuality"] = new Windows.Graphics.Imaging.BitmapTypedValue(0.9f, Windows.Foundation.PropertyType.Single) };
        var encoder = await Windows.Graphics.Imaging.BitmapEncoder.CreateAsync(Windows.Graphics.Imaging.BitmapEncoder.JpegEncoderId, output, quality);
        encoder.SetPixelData(Windows.Graphics.Imaging.BitmapPixelFormat.Bgra8, Windows.Graphics.Imaging.BitmapAlphaMode.Ignore,
            transform.ScaledWidth, transform.ScaledHeight, 96, 96, pixels.DetachPixelData());
        await encoder.FlushAsync();
        var jpeg = new byte[output.Size];
        using (var read = output.GetInputStreamAt(0).AsStreamForRead()) read.ReadExactly(jpeg);
        var path = Path.Combine(dir, $"now-playing-{item}.jpg");
        await File.WriteAllBytesAsync(path, jpeg);
        return path;
    }

    private void OnMediaButton(SystemMediaTransportControlsButton button)
    {
        if (Volatile.Read(ref _mpv) is not { } mpv || !_mediaOn) return;
        switch (button)
        {
            case SystemMediaTransportControlsButton.Play: QueueMpv(() => mpv.Set("pause", "no")); break;
            case SystemMediaTransportControlsButton.Pause: QueueMpv(() => mpv.Set("pause", "yes")); break;
            case SystemMediaTransportControlsButton.FastForward: MediaSeek(10, "relative"); break;
            case SystemMediaTransportControlsButton.Rewind: MediaSeek(-10, "relative"); break;
            case SystemMediaTransportControlsButton.Next: Post(new { type = "media-key", key = "next" }); break;
        }
    }

    private void MediaSeek(double to, string mode)
    {
        if (Volatile.Read(ref _mpv) is not { } mpv || !_mediaOn) return;
        Volatile.Write(ref _seekAt, Mpv.MpvPlayer.Now);
        QueueMpv(() => mpv.Command("seek", to.ToString(CultureInfo.InvariantCulture), mode));
    }

    private void MediaFollow(string name)
    {
        if (!_mediaOn || _media is not { } media) return;
        if (name == "pause")
        {
            media.PlaybackStatus = _props.GetValueOrDefault("pause") is true ? MediaPlaybackStatus.Paused : MediaPlaybackStatus.Playing;
            _mediaTimelineAt = -1;
        }
        if (name is not ("pause" or "duration" or "time-pos" or "seek")) return;
        if (_props.GetValueOrDefault("duration") is not double duration || duration <= 0) return;
        var now = Environment.TickCount64;
        if (name == "time-pos" && _mediaTimelineAt >= 0 && now - _mediaTimelineAt < 5000) return;
        _mediaTimelineAt = now;
        var position = _props.GetValueOrDefault("time-pos") is double p ? p : 0;
        media.UpdateTimelineProperties(new SystemMediaTransportControlsTimelineProperties
        {
            StartTime = TimeSpan.Zero,
            EndTime = TimeSpan.FromSeconds(duration),
            MinSeekTime = TimeSpan.Zero,
            MaxSeekTime = TimeSpan.FromSeconds(duration),
            Position = TimeSpan.FromSeconds(Math.Clamp(position, 0, duration)),
        });
    }
}
