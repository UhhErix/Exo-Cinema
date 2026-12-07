using System.Text.Json.Nodes;

namespace ExoCinema.Sync;

public static class Device
{
    public static string? Text(JsonObject obj, string key) => obj[key] is JsonValue v && v.TryGetValue<string>(out var s) ? s : null;

    public static long? Int(JsonObject obj, string key) => obj[key] is JsonValue v ? CanonicalJson.Integer(v) : null;
}
