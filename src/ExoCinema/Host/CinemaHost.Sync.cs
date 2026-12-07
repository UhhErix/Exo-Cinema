using System.Text.Json.Nodes;
using ExoCinema.Sync;

namespace ExoCinema.Host;

internal sealed partial class CinemaHost
{
    internal static readonly KeptItems SyncedSettings = new(CinemaSettings.App, Path.Combine("sync", "cinema.dat"), "Exo Cinema settings sync v1");

    private void SyncPut(JsonNode msg)
    {
        var item = msg["item"];
        var hasCmd = msg["cmd"] is not null;
        var type = (string?)item?["type"]
            ?? (string?)msg["syncType"]
            ?? (string?)msg["itemType"]
            ?? (string?)msg["kind"]
            ?? (string?)msg["category"]
            ?? (hasCmd ? (string?)msg["type"] : null);
        var id = (string?)item?["id"] ?? (string?)msg["id"];
        var body = item is not null ? item["body"] : msg["body"];
        if (type is null || id is null || !CinemaSettings.Accept(type, id, body))
        {
            _log.Write($"sync: refused a {type} the UI sent");
            return;
        }
        lock (SyncedSettings.Items) SyncedSettings.Items.Put(type, id, body?.DeepClone());
    }

    private void PostStoredSettings()
    {
        var items = new JsonArray();
        lock (SyncedSettings.Items)
            foreach (var stored in SyncedSettings.Items.Items)
                if (stored.Body is not null && CinemaSettings.Accept(stored.Type, stored.Id, stored.Body))
                    items.Add(new JsonObject { ["type"] = stored.Type, ["id"] = stored.Id, ["body"] = stored.Body.DeepClone() });
        if (items.Count > 0) PostJson(new JsonObject { ["type"] = "synced", ["items"] = items }.ToJsonString());
    }
}
