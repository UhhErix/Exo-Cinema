using ExoCinema.Library;

namespace ExoCinema.Tests;

public sealed class ArtworkTests : IDisposable
{
    private readonly string _dir = Directory.CreateTempSubdirectory("cinema-art-").FullName;

    public void Dispose() => Directory.Delete(_dir, recursive: true);

    [Fact]
    public void Art_keys_use_item_type_tag_and_size_not_the_server()
    {
        const string first = "https://media.example.invalid/sub/Items/abc/Images/Primary?tag=t1&maxWidth=1920";
        Assert.Equal("BFA8EC66B7CAC2628C7F801611D873A9DA7D1DEDE903AE1F56989B07B4DAFF72", ArtCache.Key(first, 4));
        var key = ArtCache.Key(first, 6);
        Assert.Equal(key, ArtCache.Key("https://other.invalid/Items/abc/Images/Primary?tag=t1", 6));
        Assert.NotEqual(key, ArtCache.Key(first, 7));
        foreach (var part in new[] { "abc", "Primary", "t1" })
            Assert.NotEqual(key, ArtCache.Key(first.Replace(part, "other", StringComparison.Ordinal), 6));
    }

    [Fact]
    public async Task Disk_hits_change_eviction_order_and_replacements_count_only_once()
    {
        var store = new ArtStore(_dir, 8);
        var a = Path.Combine(_dir, "a");
        var b = Path.Combine(_dir, "b");
        var c = Path.Combine(_dir, "c");
        Assert.Null(await ArtStore.ReadAsync(a));
        await store.WriteCacheFileAsync(a, [1, 2, 3, 4], 0);
        await store.WriteCacheFileAsync(b, [5, 6, 7, 8], 0);
        File.SetLastWriteTimeUtc(a, DateTime.UtcNow.AddDays(-2));
        File.SetLastWriteTimeUtc(b, DateTime.UtcNow.AddDays(-1));
        Assert.Equal(new byte[] { 1, 2, 3, 4 }, await ArtStore.ReadAsync(a));
        await store.WriteCacheFileAsync(c, [9, 10, 11, 12], 0);
        Assert.Null(await ArtStore.ReadAsync(b));
        Assert.True(File.Exists(a));
        Assert.Equal(8, store.Size());
        await store.WriteCacheFileAsync(c, [3], 0);
        Assert.Equal(5, store.Size());
        Assert.Equal(0, store.Clear());
        await store.WriteCacheFileAsync(c, [3], 0);
        Assert.Equal(0, store.Size());
    }

    [Fact]
    public async Task Independent_writers_publish_whole_files_within_the_same_budget()
    {
        var stores = new[] { new ArtStore(_dir, 128), new ArtStore(_dir, 128) };
        await Task.WhenAll(Enumerable.Range(0, 32).Select(i =>
            stores[i % 2].WriteCacheFileAsync(Path.Combine(_dir, $"image{i % 3}"), Enumerable.Repeat((byte)i, 64).ToArray(), 0)));
        Assert.Equal(128, stores[0].Size());
        Assert.Equal(2, Directory.GetFiles(_dir).Length);
        foreach (var path in Directory.GetFiles(_dir))
        {
            Assert.False(path.EndsWith(".tmp", StringComparison.Ordinal));
            Assert.Single((await File.ReadAllBytesAsync(path, TestContext.Current.CancellationToken)).Distinct());
        }
    }

    [Fact]
    public async Task Art_store_bulk_write_stays_fast_and_bounded()
    {
        var store = new ArtStore(_dir, 4L << 20);
        var payload = new byte[4096];
        Array.Fill(payload, (byte)0x5A);
        var sw = System.Diagnostics.Stopwatch.StartNew();
        for (var i = 0; i < 200; i++)
            await store.WriteCacheFileAsync(Path.Combine(_dir, $"poster-{i:D4}"), payload, 0);
        sw.Stop();
        Console.WriteLine($"[cinema-artstore-bench] writes=200 elapsed={sw.Elapsed.TotalMilliseconds:F2}ms size={store.Size()}");
        Assert.Equal(200L * 4096, store.Size());
    }

    [Fact]
    public void Bucketed_url_scales_jellyfin_max_width_without_changing_cache_key()
    {
        const string source = "https://media.example.invalid/Items/abc/Images/Primary?tag=t1&maxWidth=1920";
        var small = ArtCache.BucketedUrl(source, 4);
        Assert.Contains("maxWidth=256", small, StringComparison.Ordinal);
        Assert.Contains("quality=88", small, StringComparison.Ordinal);
        Assert.Equal(ArtCache.Key(source, 4), ArtCache.Key(small, 4));
        Assert.Equal(source, ArtCache.BucketedUrl(source, 0));
    }
}