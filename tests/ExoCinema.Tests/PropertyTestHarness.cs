using System.Globalization;
using System.Text;

namespace ExoCinema.Tests;

internal sealed record PropertySpec(string CommitSha, string Subsystem, string BugClass, string Invariant);

internal sealed class PropRng
{
    private ulong _state;

    internal PropRng(ulong seed)
    {
        var env = Environment.GetEnvironmentVariable("EXO_PROPTEST_SEED");
        var mix = ulong.TryParse(env, NumberStyles.Integer, CultureInfo.InvariantCulture, out var parsed)
            ? parsed * 0x9E37_79B9_7F4A_7C15UL
            : 0UL;
        var s = seed ^ mix;
        _state = s == 0 ? 0xD1B5_4A32_D192_ED03UL : s;
    }

    internal ulong NextUInt64()
    {
        _state += 0x9E37_79B9_7F4A_7C15UL;
        var z = _state;
        z = (z ^ (z >> 30)) * 0xBF58_476D_1CE4_E5B9UL;
        z = (z ^ (z >> 27)) * 0x94D0_49BB_1331_11EBUL;
        return z ^ (z >> 31);
    }

    internal uint NextUInt32() => (uint)(NextUInt64() >> 32);

    internal byte NextByte() => (byte)(NextUInt64() >> 56);

    internal bool NextBool() => (NextUInt64() & 1UL) != 0;

    internal int NextInt(int maxExclusive) => maxExclusive <= 1 ? 0 : (int)(NextUInt64() % (ulong)maxExclusive);

    internal int RangeInt(int minInclusive, int maxInclusive)
    {
        if (minInclusive >= maxInclusive) return minInclusive;
        var span = (ulong)((long)maxInclusive - minInclusive + 1L);
        return (int)(minInclusive + (long)(NextUInt64() % span));
    }

    internal long RangeLong(long minInclusive, long maxInclusive)
    {
        if (minInclusive >= maxInclusive) return minInclusive;
        var span = (ulong)(maxInclusive - minInclusive) + 1UL;
        return minInclusive + (long)(NextUInt64() % span);
    }

    internal double UnitDouble() => (NextUInt64() >> 11) * (1.0 / (1UL << 53));

    internal double RangeDouble(double lo, double hi) => lo + (hi - lo) * UnitDouble();

    internal float RangeFloat(float lo, float hi) => (float)RangeDouble(lo, hi);

    internal T Choose<T>(ReadOnlySpan<T> items) => items[NextInt(items.Length)];

    internal byte[] Bytes(int maxLen)
    {
        var len = NextInt(maxLen + 1);
        var buf = new byte[len];
        for (var i = 0; i < len; i++) buf[i] = NextByte();
        return buf;
    }

    internal string AsciiString(int maxLen)
    {
        var len = NextInt(maxLen + 1);
        var sb = new StringBuilder(len);
        for (var i = 0; i < len; i++) sb.Append((char)(0x20 + NextInt(95)));
        return sb.ToString();
    }

    internal string AdversarialString(int maxLen)
    {
        ReadOnlySpan<string> tokens =
        [
            "", " ", "\t", "\r\n", "\0", "..", "../", "..\\", "%2e%2e", "/", "\\", ":", "@", "?", "#",
            "'", "\"", "C:\\Windows\\System32", "CON", "NUL", "AUX", "COM1", "LPT9", "CON .txt", "NUL   .exe",
            "https://", "http://", "file://", "Bearer ", "eyJhbGciOiJIUzI1NiJ9.abcdef.ghijklmnopqrstuv",
            "user@example.com", "movie.mkv", "/home/person/x", "foo.dll:$DATA", "日本語",
        ];
        var parts = NextInt(Math.Min(maxLen, 10) + 1);
        var sb = new StringBuilder();
        for (var i = 0; i < parts; i++)
        {
            if (NextBool()) sb.Append(Choose(tokens));
            else sb.Append((char)(0x20 + NextInt(95)));
            if (sb.Length >= maxLen) break;
        }
        return sb.ToString();
    }

    internal string RandomCase(string text)
    {
        var chars = text.ToCharArray();
        for (var i = 0; i < chars.Length; i++)
        {
            chars[i] = NextBool() ? char.ToUpperInvariant(chars[i]) : char.ToLowerInvariant(chars[i]);
        }
        return new string(chars);
    }
}

