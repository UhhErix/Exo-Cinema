using System.Diagnostics;
using System.Text.Json;
using System.Text.Json.Nodes;
using Exo.Identity;

namespace ExoCinema.Host;

internal sealed partial class CinemaHost
{
    private readonly AppSettings _settings = AppSettings.Load();
    private readonly AppUpdater _updater = new();
    private bool _installing;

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
        try
        {
            var data = await AppAsync((string)msg["op"]!, msg["args"]);
            PostJson($"{{\"type\":\"reply\",\"id\":{id},\"ok\":true,\"data\":{data?.ToJsonString() ?? "null"}}}");
        }
        catch (Exception e)
        {
            _log.Write($"app {(string?)msg["op"]}: {AppLog.Kind(e)}");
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
                if (args?["onboarded"] is { } onboarded) _settings.Onboarded = (bool)onboarded;
                if (args?["whatsNewSeen"] is { } seen) _settings.WhatsNewSeen = (string?)seen;
                if (args?["accountOffered"] is { } offered) _settings.AccountOffered = (bool)offered;
                _settings.Save();
                return Info();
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
            case "profile-get":
                return ReadProfile();
            case "profile-save":
                return SaveProfile(args);
            case "profile-avatar-path":
                return ResolveProfileAvatarPath(args);
            case var account when account.StartsWith("account", StringComparison.Ordinal):
                return await AccountAsync(account, args);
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

    private static string ProfileFilePath => Path.Combine(AppInfo.Data, "profile.json");

    internal static JsonObject ReadProfile()
    {
        JsonObject profile;
        try
        {
            profile = File.Exists(ProfileFilePath) && JsonNode.Parse(File.ReadAllText(ProfileFilePath)) is JsonObject existing
                ? existing
                : new JsonObject();
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or JsonException)
        {
            profile = new JsonObject();
        }
        var avatarPath = ProfileMedia.FileOf(profile["avatar"], Sync.ProfileMedia.Folder);
        profile["avatarPath"] = avatarPath;
        return profile;
    }

    internal static JsonObject SaveProfile(JsonNode? args)
    {
        var profile = ReadProfile();
        profile.Remove("avatarPath");
        var input = args?["profile"] as JsonObject ?? args as JsonObject;
        if (input is not null)
        {
            if (input["displayName"] is { } dn) profile["displayName"] = dn?.DeepClone();
            if (input["handle"] is { } handle) profile["handle"] = handle?.DeepClone();
            if (input["bio"] is { } bio) profile["bio"] = bio?.DeepClone();
            if (input["accent"] is { } accent) profile["accent"] = accent?.DeepClone();
            if (input["badge"] is { } badge) profile["badge"] = badge?.DeepClone();
            if (input["avatar"] is { } avatar) profile["avatar"] = avatar?.DeepClone();
            if (input["banner"] is { } banner) profile["banner"] = banner?.DeepClone();
            if (input["bannerPath"] is { } bannerPath) profile["bannerPath"] = bannerPath?.DeepClone();
            if ((string?)input["avatarSourcePath"] is { Length: > 0 } sourcePath && File.Exists(sourcePath))
            {
                if (ProfileMedia.Keep(sourcePath, Sync.ProfileMedia.Folder) is { } kept)
                    profile["avatar"] = ProfileItems.Media(kept.Sha, kept.Type, kept.Bytes);
            }
        }
        AtomicFile.WriteAllText(ProfileFilePath, profile.ToJsonString(new JsonSerializerOptions { WriteIndented = true }));
        profile["avatarPath"] = ProfileMedia.FileOf(profile["avatar"], Sync.ProfileMedia.Folder);
        return profile;
    }

    internal static JsonObject ResolveProfileAvatarPath(JsonNode? args)
    {
        JsonNode? media = args?["media"];
        if (media is null && (string?)args?["sha"] is { Length: > 0 } sha && (string?)args?["type"] is { Length: > 0 } type)
        {
            var bytes = (long?)args?["bytes"] ?? 1L;
            media = ProfileItems.Media(sha, type, bytes);
        }
        if (media is null)
        {
            var saved = ReadProfile();
            return new JsonObject { ["path"] = (string?)saved["avatarPath"] };
        }
        return new JsonObject { ["path"] = ProfileMedia.FileOf(media, Sync.ProfileMedia.Folder) };
    }

    private JsonObject Info() => new()
    {
        ["version"] = AppInfo.Version,
        ["onboarded"] = _settings.Onboarded,
        ["whatsNewSeen"] = _settings.WhatsNewSeen,
        ["accountOffered"] = _settings.AccountOffered,
        ["server"] = _library.Jellyfin.SignedIn,
        ["update"] = UpdateState(),
    };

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
        if (_installing) return;
        _installing = true;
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
            AppUpdater.Run(setup);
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
            _installing = false;
        }
    }

    private const string NotInstalled = "This copy of Exo Cinema wasn't installed by Setup, so it can't update itself.";

    private static string Plain(Exception e) => e switch
    {
        HttpRequestException { StatusCode: null } => "The update couldn't be reached. Check your connection and try again.",
        HttpRequestException or InvalidDataException or InvalidOperationException or ArgumentException or AccountClient.AccountException => e.Message,
        TaskCanceledException => "That took too long to answer. Try again.",
        _ => "Something went wrong: " + e.Message,
    };
}
