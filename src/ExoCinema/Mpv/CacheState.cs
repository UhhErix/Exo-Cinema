using System.Text.Json;

namespace ExoCinema.Mpv;

/// <summary>What the player's cache (mpv's demuxer-cache-state, as JSON) says about its next request to the host.</summary>
internal static class CacheState
{
    /// <summary>
    /// Whether the cache holds a stretch after the one it's reading into (after a seek back), or it's reading outside
    /// what it holds: either way mpv opens a new request soon, and opens it before closing the one it has.
    /// </summary>
    public static long CachedBytes(string? json)
    {
        if (json is null) return 0;
        try
        {
            using var doc = JsonDocument.Parse(json);
            var root = doc.RootElement;
            long N(string name) => root.TryGetProperty(name, out var v) && v.ValueKind == JsonValueKind.Number && v.TryGetInt64(out var n) && n > 0 ? n : 0;
            return N("fw-bytes") + N("file-cache-bytes");
        }
        catch (Exception e) when (e is JsonException or InvalidOperationException or KeyNotFoundException)
        {
            return 0;
        }
    }

    public static bool NewRequestComing(string? json)
    {
        if (json is null) return false;
        try
        {
            using var doc = JsonDocument.Parse(json);
            var root = doc.RootElement;
            if (!root.TryGetProperty("seekable-ranges", out var ranges) || ranges.ValueKind != JsonValueKind.Array || !root.TryGetProperty("reader-pts", out var r) || r.ValueKind != JsonValueKind.Number) return false;
            var reader = r.GetDouble();
            var end = double.NaN;
            var maxStart = double.NegativeInfinity;
            var count = 0;
            foreach (var range in ranges.EnumerateArray())
            {
                if (range.ValueKind != JsonValueKind.Object) continue;
                if (!range.TryGetProperty("start", out var sProp) || sProp.ValueKind != JsonValueKind.Number) continue;
                if (!range.TryGetProperty("end", out var eProp) || eProp.ValueKind != JsonValueKind.Number) continue;
                var start = sProp.GetDouble();
                var rangeEnd = eProp.GetDouble();
                count++;
                if (start > maxStart) maxStart = start;
                if (start <= reader + 0.5 && reader <= rangeEnd + 0.5)
                    end = rangeEnd;
            }
            return double.IsNaN(end) ? count > 0 : maxStart > end;
        }
        catch (Exception e) when (e is JsonException or InvalidOperationException or KeyNotFoundException)
        {
            return false;
        }
    }
}