internal static class PropShrink
{
    internal static IEnumerable<int> Int(int v)
    {
        if (v == 0) yield break;
        yield return 0;
        if (v < 0 && v != int.MinValue) yield return -v;
        var half = v / 2;
        if (half != v && half != 0) yield return half;
        if (v > 0 && v - 1 != 0) yield return v - 1;
        else if (v < 0 && v != int.MinValue && v + 1 != 0) yield return v + 1;
    }

    internal static IEnumerable<string> String(string s)
    {
        if (s.Length == 0) yield break;
        yield return "";
        if (s.Length > 1)
        {
            var mid = s.Length / 2;
            yield return s[..mid];
            yield return s[mid..];
            var step = Math.Max(1, s.Length / 16);
            for (var i = 0; i < s.Length; i += step)
            {
                yield return s.Remove(i, 1);
            }
        }
    }

    internal static IEnumerable<byte[]> Bytes(byte[] b)
    {
        if (b.Length == 0) yield break;
        yield return [];
        if (b.Length > 1)
        {
            var mid = b.Length / 2;
            yield return b[..mid];
            yield return b[mid..];
            var step = Math.Max(1, b.Length / 16);
            for (var i = 0; i < b.Length; i += step)
            {
                var dropped = new byte[b.Length - 1];
                Array.Copy(b, 0, dropped, 0, i);
                Array.Copy(b, i + 1, dropped, i, b.Length - i - 1);
                yield return dropped;
            }
        }
    }

    internal static IEnumerable<T[]> ArrayShrink<T>(T[] arr)
    {
        if (arr.Length == 0) yield break;
        yield return [];
        if (arr.Length > 1)
        {
            var mid = arr.Length / 2;
            yield return arr[..mid];
            yield return arr[mid..];
            var step = Math.Max(1, arr.Length / 16);
            for (var i = 0; i < arr.Length; i += step)
            {
                var dropped = new T[arr.Length - 1];
                Array.Copy(arr, 0, dropped, 0, i);
                Array.Copy(arr, i + 1, dropped, i, arr.Length - i - 1);
                yield return dropped;
            }
        }
    }

    internal static IEnumerable<T> None<T>(T _) => [];
}

internal static class PropTest
{
    internal static void ForAll<T>(
        PropertySpec spec,
        int trials,
        ulong seed,
        Func<PropRng, T> gen,
        Func<T, IEnumerable<T>> shrink,
        Func<T, string?> check,
        IEnumerable<T>? edgeCases = null,
        Func<T, string>? format = null)
    {
        var rng = new PropRng(seed);
        var fmt = format ?? (x => x?.ToString() ?? "<null>");

        string? Eval(T candidate)
        {
            try
            {
                return check(candidate);
            }
            catch (Exception ex)
            {
                return $"EXCEPTION {ex.GetType().Name}: {ex.Message}";
            }
        }

        string? failLabel = null;
        T orig = default!;
        string? origReason = null;

        if (edgeCases is not null)
        {
            var idx = 0;
            foreach (var item in edgeCases)
            {
                if (Eval(item) is { } err)
                {
                    failLabel = $"edge#{idx}";
                    orig = item;
                    origReason = err;
                    break;
                }
                idx++;
            }
        }

        if (failLabel is null)
        {
            for (var t = 0; t < trials; t++)
            {
                var item = gen(rng);
                if (Eval(item) is { } err)
                {
                    failLabel = $"trial#{t}";
                    orig = item;
                    origReason = err;
                    break;
                }
            }
        }

        if (failLabel is null) return;

        var best = orig;
        var bestReason = origReason!;
        var shrinkSteps = 0;
        for (var step = 0; step < 128; step++)
        {
            var improved = false;
            foreach (var cand in shrink(best))
            {
                if (Eval(cand) is { } err)
                {
                    best = cand;
                    bestReason = err;
                    shrinkSteps++;
                    improved = true;
                    break;
                }
            }
            if (!improved) break;
        }

        Assert.Fail(string.Create(
            CultureInfo.InvariantCulture,
            $"\nPROPERTY VIOLATION [commit {spec.CommitSha}] ({spec.Subsystem} / {spec.BugClass})\nInvariant: {spec.Invariant}\nSeed: {seed} | Case: {failLabel} | Shrink steps: {shrinkSteps}\nOriginal failing input: {fmt(orig)}\nMinimal counterexample: {fmt(best)}\nReason: {bestReason}\n"));
    }
}
