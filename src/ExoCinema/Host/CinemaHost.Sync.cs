using System.Text.Json.Nodes;
using Exo.Identity;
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

    private void SyncSeed(JsonNode msg)
    {
        lock (SyncedSettings.Items)
            foreach (var n in msg["items"] as JsonArray ?? [])
                if ((string?)n?["type"] is { } type && (string?)n["id"] is { } id && n["body"] is { } body && CinemaSettings.Accept(type, id, body))
                    SyncedSettings.Items.Seed(type, id, body.DeepClone());
    }

    private void SyncTaken(SyncedItems holder, IReadOnlyList<SyncBatch.Item> items)
    {
        if (holder.App == CinemaSettings.App)
        {
            var accepted = new JsonArray([.. items.Where(i => CinemaSettings.Accept(i.Type, i.Id, i.Body))
                .Select(i => (JsonNode)new JsonObject { ["type"] = i.Type, ["id"] = i.Id, ["body"] = i.Body?.DeepClone() })]);
            if (accepted.Count > 0) OnUi(() => PostJson(new JsonObject { ["type"] = "synced", ["items"] = accepted }.ToJsonString()));
        }
        else if (holder.App == Watch.WatchLedger.App) OnUi(() => Post(new { type = "watch-synced" }));
    }
}
