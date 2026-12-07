using System.Globalization;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Exo.Identity;

/// <summary>
/// RFC 8785 canonical JSON restricted to ASCII keys, strings (any text), booleans, arrays, objects and integers below
/// 2^53: the form this PC keeps its items in. Anything else (a float, null, -0, a repeated key, a lone surrogate, a
/// non-ASCII key) is refused rather than written two ways; an absent value is a left-out key.
/// </summary>
public static class CanonicalJson
{
    public const long MaxInteger = (1L << 53) - 1;
    private static readonly JsonDocumentOptions Strict = new() { AllowDuplicateProperties = false, MaxDepth = 16 };

    public static byte[] Serialize(JsonNode node)
    {
        var text = new StringBuilder();
        Write(node, text);
        return Encoding.UTF8.GetBytes(text.ToString());
    }

    public static JsonObject? ParseObject(ReadOnlySpan<byte> utf8)
    {
        try { return JsonNode.Parse(utf8, documentOptions: Strict) as JsonObject; }
        catch (JsonException) { return null; }
    }

    public static long? Integer(JsonValue value)
    {
        long n;
        if (value.TryGetValue<JsonElement>(out var element))
        {
            if (element.ValueKind != JsonValueKind.Number || !element.TryGetInt64(out n) || element.GetRawText() == "-0") return null;
        }
        else if (value.TryGetValue<long>(out var big)) n = big;
        else if (value.TryGetValue<int>(out var small)) n = small;
        else return null;
        return Math.Abs(n) <= MaxInteger ? n : null;
    }

    private static void Write(JsonNode? node, StringBuilder text)
    {
        switch (node)
        {
            case JsonObject obj:
                text.Append('{');
                var first = true;
                // Keys are ASCII, so ordinal order is RFC 8785's UTF-16 code unit order.
                foreach (var (key, value) in obj.OrderBy(p => p.Key, StringComparer.Ordinal))
                {
                    if (!key.All(char.IsAscii)) throw new FormatException("A key is not ASCII.");
                    if (!first) text.Append(',');
                    first = false;
                    WriteString(key, text);
                    text.Append(':');
                    Write(value, text);
                }
                text.Append('}');
                return;
            case JsonArray array:
                text.Append('[');
                for (var i = 0; i < array.Count; i++)
                {
                    if (i > 0) text.Append(',');
                    Write(array[i], text);
                }
                text.Append(']');
                return;
            case JsonValue value:
                switch (value.GetValueKind())
                {
                    case JsonValueKind.String:
                        string s;
                        try { s = value.GetValue<string>(); }
                        catch (InvalidOperationException) { throw new FormatException("A string isn't valid UTF-16."); }
                        WriteString(s, text);
                        return;
                    case JsonValueKind.True: text.Append("true"); return;
                    case JsonValueKind.False: text.Append("false"); return;
                    case JsonValueKind.Number when Integer(value) is { } n:
                        text.Append(n.ToString(CultureInfo.InvariantCulture));
                        return;
                }
                break;
        }
        throw new FormatException("Only objects, arrays, strings, booleans and integers below 2^53.");
    }

    // ECMAScript's JSON.stringify escaping, which RFC 8785 adopts: the two-character escapes, \u00xx (lowercase) for
    // the other controls, everything else as itself.
    private static void WriteString(string value, StringBuilder text)
    {
        text.Append('"');
        for (var i = 0; i < value.Length; i++)
        {
            var c = value[i];
            if (char.IsHighSurrogate(c) && i + 1 < value.Length && char.IsLowSurrogate(value[i + 1]))
            {
                text.Append(c).Append(value[++i]);
                continue;
            }
            if (char.IsSurrogate(c)) throw new FormatException("A lone surrogate.");
            switch (c)
            {
                case '"': text.Append("\\\""); break;
                case '\\': text.Append("\\\\"); break;
                case '\b': text.Append("\\b"); break;
                case '\f': text.Append("\\f"); break;
                case '\n': text.Append("\\n"); break;
                case '\r': text.Append("\\r"); break;
                case '\t': text.Append("\\t"); break;
                case < ' ': text.Append("\\u").Append(((int)c).ToString("x4", CultureInfo.InvariantCulture)); break;
                default: text.Append(c); break;
            }
        }
        text.Append('"');
    }
}
