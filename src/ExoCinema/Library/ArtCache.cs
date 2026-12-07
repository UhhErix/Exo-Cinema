using System.Collections.Concurrent;
using System.Net;
using System.Security.Cryptography;
using System.Text;

namespace ExoCinema.Library;

internal sealed class ArtCache
{
    internal static readonly string Dir = AppInfo.OwnData ? Path.Combine(AppInfo.Data, "cache", "images")
        : Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Exo", "art");

    private static void MoveOldCache()
    {
        if (AppInfo.OwnData) return;
        var old = Path.Combine(AppInfo.Data, "cache", "images");
        if (!Directory.Exists(old)) return;
        try
        {
            foreach (var f in Directory.EnumerateFiles(old))
            {
                var to = Path.Combine(Dir, Path.GetFileName(f));
                try { if (!File.Exists(to)) File.Move(f, to); else File.Delete(f); } catch (IOException) { }
            }
            Directory.Delete(old, recursive: false);
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }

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
    private readonly Task _prepareDir;

    public ArtCache()
    {
        _prepareDir = Task.Run(() =>
        {
            try
            {
                Directory.CreateDirectory(Dir);
                MoveOldCache();
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        });
    }

    internal static readonly int[] Steps = [96, 160, 200, 240, 320, 480, 640, 960, 1280, 1920];

    internal async Task<string?> GetPathAsync(string url, int? width = null)
    {
        if (!Uri.TryCreate(url, UriKind.Absolute, out var u) || u.Scheme is not ("http" or "https")) return null;
        var normalized = u.AbsoluteUri;
        await _prepareDir.ConfigureAwait(false);
        if (width is { } w && Steps.Contains(w))
        {
            var fittedPath = Path.Combine(Dir, $"{Key(normalized)}-w{w}");
            if (File.Exists(fittedPath)) return fittedPath;
            var fittedBytes = await GetFittedAsync(normalized, w).ConfigureAwait(false);
            if (fittedBytes is null) return null;
            if (File.Exists(fittedPath)) return fittedPath;
            var originalFallback = Path.Combine(Dir, Key(normalized));
            return File.Exists(originalFallback) ? originalFallback : null;
        }
        var originalPath = Path.Combine(Dir, Key(normalized));
        if (File.Exists(originalPath)) return originalPath;
        var bytes = await GetAsync(normalized).ConfigureAwait(false);
        return bytes is not null && File.Exists(originalPath) ? originalPath : null;
    }

    internal async Task<byte[]?> GetFittedAsync(string url, int width)
    {
        await _prepareDir.ConfigureAwait(false);
        var path = Path.Combine(Dir, $"{Key(url)}-w{width}");
        if (await TryReadFileAsync(path).ConfigureAwait(false) is { } cached) return cached;
        if (await GetAsync(url, width).ConfigureAwait(false) is not { } original) return null;
        try
        {
            using var input = new MemoryStream(original, writable: false);
            var decoder = await Windows.Graphics.Imaging.BitmapDecoder.CreateAsync(input.AsRandomAccessStream());
            if (decoder.PixelWidth <= width * 1.15 || decoder.PixelWidth == 0) return original;
            var height = (uint)Math.Max(1, Math.Round(decoder.PixelHeight * (double)width / decoder.PixelWidth));
            var png = Sniff(original) is "image/png" or "image/webp" or "image/svg+xml";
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
            await WriteCacheFileAsync(path, bytes).ConfigureAwait(false);
            return bytes;
        }
        catch (Exception e) when (e is not OutOfMemoryException) { return original; }
    }

    internal async Task<byte[]?> GetAsync(string url, int width = 0)
    {
        await _prepareDir.ConfigureAwait(false);
        var path = Path.Combine(Dir, Key(url));
        if (await TryReadFileAsync(path).ConfigureAwait(false) is { } cached) return cached;
        var flightKey = $"{url}#{width}";
        var entry = _inFlight.GetOrAdd(flightKey, key =>
        {
            Lazy<Task<byte[]?>>? box = null;
            box = new Lazy<Task<byte[]?>>(() => DownloadAsync(url, path, flightKey, box!), LazyThreadSafetyMode.ExecutionAndPublication);
            return box;
        });
        return await entry.Value.ConfigureAwait(false);
    }

    private static Task<byte[]?> TryReadFileAsync(string path) => Task.Run(async () =>
    {
        if (!File.Exists(path)) return null;
        try { return await File.ReadAllBytesAsync(path).ConfigureAwait(false); }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { return null; }
    });

    private static async Task WriteCacheFileAsync(string path, byte[] bytes)
    {
        long before = 0;
        try { if (File.Exists(path)) before = new FileInfo(path).Length; }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        try
        {
            await AtomicFile.WriteAllBytesAsync(path, bytes).ConfigureAwait(false);
            lock (SizeGate) if (_bytesOnDisk >= 0) _bytesOnDisk += bytes.Length - before;
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException)
        {
        }
    }

    private async Task<byte[]?> DownloadAsync(string url, string path, string flightKey, Lazy<Task<byte[]?>> entry)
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
            await WriteCacheFileAsync(path, bytes).ConfigureAwait(false);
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

    private static readonly Lock SizeGate = new();
    private static long _bytesOnDisk = -1;

    public static long SizeOnDisk()
    {
        lock (SizeGate)
        {
            if (_bytesOnDisk >= 0) return _bytesOnDisk;
            _bytesOnDisk = 0;
            _ = Task.Run(ScanSize);
            return 0;
        }
    }

    private static void ScanSize()
    {
        try
        {
            var total = new DirectoryInfo(Dir).EnumerateFiles().Sum(f => f.Length);
            lock (SizeGate) _bytesOnDisk = total;
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }

    public static long Clear()
    {
        try { foreach (var f in new DirectoryInfo(Dir).EnumerateFiles()) try { f.Delete(); } catch (Exception e) when (e is IOException or UnauthorizedAccessException) { } }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
        lock (SizeGate) _bytesOnDisk = 0;
        return 0;
    }

    internal static string Key(string url) => Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(url)))[..32];

    private static string Sniff(byte[] b) =>
        b.Length > 12 && b[0] == 0x89 && b[1] == 0x50 ? "image/png"
        : b.Length > 12 && b[0] == 'R' && b[1] == 'I' && b[8] == 'W' && b[9] == 'E' ? "image/webp"
        : b.Length > 12 && b[4] == 'f' && b[5] == 't' && b[6] == 'y' && b[7] == 'p' ? "image/avif"
        : b.Length > 4 && b[0] == '<' ? "image/svg+xml"
        : "image/jpeg";
}
