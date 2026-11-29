using System.Net.Http.Headers;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace ExoCinema.Account;

/// <summary>The sign-in or creation answer: this PC's token and the account, and the recovery code on creation or reset.</summary>
internal sealed record AccountSignIn(string Token, string AccountId, string? RecoveryCode, string? DeviceToken = null);

/// <summary>
/// The HTTP calls of the account service (cloud/account/CLIENT.md section 3), the same client as Exo Launcher's
/// (Services/Account/ExoAccountClient.cs). Returns answers, never a token to the page: the caller keeps the token in
/// <see cref="AccountSessionStore"/>. Every request goes through <see cref="SendAsync"/> and the egress checkpoint.
/// </summary>
internal sealed class ExoAccountClient : IDisposable
{
    internal const string TestHostRefusedError = "test-host-refused";
    /// <summary>The live service, or the test override EXO_ACCOUNT_URL names (Net/AccountEndpoint.cs).</summary>
    internal static Uri Service => Net.AccountEndpoint.Current;
    private static readonly TimeSpan Timeout = TimeSpan.FromSeconds(20);
    internal static readonly TimeSpan BusyBudget = TimeSpan.FromSeconds(5);
    private readonly HttpClient _http;
    private readonly Func<TimeSpan, CancellationToken, Task> _wait;
    private readonly bool _refusedRealService;

    internal ExoAccountClient(
        HttpMessageHandler? handler = null,
        Uri? service = null,
        Func<TimeSpan, CancellationToken, Task>? wait = null,
        string? dataDir = null)
    {
        var target = service ?? Service;
        _refusedRealService = RefusesRealService(dataDir ?? AppInfo.Data, target, handler is not null, HostMode.IsDisposable, HostMode.TestRun);
        _http = Net.ExoHttp.Create(Net.Egress.Purpose.Account, Timeout, handler ?? NewHandler());
        _http.BaseAddress = target;
        _wait = wait ?? Task.Delay;
    }

    internal static SocketsHttpHandler NewHandler() => new() { AllowAutoRedirect = false, UseCookies = false };

    internal static bool IsRealService(Uri? uri) =>
        uri is not null && string.Equals(uri.Host, Net.AccountEndpoint.Live.Host, StringComparison.OrdinalIgnoreCase);

    internal static bool IsTempDataDir(string? dataDir)
    {
        if (string.IsNullOrWhiteSpace(dataDir)) return false;
        if (AppInfo.IsUnderRoot(dataDir, Path.GetTempPath())) return true;
        var localTemp = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Temp");
        return AppInfo.IsUnderRoot(dataDir, localTemp);
    }

    internal static bool RefusesRealService(string? dataDir, Uri? service, bool hasCustomHandler, bool isDisposable, bool isTestRun)
    {
        if (hasCustomHandler) return false;
        if (!IsRealService(service ?? Service)) return false;
        return isDisposable || isTestRun || IsTempDataDir(dataDir);
    }

    internal static TimeSpan? BusyWait(AccountReply reply, TimeSpan waited, int retries, bool throttled)
    {
        if (reply.Status != 503 || reply.Error != "busy") return null;
        var next = TimeSpan.FromSeconds(Math.Clamp(reply.RetryAfterSeconds ?? 1, 1, 2));
        if (throttled) return retries == 0 ? next : null;
        return waited + next <= BusyBudget ? next : null;
    }

    public void Dispose() => _http.Dispose();

    /// <summary>Sends one request. Network failure and timeouts come back as status 0; a non-JSON error body as "bad-response".</summary>
    internal async Task<AccountReply> SendAsync(HttpMethod method, string path, string? token, JsonObject? body, CancellationToken ct = default, bool throttled = false)
    {
        var waited = TimeSpan.Zero;
        for (var retries = 0; ; retries++)
        {
            var reply = await SendOnceAsync(method, path, token, body, ct).ConfigureAwait(false);
            if (BusyWait(reply, waited, retries, throttled) is not { } next) return reply;
            await _wait(next, ct).ConfigureAwait(false);
            waited += next;
        }
    }

    private async Task<AccountReply> SendOnceAsync(HttpMethod method, string path, string? token, JsonObject? body, CancellationToken ct)
    {
        if (_refusedRealService)
        {
            AppLog.Shared.Write("account: refused request to real account service from a test or temp data directory");
            return new AccountReply(0, null, TestHostRefusedError, null);
        }
        using var request = new HttpRequestMessage(method, path);
        if (token is not null) request.Headers.Authorization = new AuthenticationHeaderValue("Bearer", token);
        if (body is not null) request.Content = new StringContent(body.ToJsonString(), Encoding.UTF8, "application/json");
        try
        {
            using var response = await _http.SendAsync(request, ct).ConfigureAwait(false);
            var text = await response.Content.ReadAsStringAsync(ct).ConfigureAwait(false);
            JsonNode? json = null;
            try { if (text.Length > 0) json = JsonNode.Parse(text); }
            catch (JsonException) { /* no JSON: the error below says so */ }
            var error = json is JsonObject obj && obj["error"] is JsonValue value && value.TryGetValue(out string? code) ? code : null;
            if (error is null && !response.IsSuccessStatusCode) error = "bad-response";
            var retry = response.Headers.RetryAfter?.Delta is { } delta ? (int)Math.Ceiling(delta.TotalSeconds) : (int?)null;
            return new AccountReply((int)response.StatusCode, json, error, retry);
        }
        catch (HttpRequestException)
        {
            return new AccountReply(0, null, "network", null);
        }
        catch (TaskCanceledException) when (!ct.IsCancellationRequested)
        {
            return new AccountReply(0, null, "network", null);
        }
    }

