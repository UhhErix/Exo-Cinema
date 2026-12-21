using System.Diagnostics;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace ExoCinema.Host;

internal sealed partial class CinemaHost
{
    private readonly AppSettings _settings = AppSettings.Load();
    private readonly AppUpdater _updater = new();
    private int _installing;

    internal static readonly Dictionary<string, string> Links = new(StringComparer.Ordinal)
    {
        ["source"] = "https://getexo.app/source",
        ["issues"] = "https://getexo.app/help",
        ["privacy"] = "https://getexo.app/privacy",
        ["notices"] = "https://getexo.app/license",
        ["jellyfin-signup"] = "https://jlly.cc",
        ["aiostreams-setup"] = "https://aiostreams.elfhosted.com/stremio/configure",
        ["publicmetadb"] = "https://publicmetadb.com",
    };

    private async Task AnswerAppAsync(JsonNode msg)
    {
        var id = ReadInt(msg["id"]);
        var op = (string?)msg["op"] ?? "";
        try
        {
            var data = await AppAsync(op, msg["args"]);
            PostJson($"{{\"type\":\"reply\",\"id\":{id},\"ok\":true,\"data\":{data?.ToJsonString() ?? "null"}}}");
        }
        catch (Exception e)
        {
            _log.Write($"app {op}: {AppLog.Kind(e)}");
            Post(new { type = "reply", id, ok = false, error = Plain(e) });
        }
    }

    private async Task<JsonNode?> AppAsync(string op, JsonNode? args)
    {
        switch (op)
        {
            case "settings":
                return Info();
            case "set":
                if (args?["onboarded"] is JsonValue ob && ob.TryGetValue<bool>(out var onboarded)) _settings.Onboarded = onboarded;
                if (args?["whatsNewSeen"] is JsonValue wn && wn.TryGetValue<string>(out var seen)) _settings.WhatsNewSeen = seen;
                if (args?["reportsOn"] is JsonValue rp && rp.TryGetValue<bool>(out var reports)) { _settings.ReportsOn = reports; CrashReport.UserAllows = _settings.ReportsOn; }
                if (args?["logsOn"] is JsonValue lg && lg.TryGetValue<bool>(out var logs)) { _settings.LogsOn = logs; CrashReport.LogsOn = _settings.LogsOn; }
                _settings.Save();
                return Info();
            case "privacy":
                return new JsonObject { ["reportsOn"] = _settings.ReportsOn, ["logsOn"] = _settings.LogsOn };
            case "whats-sent":
            {
                var (pending, sent) = CrashReport.WhatsSent(AppInfo.Data);
                return new JsonObject { ["ok"] = true, ["pending"] = Lines(pending), ["sent"] = Lines(sent) };
            }
            case "delete-data":
            {
                var removed = await Task.Run(() => PrivacyData.Delete(AppInfo.Data));
                return new JsonObject { ["ok"] = true, ["message"] = "Your data was deleted.", ["removed"] = Lines(removed) };
            }
            case "check-update":
                await _updater.CheckAsync();
                return UpdateState();
            case "open-check":
                return _openCheck is not null && await _openCheck is not null ? UpdateState() : null;
            case "install-update":
                _ = InstallUpdateAsync();
                return null;
            case "logs":
                return new JsonObject { ["text"] = _log.Tail(200) };
            case "open":
                OpenAllowedLink((string?)args?["link"] ?? (string?)args?["url"]);
                return null;
        }
        throw new InvalidOperationException("Unknown request: " + op);
    }

    internal static string? ResolveAllowedUrl(string? keyOrUrl)
    {
        if (string.IsNullOrWhiteSpace(keyOrUrl)) return null;
        if (Links.TryGetValue(keyOrUrl, out var mapped)) return mapped;
        foreach (var allowed in Links.Values)
            if (string.Equals(allowed, keyOrUrl, StringComparison.OrdinalIgnoreCase)) return allowed;
        return null;
    }

    private void OpenAllowedLink(string? keyOrUrl)
    {
        if (ResolveAllowedUrl(keyOrUrl) is not { } url) return;
        try
        {
            Process.Start(new ProcessStartInfo(url) { UseShellExecute = true });
        }
        catch (Exception e)
        {
            _log.Write($"open: {AppLog.Kind(e)}");
        }
    }

    private JsonObject Info() => new()
    {
        ["version"] = AppInfo.Version,
        ["onboarded"] = _settings.Onboarded,
        ["whatsNewSeen"] = _settings.WhatsNewSeen,
        ["reportsOn"] = _settings.ReportsOn,
        ["logsOn"] = _settings.LogsOn,
        ["server"] = _library.Jellyfin.SignedIn,
        ["update"] = UpdateState(),
    };

    private static JsonArray Lines(IReadOnlyList<string> lines)
    {
        var array = new JsonArray();
        foreach (var line in lines) array.Add(line);
        return array;
    }

    private JsonObject UpdateState() => new()
    {
        ["latest"] = _updater.Latest,
        ["notes"] = _updater.Notes?.DeepClone(),
        ["installable"] = AppInfo.Installed,
        ["offer"] = AppInfo.Installed || AppInfo.OwnData,
        ["retry"] = _updater.Latest is not null && _settings.UpdateTried == _updater.Latest,
    };

    private Task<string?>? _openCheck;

    private async Task<string?> CheckOnOpenAsync()
    {
        AppUpdater.CleanUp();
        if (_settings.UpdateTried is { } tried && (!Version.TryParse(tried, out var t) || t <= Version.Parse(AppInfo.Version)))
        {
            _settings.UpdateTried = null;
            _settings.Save();
        }
        try { return await _updater.CheckAsync(); }
        catch (Exception e) when (e is HttpRequestException or TaskCanceledException or InvalidDataException)
        {
            _log.Write($"update: the check on open didn't answer ({AppLog.Kind(e)})");
            return null;
        }
    }

    private async Task InstallUpdateAsync()
    {
        if (Interlocked.CompareExchange(ref _installing, 1, 0) != 0) return;
        try
        {
            if (!AppInfo.Installed && !AppInfo.OwnData) throw new InvalidOperationException(NotInstalled);
            if (_updater.Latest is null && await _updater.CheckAsync() is null) throw new InvalidOperationException("Exo Cinema is up to date.");
            var shown = -1;
            var setup = await _updater.DownloadAsync(p =>
            {
                var percent = (int)(p * 100);
                if (percent == shown) return;
                shown = percent;
                OnUi(() => Post(new { type = "update-progress", state = "downloading", percent }));
            });
            if (!AppInfo.Installed || HostMode.IsDisposable) throw new InvalidOperationException(NotInstalled);
            OnUi(() => Post(new { type = "update-progress", state = "installing" }));
            _settings.UpdateTried = _updater.Latest;
            _settings.Save();
            AppUpdater.Run(setup, RuneHwnd);
            await Task.Delay(350);
            _requestExit?.Invoke();
        }
        catch (Exception e)
        {
            _log.Write($"update: {AppLog.Kind(e)}");
            OnUi(() => Post(new { type = "update-progress", state = "failed", message = Plain(e) }));
        }
        finally
        {
            Volatile.Write(ref _installing, 0);
        }
    }

    private const string NotInstalled = "This copy of Exo Cinema wasn't installed by Setup, so it can't update itself.";

    private static string Plain(Exception e) => e switch
    {
        HttpRequestException { StatusCode: null } => "The update couldn't be reached. Check your connection and try again.",
        HttpRequestException or InvalidDataException or InvalidOperationException or ArgumentException => e.Message,
        TaskCanceledException => "That took too long to answer. Try again.",
        _ => "Something went wrong.",
    };
}
