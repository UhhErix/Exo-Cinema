using System.Text.Json.Nodes;

namespace ExoCinema.Sync;

public sealed class SyncedItems(string app)
{
    public static readonly long TombstoneMs = (long)TimeSpan.FromDays(90).TotalMilliseconds;

    private readonly object _gate = new();
    private readonly Dictionary<(string Type, string Id), SyncBatch.Item> _items = [];
    private readonly HashSet<(string Type, string Id)> _out = [];
    private long _last;

    public string App { get; } = app;

    public event Action? Changed;

    public IReadOnlyList<SyncBatch.Item> Items
    {
        get { lock (_gate) return [.. _items.Values]; }
    }

    public IReadOnlyList<SyncBatch.Item> Live(string type)
    {
        lock (_gate) return [.. _items.Values.Where(i => i.Type == type && i.Body is not null)];
    }

    public SyncBatch.Item? Get(string type, string id)
    {
        lock (_gate) return _items.GetValueOrDefault((type, id));
    }

    public bool Pending
    {
        get { lock (_gate) return _out.Count > 0; }
    }

    public IReadOnlyList<SyncBatch.Item> Unsent
    {
        get { lock (_gate) return [.. _out.Select(key => _items[key])]; }
    }

    public bool Merge(SyncBatch.Item item)
    {
        lock (_gate)
        {
            var key = (item.Type, item.Id);
            if (_items.TryGetValue(key, out var held) && !SyncBatch.Wins(item, held)) return false;
            _items[key] = item with { Body = item.Body?.DeepClone() };
            _out.Add(key);
            _last = Math.Max(_last, item.Modified);
        }
        Changed?.Invoke();
        return true;
    }

    public SyncBatch.Item Put(string type, string id, JsonNode? body, string device = "", bool again = false)
    {
        SyncBatch.Item item;
        lock (_gate)
        {
            if (!again && _items.TryGetValue((type, id), out var held) && JsonNode.DeepEquals(held.Body, body)) return held;
            item = new SyncBatch.Item(type, id, Next(), device, body?.DeepClone());
            _items[(type, id)] = item;
            _out.Add((type, id));
        }
        Changed?.Invoke();
        return item;
    }

    public bool Seed(string type, string id, JsonNode body)
    {
        lock (_gate)
        {
            if (_items.ContainsKey((type, id))) return false;
            _items[(type, id)] = new SyncBatch.Item(type, id, 0, "", body.DeepClone());
            _out.Add((type, id));
        }
        Changed?.Invoke();
        return true;
    }

    public IReadOnlyList<SyncBatch.Item> Take(IEnumerable<SyncBatch.Item> incoming)
    {
        var taken = new List<SyncBatch.Item>();
        lock (_gate)
        {
            foreach (var item in incoming)
            {
                var key = (item.Type, item.Id);
                if (_items.TryGetValue(key, out var held) && !SyncBatch.Wins(item, held)) continue;
                _items[key] = item with { Body = item.Body?.DeepClone() };
                _out.Remove(key);
                _last = Math.Max(_last, item.Modified);
                taken.Add(item);
            }
        }
        if (taken.Count > 0) Changed?.Invoke();
        return taken;
    }

    public IReadOnlyList<SyncBatch.Item> Outgoing(string device)
    {
        lock (_gate)
        {
            Stamp(device);
            return [.. _out.Select(key => _items[key]).OrderBy(i => i.Type, StringComparer.Ordinal).ThenBy(i => i.Id, StringComparer.Ordinal)];
        }
    }

    public void Sent(IEnumerable<SyncBatch.Item> sent)
    {
        lock (_gate)
        {
            foreach (var item in sent)
                if (_items.TryGetValue((item.Type, item.Id), out var held) && held.Modified == item.Modified && held.Device == item.Device)
                    _out.Remove((item.Type, item.Id));
        }
    }

    public IReadOnlyList<SyncBatch.Item> Snapshot(string device, long nowMs)
    {
        lock (_gate)
        {
            Stamp(device);
            foreach (var key in _items.Where(kv => kv.Value.Body is null && nowMs - kv.Value.Modified >= TombstoneMs).Select(kv => kv.Key).ToList())
            {
                _items.Remove(key);
                _out.Remove(key);
            }
            return [.. _items.Values.OrderBy(i => i.Type, StringComparer.Ordinal).ThenBy(i => i.Id, StringComparer.Ordinal)];
        }
    }

    private void Stamp(string device)
    {
        foreach (var key in _items.Where(kv => kv.Value.Device.Length == 0).Select(kv => kv.Key).ToList())
            _items[key] = _items[key] with { Device = device };
    }

    public JsonArray ToJson()
    {
        lock (_gate)
        {
            return new([.. _items.Values.OrderBy(i => i.Modified).Select(i =>
            {
                var json = new JsonObject { ["type"] = i.Type, ["id"] = i.Id, ["modified"] = i.Modified };
                if (i.Device.Length > 0) json["device"] = i.Device;
                if (i.Body is null) json["deleted"] = true;
                else json["body"] = i.Body.DeepClone();
                if (_out.Contains((i.Type, i.Id))) json["out"] = true;
                return (JsonNode)json;
            })]);
        }
    }

    public static SyncedItems FromJson(string app, JsonArray? items)
    {
        var held = new SyncedItems(app);
        foreach (var n in (items ?? []).OfType<JsonObject>())
        {
            if (Device.Text(n, "type") is not { Length: > 0 } type || Device.Text(n, "id") is not { Length: > 0 } id || Device.Int(n, "modified") is not { } modified) continue;
            var deleted = n["deleted"] is JsonValue flag && flag.GetValueKind() == System.Text.Json.JsonValueKind.True;
            var body = deleted ? null : n["body"]?.DeepClone();
            if (body is null && !deleted) continue;
            held._items[(type, id)] = new SyncBatch.Item(type, id, modified, Device.Text(n, "device") ?? "", body);
            var outFlag = n["out"] is JsonValue o && o.GetValueKind() == System.Text.Json.JsonValueKind.True;
            if (outFlag || n["out"] is null && n["device"] is null) held._out.Add((type, id));
            held._last = Math.Max(held._last, modified);
        }
        return held;
    }

    private long Next() => _last = Math.Max(DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(), _last + 1);
}
