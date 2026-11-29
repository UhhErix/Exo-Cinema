using System.Globalization;

namespace ExoCinema.Host;

public readonly record struct LaunchBounds(int X, int Y, int Width, int Height);

public sealed record LaunchArgs(string? Media, LaunchBounds? Bounds, bool FullScreen)
{
    public static LaunchArgs Parse(string[] args)
    {
        string? media = null;
        LaunchBounds? bounds = null;
        var full = false;
        for (var i = 0; i < args.Length; i++)
        {
            var arg = args[i];
            if (string.IsNullOrEmpty(arg)) continue;
            if (arg.Equals("--host-pipe", StringComparison.OrdinalIgnoreCase) ||
                arg.Equals("--rune-ui-path", StringComparison.OrdinalIgnoreCase))
            {
                if (i + 1 < args.Length) i++;
                continue;
            }
            if (arg.StartsWith("--host-pipe=", StringComparison.OrdinalIgnoreCase) ||
                arg.StartsWith("--rune-ui-path=", StringComparison.OrdinalIgnoreCase))
            {
                continue;
            }
            switch (arg)
            {
                case "--bounds" when i + 1 < args.Length:
                    var parts = args[++i].Split(',');
                    if (parts.Length == 4 &&
                        int.TryParse(parts[0], NumberStyles.Integer, CultureInfo.InvariantCulture, out var x) &&
                        int.TryParse(parts[1], NumberStyles.Integer, CultureInfo.InvariantCulture, out var y) &&
                        int.TryParse(parts[2], NumberStyles.Integer, CultureInfo.InvariantCulture, out var w) &&
                        int.TryParse(parts[3], NumberStyles.Integer, CultureInfo.InvariantCulture, out var h))
                    {
                        bounds = new LaunchBounds(x, y, w, h);
                    }
                    break;
                case "--fullscreen":
                    full = true;
                    break;
                default:
                    if (!arg.StartsWith("--", StringComparison.Ordinal)) media ??= arg;
                    break;
            }
        }
        return new LaunchArgs(media, bounds, full);
    }
}
