using System.Collections.Concurrent;
using System.Net;
using System.Security.Cryptography;
using System.Text;

namespace ExoCinema.Library;

internal sealed class ArtCache
{
    internal static readonly string Dir = Path.Combine(AppInfo.Data, "cache", "art");
    private static readonly ArtStore Store = new(Dir);

    private static readonly HttpClient ServerHttp = CreateServerHttp();

    private static HttpClient CreateServerHttp()
    {
        var http = Net.ExoHttp.Create(Net.Egress.Purpose.Server, TimeSpan.FromSeconds(45), new SocketsHttpHandler
        {
            PooledConnectionLifetime = TimeSpan.FromMinutes(10),
            MaxConnectionsPerServer = 32,
            EnableMultipleHttp2Connections = true,
            AutomaticDecompression = DecompressionMethods.All,
            AllowAutoRedirect = false,
        });
        http.DefaultRequestVersion = HttpVersion.Version20;
        http.DefaultVersionPolicy = HttpVersionPolicy.RequestVersionOrLower;
        return http;
    }

    private readonly ConcurrentDictionary<string, Lazy<Task<byte[]?>>> _inFlight = new();

    internal static readonly int[] Steps = [96, 160, 200, 240, 320, 480, 640, 960, 1280, 1920];

    internal async Task<string?> GetPathAsync(string url, int? width = null, int bucket = 0)
    {
        if (!Uri.TryCreate(url, UriKind.Absolute, out var u) || u.Scheme is not ("http" or "https")) return null;
        var normalized = u.AbsoluteUri;
        if (width is { } w && Steps.Contains(w))
        {
            var fittedPath = Path.Combine(Dir, $"{Key(normalized)}-w{w}");
            if (ArtStore.TryTouchExisting(fittedPath)) return fittedPath;
            var fittedBytes = await GetFittedAsync(normalized, w).ConfigureAwait(false);
            if (fittedBytes is null) return null;
            if (File.Exists(fittedPath)) return fittedPath;
            var originalFallback = Path.Combine(Dir, Key(normalized));
            return File.Exists(originalFallback) ? originalFallback : null;
        }
        var originalPath = Path.Combine(Dir, Key(normalized, bucket));
        if (ArtStore.TryTouchExisting(originalPath)) return originalPath;
        var bytes = await GetAsync(normalized, bucket).ConfigureAwait(false);
        return bytes is not null && File.Exists(originalPath) ? originalPath : null;
    }

    internal async Task<byte[]?> GetFittedAsync(string url, int width)
    {
        var generation = Store.Generation;
        var path = Path.Combine(Dir, $"{Key(url)}-w{width}");
        if (await ArtStore.ReadAsync(path).ConfigureAwait(false) is { } cached) return cached;
        if (await GetAsync(url).ConfigureAwait(false) is not { } original) return null;
        try
        {
            using var input = new MemoryStream(original, writable: false);
            var decoder = await Windows.Graphics.Imaging.BitmapDecoder.CreateAsync(input.AsRandomAccessStream());
            if (decoder.PixelWidth <= width * 1.15 || decoder.PixelWidth == 0) return original;
            var height = (uint)Math.Max(1, Math.Round(decoder.PixelHeight * (double)width / decoder.PixelWidth));
            var png = Sniff(original) is "image/png" or "image/svg+xml";
            using var output = new Windows.Storage.Streams.InMemoryRandomAccessStream();
            var encoder = await Windows.Graphics.Imaging.BitmapEncoder.CreateAsync(
                png ? Windows.Graphics.Imaging.BitmapEncoder.PngEncoderId : Windows.Graphics.Imaging.BitmapEncoder.JpegEncoderId, output,
                png ? [] : new Dictionary<string, Windows.Graphics.Imaging.BitmapTypedValue>
                    { ["ImageQuality"] = new(0.9f, Windows.Foundation.PropertyType.Single) });
            using var bitmap = await decoder.GetSoftwareBitmapAsync(Windows.Graphics.Imaging.BitmapPixelFormat.Bgra8,
                png ? Windows.Graphics.Imaging.BitmapAlphaMode.Premultiplied : Windows.Graphics.Imaging.BitmapAlphaMode.Ignore,
                new Windows.Graphics.Imaging.BitmapTransform { ScaledWidth = (uint)width, ScaledHeight = height, InterpolationMode = Windows.Graphics.Imaging.BitmapInterpolationMode.Fant },
                Windows.Graphics.Imaging.ExifOrientationMode.RespectExifOrientation, Windows.Graphics.Imaging.ColorManagementMode.DoNotColorManage);
            encoder.SetSoftwareBitmap(bitmap);
            await encoder.FlushAsync();
            var bytes = new byte[output.Size];
            using (var read = output.GetInputStreamAt(0).AsStreamForRead()) await read.ReadExactlyAsync(bytes).ConfigureAwait(false);
            await Store.WriteCacheFileAsync(path, bytes, generation).ConfigureAwait(false);
            return bytes;
        }
        catch (Exception e) when (e is not OutOfMemoryException) { return original; }
    }

