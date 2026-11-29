using System.Text.Json;
using System.Text.Json.Nodes;
using ExoCinema.Account;

namespace ExoCinema.Host;

internal sealed partial class CinemaHost
{
    private AccountSyncHost? _accountSync;

    private async Task<JsonNode?> AccountAsync(string op, JsonNode? args)
    {
        switch (op)
        {
            case "account":
                var session = LiveAccount.Current();
                return new JsonObject
                {
                    ["enabled"] = true,
                    ["signedIn"] = session is not null,
                    ["email"] = session?.Email,
                    ["accountId"] = session?.AccountId,
                };
            case "account-create":
                return Signed(await LiveAccount.CreateAsync(Text(args, "email"), Text(args, "password")));
            case "account-signin":
                return Signed(await LiveAccount.SignInAsync(Text(args, "email"), Text(args, "password")));
            case "account-sync-status":
                return _accountSync?.Status() ?? new JsonObject();
            case "account-sync-now":
                if (_accountSync is { } syncNow) await syncNow.SyncNowAsync();
                return _accountSync?.Status() ?? new JsonObject();
            case "account-signout":
                await LiveAccount.SignOutAsync();
                return new JsonObject { ["ok"] = true };
            case "account-sessions":
                return await LiveAccount.SessionsAsync();
            case "account-revoke":
                return Answer(await LiveAccount.RevokeAsync(Text(args, "device")));
            case "account-password":
                return Answer(await LiveAccount.ChangePasswordAsync(Text(args, "current"), Text(args, "password")));
            case "account-recovery":
                return Answer(await LiveAccount.NewRecoveryCodeAsync(Text(args, "password")));
            case "account-delete":
                var deleted = await LiveAccount.DeleteAsync(Text(args, "password"));
                if (deleted.Ok) _accountSync?.Forget();
                return Answer(deleted);
            case "account-export":
                return await ExportAccountAsync();
            case "account-reset":
                return Signed(await LiveAccount.ResetAsync(Text(args, "email"), Text(args, "code"), Text(args, "password")));
            default:
                return new JsonObject { ["enabled"] = false };
        }
    }

    private static string Text(JsonNode? args, string key) => (string?)args?[key] ?? "";

    private void StartAccountSync()
    {
        _accountSync = new AccountSyncHost(AppInfo.Data, LiveAccount.Current, Watch.WatchStore.Ledger.Synced, SyncedSettings.Items, SyncTaken, _log.Write);
        _accountSync.Start();
    }

    private JsonObject Signed(AccountOutcome outcome)
    {
        if (outcome.Ok) _ = _accountSync?.SyncNowAsync();
        return Answer(outcome);
    }

    private async Task<JsonNode?> ExportAccountAsync()
    {
        if (LiveAccount.Current() is not { } session) return new JsonObject { ["ok"] = false, ["message"] = "Sign in first." };
        using var client = new ExoAccountClient();
        var collected = await AccountExport.CollectAsync(client, session.Token, DateTimeOffset.Now);
        if (!collected.Ok || collected.File is null)
            return new JsonObject { ["ok"] = false, ["message"] = AccountMessages.For(collected.Error) };
        var path = await Win32SaveDialog.PickJsonSavePathAsync(Volatile.Read(ref _runeHwnd), "Exo account data");
        if (string.IsNullOrWhiteSpace(path)) return new JsonObject { ["ok"] = true, ["cancelled"] = true };
        await File.WriteAllTextAsync(path, collected.File.ToJsonString(new JsonSerializerOptions { WriteIndented = true }));
        return new JsonObject { ["ok"] = true };
    }

    private static JsonObject Answer(AccountOutcome outcome) => new()
    {
        ["ok"] = outcome.Ok,
        ["message"] = outcome.Message,
        ["error"] = outcome.Error,
        ["offline"] = outcome.Offline,
        ["retryAfter"] = outcome.RetryAfterSeconds,
        ["recoveryCode"] = outcome.RecoveryCode,
    };
}
