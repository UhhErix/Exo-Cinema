using System.Globalization;
using System.Text;
using System.Text.Json.Nodes;

namespace ExoCinema.Host;

internal sealed partial class CinemaHost
{
    public static string GlassShader { get; } = Path.Combine(AppContext.BaseDirectory, "Shaders", "exo-glass.glsl");
    private const int GlassShapes = 8;

    private JsonNode? _glass;
    private int _glassRuns;
    private string _glassOpts = "", _subPos = "";
    private bool _glassFailed;

    private void SetGlass(JsonNode msg)
    {
        Volatile.Write(ref _glass, msg);
        QueueGlass();
    }

    private void QueueGlass()
    {
        if (Interlocked.Increment(ref _glassRuns) == 1) Task.Run(ApplyGlass);
    }

    private void ApplyGlass()
    {
        do
        {
            Volatile.Write(ref _glassRuns, 1);
            try { ApplyGlass(Volatile.Read(ref _glass)); }
            catch (Exception e) { _log.Write($"glass: {AppLog.Kind(e)}"); }
        }
        while (Interlocked.CompareExchange(ref _glassRuns, 0, 1) != 1);
    }

    private void ApplyGlass(JsonNode? msg)
    {
        if (Volatile.Read(ref _mpv) is not { } mpv || msg is null) return;
        double Osd(string name) => double.TryParse(mpv.Get("osd-dimensions/" + name), NumberStyles.Float, CultureInfo.InvariantCulture, out var v) ? v : 0;
        double left = Osd("ml"), top = Osd("mt"), height = Osd("h");

        var shapes = msg["rects"] as JsonArray ?? msg["shapes"] as JsonArray ?? [];
        var n = _glassFailed ? 0 : Math.Min(shapes.Count, GlassShapes);
        var o = new StringBuilder(Inv($"exoN={n},exoScale={(double?)msg["scale"] ?? 1:0.###}"));
        for (var i = 0; i < n; i++)
        {
            var s = shapes[i]!;
            double F(string key) => (double?)s[key] ?? 0;
            o.Append(Inv($",exo{i}x={F("x") - left:0.#},exo{i}y={F("y") - top:0.#},exo{i}w={F("w"):0.#},exo{i}h={F("h"):0.#},exo{i}r={F("r"):0.#},exo{i}k={F("k"):0},exo{i}a={F("a"):0.##}"));
        }
        var opts = o.ToString();
        if (opts != _glassOpts && mpv.Set("glsl-shader-opts", opts) >= 0)
        {
            _glassOpts = opts;
            QueuePicture();
        }

        var lift = (double?)msg["lift"] ?? 0;
        var pos = height > 0 && lift > 0 ? Math.Clamp(100 - (lift - 22 * height / 720) / height * 100, 50, 100) : 100;
        var subPos = pos.ToString("0.#", CultureInfo.InvariantCulture);
        if (subPos != _subPos && mpv.Set("sub-pos", subPos) >= 0) _subPos = subPos;
    }

    private void OnMpvLog(string text)
    {
        _log.Write(text);
        if (_glassFailed || !text.StartsWith("[vo/gpu-next") || !text.Contains("shader", StringComparison.OrdinalIgnoreCase)) return;
        _glassFailed = true;
        OnUi(() => Post(new { type = "video-glass", ok = false }));
        QueueGlass();
    }

    private static string Inv(FormattableString s) => s.ToString(CultureInfo.InvariantCulture);
}
