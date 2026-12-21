using System.Text.Json;
using System.Text.Json.Nodes;

namespace ExoCinema.Sync;

public static class SyncBatch
{
    public const int MaxType = 32, MaxId = 256, MaxData = 65_381;

    public sealed record Item(string Type, string Id, long Modified, string Device, JsonNode? Body);

    public static byte[] Write(string app, IEnumerable<Item> items)
    {
        var list = new JsonArray();
        foreach (var item in items) list.Add((JsonNode)Json(item));
        byte[] bytes;
        try { bytes = CanonicalJson.Serialize(new JsonObject { ["v"] = 1, ["app"] = app, ["items"] = list }); }
        catch (FormatException e) { throw new ArgumentException(e.Message, nameof(items), e); }
        return Read(bytes, app) is not null ? bytes : throw new ArgumentException("A batch is one app's items, each well-formed and named once.", nameof(items));
    }

    public static (IReadOnlyList<(byte[] Data, IReadOnlyList<Item> Items)> Batches, IReadOnlyList<Item> Skipped) Split(string app, IReadOnlyList<Item> items)
    {
        var frame = CanonicalJson.Serialize(new JsonObject { ["v"] = 1, ["app"] = app, ["items"] = new JsonArray() }).Length;
        var batches = new List<(byte[], IReadOnlyList<Item>)>();
        var skipped = new List<Item>();
        var current = new List<Item>();
        var size = frame;
        foreach (var item in items)
        {
            int length;
            try { length = Read(Write(app, [item]), app) is { Count: 1 } ? CanonicalJson.Serialize(Json(item)).Length : int.MaxValue; }
            catch (ArgumentException) { length = int.MaxValue; }
            if (length > MaxData - frame)
            {
                skipped.Add(item);
                continue;
            }
            var adds = length + (current.Count > 0 ? 1 : 0);
            if (size + adds > MaxData)
            {
                batches.Add((Write(app, current), current));
                (current, size, adds) = ([], frame, length);
            }
            current.Add(item);
            size += adds;
        }
        if (current.Count > 0) batches.Add((Write(app, current), current));
        return (batches, skipped);
    }

    public static IReadOnlyList<Item>? Read(ReadOnlySpan<byte> data, string app)
    {
        if (CanonicalJson.ParseObject(data) is not { Count: 3 } batch || Device.Int(batch, "v") != 1 || Device.Text(batch, "app") != app ||
            batch["items"] is not JsonArray { Count: > 0 } list)
            return null;
        try
        {
            if (!data.SequenceEqual(CanonicalJson.Serialize(batch))) return null;
        }
        catch (FormatException) { return null; }
        var items = new List<Item>(list.Count);
        var named = new HashSet<(string, string)>();
        foreach (var node in list)
        {
            if (node is not JsonObject { Count: 5 } item || Device.Text(item, "type") is not { Length: > 0 and <= MaxType } type ||
                !type.All(c => c is >= 'a' and <= 'z' or >= '0' and <= '9' or '-') ||
                Device.Text(item, "id") is not { Length: > 0 and <= MaxId } id || !id.All(c => c is >= '!' and <= '~') ||
                Device.Int(item, "modified") is not { } modified || modified < 0 ||
                Device.Text(item, "device") is not { Length: 32 } device || !device.All(char.IsAsciiHexDigitLower) ||
                !named.Add((type, id)))
                return null;
            JsonNode? body;
            if (item["body"] is { } value) body = value.DeepClone();
            else if (item["deleted"] is JsonValue flag && flag.GetValueKind() == JsonValueKind.True) body = null;
            else return null;
            items.Add(new(type, id, modified, device, body));
        }
        return items;
    }

    public static bool Wins(Item challenger, Item current)
    {
        if (challenger.Modified != current.Modified) return challenger.Modified > current.Modified;
        var device = string.CompareOrdinal(challenger.Device, current.Device);
        if (device != 0) return device > 0;
        return CompareBytes(CanonicalJson.Serialize(Json(challenger)), CanonicalJson.Serialize(Json(current))) > 0;
    }

    public static IReadOnlyList<Item> Merge(IEnumerable<Item> current, IEnumerable<Item> incoming)
    {
        var held = new Dictionary<(string, string), Item>();
        foreach (var item in current.Concat(incoming))
        {
            var key = (item.Type, item.Id);
            if (!held.TryGetValue(key, out var was) || Wins(item, was)) held[key] = item;
        }
        return [.. held.Values.OrderBy(item => item.Type, StringComparer.Ordinal).ThenBy(item => item.Id, StringComparer.Ordinal)];
    }

    public static JsonObject Json(Item item)
    {
        var json = new JsonObject { ["type"] = item.Type, ["id"] = item.Id, ["modified"] = item.Modified, ["device"] = item.Device };
        if (item.Body is null) json["deleted"] = true;
        else json["body"] = item.Body.DeepClone();
        return json;
    }

    private static int CompareBytes(ReadOnlySpan<byte> a, ReadOnlySpan<byte> b) => a.SequenceCompareTo(b);
}
