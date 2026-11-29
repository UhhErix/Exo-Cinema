using System.Security.Cryptography;
using System.Security.Principal;
using System.Text;
using System.Text.Json;
using Microsoft.Win32;

namespace ExoCinema.Account;

/// <summary>The signed-in account on this PC: the session token, the account id and the email as typed.</summary>
internal sealed record AccountSession(string Token, string AccountId, string Email, string? DeviceToken = null);

/// <summary>
/// The session token file (CLIENT.md section 6), the same rules as Exo Launcher's AccountSessionStore: sealed with Windows
/// DPAPI for this Windows user, written atomically, and never in settings, logs or a plain backup. A damaged or foreign
/// file reads as signed out and is kept, so local data is never deleted over it.
/// </summary>
internal sealed class AccountSessionStore
{
    internal const string FileName = "account-session.bin";
    private static readonly byte[] Entropy = "Exo Cinema account"u8.ToArray();
    private static readonly object Gate = new();
    private readonly string _path;

    internal AccountSessionStore(string dataDir) => _path = Path.Combine(dataDir, FileName);

    internal static string PathIn(string dataDir) => Path.Combine(dataDir, FileName);

    internal void Save(AccountSession session)
    {
        lock (Gate) Write(session);
    }

    internal bool Update(Func<AccountSession, AccountSession?> change)
    {
        lock (Gate)
        {
            if (Load() is not { } current || change(current) is not { } next || next == current) return false;
            Write(next);
            return true;
        }
    }

    private void Write(AccountSession session)
    {
        var blob = ProtectedData.Protect(
            JsonSerializer.SerializeToUtf8Bytes(new Stored(session.Token, session.AccountId, session.Email, session.DeviceToken)), Entropy, DataProtectionScope.CurrentUser);
        AtomicFile.WriteAllBytes(_path, blob);
    }

    /// <summary>The saved session, or null when there is none or it cannot be read on this PC. Never deletes.</summary>
    internal AccountSession? Load()
    {
        if (!File.Exists(_path)) return null;
        try
        {
            var stored = JsonSerializer.Deserialize<Stored>(ProtectedData.Unprotect(File.ReadAllBytes(_path), Entropy, DataProtectionScope.CurrentUser));
            if (stored is null || string.IsNullOrEmpty(stored.Token) || string.IsNullOrEmpty(stored.AccountId)) return null;
            return new AccountSession(stored.Token, stored.AccountId, stored.Email ?? "", stored.DeviceToken);
        }
        catch (Exception e) when (e is CryptographicException or JsonException or IOException or UnauthorizedAccessException or ArgumentException)
        {
            return null;
        }
    }

    internal void Clear()
    {
        lock (Gate)
        {
            try { if (File.Exists(_path)) File.Delete(_path); }
            catch (IOException) { /* the next sign-in replaces it */ }
            catch (UnauthorizedAccessException) { }
        }
    }

    private sealed record Stored(string Token, string AccountId, string? Email, string? DeviceToken = null);
}

/// <summary>
/// The device id the service keys a session by (CLIENT.md 4.3): 16 random bytes as 32 lowercase hex, kept in a plain file
/// (it is not a secret), made once and reused on every start.
/// </summary>
internal static class AccountDevice
{
    internal const string FileName = "device-id.txt";
    private static readonly byte[] Salt = "Exo.AccountDevice.v1"u8.ToArray();

    internal static Func<(string MachineGuid, string UserSid)?>? IdentityProvider { get; set; }

    internal static string Id(string dataDir)
    {
        if (PcId() is { } stable) return stable;
        if (ReadLegacyId(dataDir) is { } saved) return saved;
        var id = Convert.ToHexStringLower(RandomNumberGenerator.GetBytes(16));
        AtomicFile.WriteAllText(Path.Combine(dataDir, FileName), id);
        return id;
    }

    internal static string? PcId()
    {
        var identity = CurrentMachineIdentity();
        return identity is { } pair ? DerivePcId(pair.MachineGuid, pair.UserSid) : null;
    }

    internal static string DerivePcId(string machineGuid, string userSid)
    {
        var payload = Encoding.UTF8.GetBytes($"{machineGuid.Trim()}|{userSid.Trim()}");
        Span<byte> mac = stackalloc byte[32];
        HMACSHA256.HashData(Salt, payload, mac);
        return Convert.ToHexStringLower(mac[..16]);
    }

    internal static string? ReadLegacyId(string? dir)
    {
        if (string.IsNullOrWhiteSpace(dir)) return null;
        try
        {
            var path = Path.Combine(dir, FileName);
            if (!File.Exists(path)) return null;
            var saved = File.ReadAllText(path).Trim();
            return IsValid(saved) ? saved : null;
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or ArgumentException)
        {
            return null;
        }
    }

    private static (string MachineGuid, string UserSid)? CurrentMachineIdentity()
    {
        if (IdentityProvider is { } provider) return provider();
        try
        {
            using var hive = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64);
            using var key = hive.OpenSubKey(@"SOFTWARE\Microsoft\Cryptography");
            var guid = key?.GetValue("MachineGuid") as string;
            using var identity = WindowsIdentity.GetCurrent();
            var sid = identity.User?.Value;
            if (string.IsNullOrWhiteSpace(guid) || string.IsNullOrWhiteSpace(sid)) return null;
            return (guid.Trim(), sid.Trim());
        }
        catch (Exception e) when (e is UnauthorizedAccessException or IOException or System.Security.SecurityException)
        {
            return null;
        }
    }

    internal static bool IsValid(string id) =>
        id.Length == 32 && id.All(c => c is >= '0' and <= '9' or >= 'a' and <= 'f');
}
