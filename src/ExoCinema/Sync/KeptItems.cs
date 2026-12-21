using System.Security.Cryptography;
using System.Text;
using System.Text.Json.Nodes;

namespace ExoCinema.Sync;

/// <summary>
/// A sync sub-key's items kept on this PC (SyncedItems): one file in Exo Cinema's data, sealed with Windows' data
/// protection for this Windows user, as the sign-ins are. Read the first time they're wanted, written a moment after
/// each change, off the UI thread, and kept whole: a new file replaces the old only once it is written.
/// </summary>
internal sealed class KeptItems(string app, string file, string purpose)
{
    private readonly byte[] _purpose = Encoding.UTF8.GetBytes(purpose);
    private readonly string _path = Path.Combine(AppInfo.Data, file);
    private readonly Lock _gate = new();
    private Lazy<SyncedItems>? _items;
    private Timer? _save;

    public SyncedItems Items => LazyInitializer.EnsureInitialized(ref _items, () => new Lazy<SyncedItems>(Load)).Value;

    /// <summary>Starts over with none (this PC left its profile, or starts or joins one), kept at once.</summary>
    public void Reset()
    {
        Volatile.Write(ref _items, new Lazy<SyncedItems>(Watched(new SyncedItems(app))));
        _ = Items;
        Save();
    }

    private SyncedItems Load()
    {
        SyncedItems items;
        try
        {
            var json = Encoding.UTF8.GetString(ProtectedData.Unprotect(File.ReadAllBytes(_path), _purpose, DataProtectionScope.CurrentUser));
            items = SyncedItems.FromJson(app, JsonNode.Parse(json) as JsonArray);
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or CryptographicException or System.Text.Json.JsonException) { items = new SyncedItems(app); }
        return Watched(items);
    }

    private SyncedItems Watched(SyncedItems items)
    {
        items.Changed += () =>
        {
            lock (_gate)
                (_save ??= new Timer(_ => Save())).Change(1500, Timeout.Infinite);
        };
        return items;
    }

    public void Save()
    {
        if (Volatile.Read(ref _items) is not { IsValueCreated: true } loaded) return;
        try
        {
            byte[] sealedBytes;
            lock (loaded.Value) sealedBytes = ProtectedData.Protect(Encoding.UTF8.GetBytes(loaded.Value.ToJson().ToJsonString()), _purpose, DataProtectionScope.CurrentUser);
            AtomicFile.WriteAllBytes(_path, sealedBytes);
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or CryptographicException) { }
    }
}
