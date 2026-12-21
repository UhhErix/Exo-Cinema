using System.Globalization;
using System.Text.Json.Nodes;

namespace ExoCinema.Host;

internal sealed partial class CinemaHost
{
    private double _subtitleLift = -1;
    private int _subtitleRequests;
    private string _subPos = "";

    private void SetSubtitleLift(JsonNode msg)
    {
        var lift = msg["lift"] is JsonValue value && value.TryGetValue<double>(out var pixels)
            && double.IsFinite(pixels) && pixels > 0 ? pixels : 0;
        Volatile.Write(ref _subtitleLift, lift);
        QueueSubtitlePosition();
    }

    private void QueueSubtitlePosition()
    {
        if (_closingWindow || Volatile.Read(ref _subtitleLift) < 0) return;
        if (Interlocked.Increment(ref _subtitleRequests) == 1) Task.Run(ApplySubtitlePosition);
    }

    private void ApplySubtitlePosition()
    {
        do
        {
            Volatile.Write(ref _subtitleRequests, 1);
            try
            {
                if (_closingWindow || Volatile.Read(ref _mpv) is not { } mpv) continue;
                var lift = Volatile.Read(ref _subtitleLift);
                var height = 0d;
                if (lift > 0) double.TryParse(mpv.Get("osd-dimensions/h"), NumberStyles.Float, CultureInfo.InvariantCulture, out height);
                var pos = SubtitlePosition(height, lift).ToString("0.#", CultureInfo.InvariantCulture);
                if (pos != _subPos && mpv.Set("sub-pos", pos) >= 0 && ReferenceEquals(Volatile.Read(ref _mpv), mpv)) _subPos = pos;
            }
            catch (Exception e) { _log.Write($"subtitle position: {AppLog.Kind(e)}"); }
        }
        while (Interlocked.CompareExchange(ref _subtitleRequests, 0, 1) != 1);
    }

    internal static double SubtitlePosition(double height, double lift) =>
        double.IsFinite(height) && height > 0 && double.IsFinite(lift) && lift > 0
            ? Math.Clamp(100 - (lift / height - 22.0 / 720) * 100, 50, 100)
            : 100;

    private void OnMpvLog(string text) => _log.Write(text);
}