    internal Task<AccountReply> CreateAccountAsync(string email, string password, string device) =>
        SendAsync(HttpMethod.Post, "v1/account", null, Body(("email", email), ("password", password), ("device", device), ("app", "cinema")), throttled: true);

    internal Task<AccountReply> SignInAsync(string email, string password, string device, string? deviceToken = null) =>
        SendAsync(HttpMethod.Post, "v1/session", null, WithDeviceToken(Body(("email", email), ("password", password), ("device", device), ("app", "cinema")), deviceToken), throttled: true);

    internal Task<AccountReply> GetAccountAsync(string token) => SendAsync(HttpMethod.Get, "v1/account", token, null);

    internal async Task<bool> ReachableAsync(CancellationToken ct = default)
    {
        var reply = await SendOnceAsync(HttpMethod.Get, "v1/account", null, null, ct).ConfigureAwait(false);
        return !reply.Unreachable && reply.Status < 500;
    }

    internal Task<AccountReply> SignOutAsync(string token) => SendAsync(HttpMethod.Post, "v1/signout", token, null);

    internal Task<AccountReply> ChangePasswordAsync(string token, string current, string next, string? deviceToken = null) =>
        SendAsync(HttpMethod.Put, "v1/password", token, WithDeviceToken(Body(("current", current), ("password", next)), deviceToken), throttled: true);

    internal Task<AccountReply> NewRecoveryCodeAsync(string token, string password, string? deviceToken = null) =>
        SendAsync(HttpMethod.Post, "v1/recovery", token, WithDeviceToken(Body(("password", password)), deviceToken), throttled: true);

    internal Task<AccountReply> ResetAsync(string email, string code, string password, string device, string? deviceToken = null) =>
        SendAsync(HttpMethod.Post, "v1/recovery/reset", null, WithDeviceToken(Body(("email", email), ("code", code), ("password", password), ("device", device), ("app", "cinema")), deviceToken), throttled: true);

    internal Task<AccountReply> ListSessionsAsync(string token) => SendAsync(HttpMethod.Get, "v1/sessions", token, null);

    /// <summary>A PUT of changed items (CLIENT.md 7.4): one answer with what was written and what conflicts.</summary>
    internal Task<AccountReply> PutSyncAsync(string token, JsonObject body) => SendAsync(HttpMethod.Put, "v1/sync", token, body);

    /// <summary>One page of items after this cursor (CLIENT.md 7.6).</summary>
    internal Task<AccountReply> PullSyncAsync(string token, long after) =>
        SendAsync(HttpMethod.Get, "v1/sync?after=" + after.ToString(System.Globalization.CultureInfo.InvariantCulture), token, null);

    /// <summary>One page of the export (CLIENT.md 7.7). Tombstones come back with a null value.</summary>
    internal Task<AccountReply> ExportPageAsync(string token, long after) =>
        SendAsync(HttpMethod.Get, "v1/export?after=" + after.ToString(System.Globalization.CultureInfo.InvariantCulture), token, null);

    internal Task<AccountReply> RemoveSessionAsync(string token, string device) =>
        SendAsync(HttpMethod.Delete, "v1/sessions/" + device, token, null);

    internal Task<AccountReply> DeleteAccountAsync(string token, string password, string? deviceToken = null) =>
        SendAsync(HttpMethod.Delete, "v1/account", token, WithDeviceToken(Body(("password", password)), deviceToken), throttled: true);

    /// <summary>The account id and this PC's token from an answer that carries them (201 create, 200 sign-in or reset).</summary>
    internal static AccountSignIn? ReadSignIn(AccountReply reply)
    {
        if (!reply.Ok || reply.Body is not JsonObject obj) return null;
        var token = obj["token"]?.GetValue<string>();
        var id = obj["account"]?["id"]?.GetValue<string>();
        if (token is null || id is null) return null;
        return new AccountSignIn(token, id, obj["recoveryCode"]?.GetValue<string>(), obj["deviceToken"]?.GetValue<string>());
    }

    private static JsonObject Body(params (string Key, string Value)[] fields)
    {
        var body = new JsonObject();
        foreach (var (key, value) in fields) body[key] = value;
        return body;
    }

    private static JsonObject WithDeviceToken(JsonObject body, string? deviceToken)
    {
        if (!string.IsNullOrEmpty(deviceToken)) body["deviceToken"] = deviceToken;
        return body;
    }
}