    internal async Task<byte[]?> GetAsync(string url, int bucket = 0)
    {
        var generation = Store.Generation;
        var path = Path.Combine(Dir, Key(url, bucket));
        if (await ArtStore.ReadAsync(path).ConfigureAwait(false) is { } cached) return cached;
        var flightKey = $"{url}#{bucket}#{generation}";
        var fetchUrl = BucketedUrl(url, bucket);
        var entry = _inFlight.GetOrAdd(flightKey, key =>
        {
            Lazy<Task<byte[]?>>? box = null;
            box = new Lazy<Task<byte[]?>>(() => DownloadAsync(fetchUrl, path, flightKey, box!, generation), LazyThreadSafetyMode.ExecutionAndPublication);
            return box;
        });
        return await entry.Value.ConfigureAwait(false);
    }

    internal static string BucketedUrl(string url, int bucket)
    {
        if (bucket <= 0 || !Uri.TryCreate(url, UriKind.Absolute, out var uri)) return url;
        if (!uri.AbsolutePath.Contains("/Items/", StringComparison.Ordinal) || !uri.AbsolutePath.Contains("/Images/", StringComparison.Ordinal)) return url;
        var targetWidth = Math.Clamp(bucket * 64, 128, 1920);
        var parts = uri.Query.TrimStart('?').Split('&', StringSplitOptions.RemoveEmptyEntries);
        var updated = new List<string>(parts.Length + 2);
        var hasWidth = false;
        var hasQuality = false;
        foreach (var part in parts)
        {
            if (part.StartsWith("maxWidth=", StringComparison.OrdinalIgnoreCase))
            {
                updated.Add($"maxWidth={targetWidth}");
                hasWidth = true;
            }
            else if (part.StartsWith("quality=", StringComparison.OrdinalIgnoreCase))
            {
                updated.Add(part);
                hasQuality = true;
            }
            else
            {
                updated.Add(part);
            }
        }
        if (!hasWidth) updated.Add($"maxWidth={targetWidth}");
        if (!hasQuality) updated.Add("quality=88");
        var builder = new UriBuilder(uri) { Query = string.Join('&', updated) };
        return builder.Uri.AbsoluteUri;
    }

    private async Task<byte[]?> DownloadAsync(string url, string path, string flightKey, Lazy<Task<byte[]?>> entry, int generation)
    {
        try
        {
            var at = new Uri(url);
            HttpResponseMessage res;
            for (var hop = 0; ; hop++)
            {
                res = await ServerHttp.GetAsync(at).ConfigureAwait(false);
                if ((int)res.StatusCode is not (>= 300 and < 400) || res.Headers.Location is not { } next || hop == 3) break;
                res.Dispose();
                at = next.IsAbsoluteUri ? next : new Uri(at, next);
            }
            using var _ = res;
            if (!res.IsSuccessStatusCode || res.Content.Headers.ContentType?.MediaType?.StartsWith("image/") == false) return null;
            var bytes = await res.Content.ReadAsByteArrayAsync().ConfigureAwait(false);
            await Store.WriteCacheFileAsync(path, bytes, generation).ConfigureAwait(false);
            return bytes;
        }
        catch
        {
            return null;
        }
        finally
        {
            _inFlight.TryRemove(new KeyValuePair<string, Lazy<Task<byte[]?>>>(flightKey, entry));
        }
    }

    public static long SizeOnDisk() => Store.Size();
    public static long Clear() => Store.Clear();

    internal static string Key(string url, int bucket = 0)
    {
        var uri = new Uri(url);
        var path = uri.AbsolutePath;
        var start = path.LastIndexOf("/Items/", StringComparison.Ordinal);
        if (start >= 0) path = path[start..];
        var tag = uri.Query.TrimStart('?').Split('&').FirstOrDefault(p => p.StartsWith("tag=", StringComparison.Ordinal));
        return Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes($"{path}?{tag}#{bucket}")));
    }

    private static string Sniff(byte[] b) =>
        b.Length > 12 && b[0] == 0x89 && b[1] == 0x50 ? "image/png"
        : b.Length > 12 && b[0] == 'R' && b[1] == 'I' && b[8] == 'W' && b[9] == 'E' ? "image/webp"
        : b.Length > 12 && b[4] == 'f' && b[5] == 't' && b[6] == 'y' && b[7] == 'p' ? "image/avif"
        : b.Length > 4 && b[0] == '<' ? "image/svg+xml"
        : "image/jpeg";
}

internal sealed class ArtStore(string directory, long capacity = 256L << 20)
{
    private sealed class DirLedger
    {
        public bool Synced;
        public long TotalBytes;
        public readonly Dictionary<string, (long Length, DateTime LastWriteUtc)> Files = new(StringComparer.OrdinalIgnoreCase);
    }

