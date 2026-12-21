namespace ExoCinema.Mpv;

internal static class ReadAhead
{
    public const long Mib = 1L << 20, Gib = 1L << 30;

    public const long Floor = 256 * Mib;

    public const long MinBack = 64 * Mib;

    public const long MaxForward = 1024 * Mib;

    public const long MaxBack = 256 * Mib;

    public const double ForwardShare = 0.5;

    public const double BackShare = 0.25;

    public const double LowShare = 0.15;

    public readonly record struct Plan(long ForwardBytes, long BackBytes, bool Low);

    public static Plan Size(long totalBytes, long availableBytes) => Size(totalBytes, availableBytes, 0);

    public static Plan Size(long totalBytes, long availableBytes, long currentCacheBytes)
    {
        var effective = Math.Max(0, availableBytes) + Math.Max(0, currentCacheBytes);
        if (totalBytes > 0 && effective < totalBytes * LowShare) return new Plan(Floor, MinBack, true);
        var forward = Math.Clamp((long)(effective * ForwardShare), Floor, MaxForward);
        var back = Math.Clamp((long)(forward * BackShare), MinBack, MaxBack);
        return new Plan(forward, back, false);
    }
}