    private static readonly ConcurrentDictionary<string, DirLedger> Ledgers = new(StringComparer.OrdinalIgnoreCase);
    private readonly string _canonicalDir = Path.GetFullPath(directory);
    private readonly string _gate = "ExoCinema.Art." + Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(Path.GetFullPath(directory).ToUpperInvariant())));
    private int _generation;

    internal int Generation => Volatile.Read(ref _generation);

    private DirLedger Ledger => Ledgers.GetOrAdd(_canonicalDir, static _ => new DirLedger());

    private void SyncLedger(DirLedger ledger)
    {
        ledger.Files.Clear();
        ledger.TotalBytes = 0;
        if (Directory.Exists(directory))
        {
            foreach (var entry in new System.IO.Enumeration.FileSystemEnumerable<(string FullName, long Length, DateTime LastWriteUtc)>(
                directory,
                static (ref System.IO.Enumeration.FileSystemEntry e) => (e.ToFullPath(), e.Length, e.LastWriteTimeUtc.UtcDateTime))
            {
                ShouldIncludePredicate = static (ref System.IO.Enumeration.FileSystemEntry e) => !e.IsDirectory
            })
            {
                ledger.Files[entry.FullName] = (entry.Length, entry.LastWriteUtc);
                ledger.TotalBytes += entry.Length;
            }
        }
        ledger.Synced = true;
    }

    private T Locked<T>(Func<T> action, T fallback)
    {
        try
        {
            using var mutex = new Mutex(false, _gate);
            try { mutex.WaitOne(); }
            catch (AbandonedMutexException) { }
            try { return action(); }
            finally { mutex.ReleaseMutex(); }
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return fallback; }
    }

    private static readonly TimeSpan TouchInterval = TimeSpan.FromSeconds(30);

    internal static bool TryTouchExisting(string path)
    {
        try
        {
            var info = new FileInfo(path);
            if (!info.Exists || info.Length == 0) return false;
            var now = DateTime.UtcNow;
            if (now - info.LastWriteTimeUtc >= TouchInterval)
                File.SetLastWriteTimeUtc(path, now);
            return true;
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return false; }
    }

    internal static async Task<byte[]?> ReadAsync(string path)
    {
        try
        {
            var bytes = await File.ReadAllBytesAsync(path).ConfigureAwait(false);
            if (bytes.Length == 0) return null;
            var now = DateTime.UtcNow;
            if (now - File.GetLastWriteTimeUtc(path) >= TouchInterval)
                File.SetLastWriteTimeUtc(path, now);
            return bytes;
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return null; }
    }

    internal Task WriteCacheFileAsync(string path, byte[] bytes, int generation) => Task.Run(() => Locked(() =>
    {
        if (generation != Generation || bytes.Length == 0 || bytes.LongLength > capacity) return false;
        Directory.CreateDirectory(directory);
        var fullPath = Path.GetFullPath(path);
        var ledger = Ledger;
        if (!ledger.Synced) SyncLedger(ledger);
        var existingLen = ledger.Files.TryGetValue(fullPath, out var existing) ? existing.Length : 0L;
        var projected = ledger.TotalBytes - existingLen + bytes.LongLength;
        if (projected > capacity)
        {
            SyncLedger(ledger);
            existingLen = ledger.Files.TryGetValue(fullPath, out existing) ? existing.Length : 0L;
            var total = ledger.TotalBytes - existingLen + bytes.LongLength;
            if (total > capacity)
            {
                var victims = new List<(string FullName, long Length, DateTime LastWriteUtc)>(ledger.Files.Count);
                foreach (var kv in ledger.Files)
                {
                    if (string.Equals(kv.Key, fullPath, StringComparison.OrdinalIgnoreCase)) continue;
                    victims.Add((kv.Key, kv.Value.Length, kv.Value.LastWriteUtc));
                }
                victims.Sort(static (a, b) => a.LastWriteUtc.CompareTo(b.LastWriteUtc));
                foreach (var oldest in victims)
                {
                    try { File.Delete(oldest.FullName); }
                    catch (Exception e) when (e is IOException or UnauthorizedAccessException) { continue; }
                    ledger.Files.Remove(oldest.FullName);
                    ledger.TotalBytes -= oldest.Length;
                    total -= oldest.Length;
                    if (total <= capacity) break;
                }
            }
        }
        AtomicFile.WriteAllBytes(fullPath, bytes);
        var writtenUtc = File.GetLastWriteTimeUtc(fullPath);
        ledger.TotalBytes = ledger.TotalBytes - existingLen + bytes.LongLength;
        ledger.Files[fullPath] = (bytes.LongLength, writtenUtc);
        return true;
    }, false));

    internal long Size() => Locked(() =>
    {
        if (!Directory.Exists(directory)) return 0L;
        var ledger = Ledger;
        SyncLedger(ledger);
        return ledger.TotalBytes;
    }, 0L);

    internal long Clear() => Locked(() =>
    {
        Interlocked.Increment(ref _generation);
        var ledger = Ledger;
        ledger.Files.Clear();
        ledger.TotalBytes = 0;
        ledger.Synced = true;
        if (!Directory.Exists(directory)) return 0L;
        foreach (var file in new DirectoryInfo(directory).EnumerateFiles())
            try { file.Delete(); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        SyncLedger(ledger);
        return ledger.TotalBytes;
    }, 0L);
}