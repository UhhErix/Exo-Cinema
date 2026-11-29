using System.Net;
using System.Net.Http.Headers;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json.Nodes;
using ExoCinema.Account;
using ExoCinema.Net;

namespace ExoCinema.Tests;

[Collection("Shared log")]
public sealed class AccountParityAndHardeningTests : IDisposable
{
    private const string Device = "0123456789abcdef0123456789abcdef";
    private static readonly DateTimeOffset T0 = new(2026, 11, 9, 12, 0, 0, TimeSpan.Zero);
    private readonly string _root = Path.Combine(Path.GetTempPath(), "exo-cinema-parity-" + Guid.NewGuid().ToString("N"));

    public AccountParityAndHardeningTests() => Directory.CreateDirectory(_root);

    public void Dispose()
    {
        AccountDevice.IdentityProvider = null;
        try { Directory.Delete(_root, recursive: true); }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }

    private sealed class CaptureHandler(Func<HttpRequestMessage, JsonObject?, HttpResponseMessage> responder) : HttpMessageHandler
    {
        public List<(HttpMethod Method, string Path, JsonObject? Body)> Requests { get; } = [];

        protected override async Task<HttpResponseMessage> SendAsync(HttpRequestMessage request, CancellationToken cancellationToken)
        {
            JsonObject? body = null;
            if (request.Content is not null)
            {
                var text = await request.Content.ReadAsStringAsync(cancellationToken);
                if (text.Length > 0) body = JsonNode.Parse(text)!.AsObject();
            }
            Requests.Add((request.Method, request.RequestUri?.PathAndQuery ?? "", body));
            return responder(request, body);
        }
    }

    private static HttpResponseMessage JsonResponse(HttpStatusCode status, string? json, int? retryAfterSeconds = null)
    {
        var response = new HttpResponseMessage(status)
        {
            Content = new StringContent(json ?? "", Encoding.UTF8, "application/json"),
        };
        if (retryAfterSeconds is { } s) response.Headers.RetryAfter = new RetryConditionHeaderValue(TimeSpan.FromSeconds(s));
        return response;
    }

    [Fact]
    public async Task Account_client_sends_app_cinema_and_device_token_across_auth_routes()
    {
        var handler = new CaptureHandler((_, _) => JsonResponse(HttpStatusCode.OK, "{\"token\":\"t1\",\"account\":{\"id\":\"acc-1\"},\"deviceToken\":\"dev-new\",\"recoveryCode\":\"ABCD-1234\"}"));
        using var client = new ExoAccountClient(handler, new Uri("http://127.0.0.1:8792/"));

        var created = ExoAccountClient.ReadSignIn(await client.CreateAccountAsync("sample@example.invalid", "a long synthetic password", Device));
        Assert.Equal("dev-new", created!.DeviceToken);
        Assert.Equal("cinema", handler.Requests[0].Body!["app"]!.GetValue<string>());
        Assert.Equal("/v1/account", handler.Requests[0].Path);

        var signed = ExoAccountClient.ReadSignIn(await client.SignInAsync("sample@example.invalid", "a long synthetic password", Device, "dev-stored"));
        Assert.Equal("dev-new", signed!.DeviceToken);
        Assert.Equal("cinema", handler.Requests[1].Body!["app"]!.GetValue<string>());
        Assert.Equal("dev-stored", handler.Requests[1].Body!["deviceToken"]!.GetValue<string>());
        Assert.Equal("/v1/session", handler.Requests[1].Path);

        await client.SignInAsync("sample@example.invalid", "a long synthetic password", Device, null);
        Assert.False(handler.Requests[2].Body!.ContainsKey("deviceToken"));

        await client.ResetAsync("sample@example.invalid", "ABCD-1234", "another synthetic password", Device, "dev-stored");
        Assert.Equal("cinema", handler.Requests[3].Body!["app"]!.GetValue<string>());
        Assert.Equal("dev-stored", handler.Requests[3].Body!["deviceToken"]!.GetValue<string>());

        await client.ChangePasswordAsync("t1", "old password", "new password", "dev-stored");
        Assert.Equal("dev-stored", handler.Requests[4].Body!["deviceToken"]!.GetValue<string>());

        await client.NewRecoveryCodeAsync("t1", "new password", "dev-stored");
        Assert.Equal("dev-stored", handler.Requests[5].Body!["deviceToken"]!.GetValue<string>());

        await client.DeleteAccountAsync("t1", "new password", "dev-stored");
        Assert.Equal("dev-stored", handler.Requests[6].Body!["deviceToken"]!.GetValue<string>());
    }

    [Fact]
    public async Task BusyWait_retries_503_busy_within_budget_and_limits_throttled_routes_to_one_retry()
    {
        var busy = new AccountReply(503, null, "busy", 5);
        Assert.Equal(TimeSpan.FromSeconds(2), ExoAccountClient.BusyWait(busy, TimeSpan.Zero, 0, throttled: true));
        Assert.Null(ExoAccountClient.BusyWait(busy, TimeSpan.FromSeconds(2), 1, throttled: true));
        Assert.Equal(TimeSpan.FromSeconds(2), ExoAccountClient.BusyWait(busy, TimeSpan.FromSeconds(3), 2, throttled: false));
        Assert.Null(ExoAccountClient.BusyWait(busy, TimeSpan.FromSeconds(4), 3, throttled: false));
        Assert.Null(ExoAccountClient.BusyWait(new AccountReply(503, null, "server-error", 1), TimeSpan.Zero, 0, throttled: false));

        var attempts = 0;
        var waits = new List<TimeSpan>();
        var handler = new CaptureHandler((_, _) =>
        {
            attempts++;
            return attempts == 1
                ? JsonResponse(HttpStatusCode.ServiceUnavailable, "{\"error\":\"busy\"}", retryAfterSeconds: 1)
                : JsonResponse(HttpStatusCode.OK, "{\"token\":\"t2\",\"account\":{\"id\":\"acc-2\"}}");
        });
        using var client = new ExoAccountClient(handler, new Uri("http://127.0.0.1:8792/"), (delay, _) => { waits.Add(delay); return Task.CompletedTask; });

        var reply = await client.SignInAsync("sample@example.invalid", "a long synthetic password", Device);

        Assert.True(reply.Ok);
        Assert.Equal(2, attempts);
        Assert.Equal([TimeSpan.FromSeconds(1)], waits);
    }

    [Fact]
    public async Task ReachableAsync_returns_true_on_401_and_false_on_5xx_or_network_failure()
    {
        var ct = TestContext.Current.CancellationToken;
        using (var c401 = new ExoAccountClient(new CaptureHandler((_, _) => JsonResponse(HttpStatusCode.Unauthorized, "{\"error\":\"signed-out\"}")), new Uri("http://127.0.0.1:8792/")))
            Assert.True(await c401.ReachableAsync(ct));

        using (var c503 = new ExoAccountClient(new CaptureHandler((_, _) => JsonResponse(HttpStatusCode.ServiceUnavailable, "{\"error\":\"server-error\"}")), new Uri("http://127.0.0.1:8792/")))
            Assert.False(await c503.ReachableAsync(ct));

        using (var cNet = new ExoAccountClient(new CaptureHandler((_, _) => throw new HttpRequestException("offline")), new Uri("http://127.0.0.1:8792/")))
            Assert.False(await cNet.ReachableAsync(ct));
    }

    [Fact]
    public async Task RefusesRealService_blocks_test_temp_and_disposable_hosts_before_sending()
    {
        var tempDir = Path.Combine(Path.GetTempPath(), "exo-cinema-guard-check");
        var prodDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ExoCinema");
        var devUri = new Uri("https://exo-account-dev.workers.dev/");

        Assert.True(ExoAccountClient.RefusesRealService(tempDir, AccountEndpoint.Live, hasCustomHandler: false, isDisposable: false, isTestRun: false));
        Assert.True(ExoAccountClient.RefusesRealService(prodDir, AccountEndpoint.Live, hasCustomHandler: false, isDisposable: true, isTestRun: false));
        Assert.True(ExoAccountClient.RefusesRealService(prodDir, AccountEndpoint.Live, hasCustomHandler: false, isDisposable: false, isTestRun: true));
        Assert.False(ExoAccountClient.RefusesRealService(prodDir, AccountEndpoint.Live, hasCustomHandler: false, isDisposable: false, isTestRun: false));
        Assert.False(ExoAccountClient.RefusesRealService(tempDir, AccountEndpoint.Live, hasCustomHandler: true, isDisposable: true, isTestRun: true));
        Assert.False(ExoAccountClient.RefusesRealService(tempDir, devUri, hasCustomHandler: false, isDisposable: true, isTestRun: true));

        using var client = new ExoAccountClient(handler: null, service: AccountEndpoint.Live, dataDir: _root);
        var reply = await client.SignInAsync("sample@example.invalid", "a long synthetic password", Device);
        var outcome = AccountOutcome.From(reply);

        Assert.False(reply.Ok);
        Assert.Equal(ExoAccountClient.TestHostRefusedError, reply.Error);
        Assert.False(outcome.Ok);
        Assert.False(outcome.Offline);
        Assert.Equal(HostMode.Refusal, outcome.Message);
    }

    [Fact]
    public void AccountOutcome_handles_keyring_mismatch_and_busy_without_offline_flag()
    {
        var keyring = AccountOutcome.From(new AccountReply(500, null, "keyring-mismatch", null));
        Assert.False(keyring.Offline);
        Assert.Equal(AccountMessages.For("keyring-mismatch"), keyring.Message);

        var busy = AccountOutcome.From(new AccountReply(503, null, "busy", 2));
        Assert.False(busy.Offline);
        Assert.Equal(AccountMessages.For("busy"), busy.Message);
        Assert.Equal(2, busy.RetryAfterSeconds);
    }

    [Fact]
    public void DeviceToken_is_sealed_with_DPAPI_and_KeepDeviceToken_preserves_or_rotates_it()
    {
        var store = new AccountSessionStore(_root);
        const string marker = "dev-plain-marker-7f3a";
        store.Save(new AccountSession("session-tok", "acc-1", "sample@example.invalid", marker));

        var raw = File.ReadAllBytes(AccountSessionStore.PathIn(_root));
        var needle = Encoding.UTF8.GetBytes(marker);
        var foundPlain = false;
        for (var i = 0; i <= raw.Length - needle.Length; i++)
        {
            if (raw.AsSpan(i, needle.Length).SequenceEqual(needle)) { foundPlain = true; break; }
        }
        Assert.False(foundPlain);
        Assert.Equal(marker, store.Load()!.DeviceToken);

        LiveAccount.KeepDeviceToken(_root, new AccountReply(204, null, null, null));
        Assert.Equal(marker, store.Load()!.DeviceToken);

        LiveAccount.KeepDeviceToken(_root, new AccountReply(200, JsonNode.Parse("{\"deviceToken\":\"dev-rotated\"}"), null, null));
        Assert.Equal("dev-rotated", store.Load()!.DeviceToken);
        Assert.Equal("session-tok", store.Load()!.Token);
    }

    [Fact]
    public void AccountDevice_PcId_is_stable_and_OfThisPc_merges_legacy_device_id_files()
    {
        AccountDevice.IdentityProvider = () => ("11111111-2222-3333-4444-555555555555", "S-1-5-21-100-200-300-1001");
        var local = Directory.CreateDirectory(Path.Combine(_root, "local")).FullName;
        var launcherDir = Directory.CreateDirectory(Path.Combine(local, "ExoLauncher")).FullName;
        var cinemaDir = Directory.CreateDirectory(Path.Combine(local, "ExoCinema")).FullName;
        var browserDir = Directory.CreateDirectory(Path.Combine(local, "ExoBrowser")).FullName;

        const string legacyLauncher = "b23185453b446a03b194f3bef56ae39c";
        const string legacyCinema = "6d9d01ab3d8c171722893bea3552bfc8";
        const string legacyBrowser = "fb5ab1bcd5e34d2201bf6d2470d592a1";
        const string otherPc = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        File.WriteAllText(Path.Combine(launcherDir, AccountDevice.FileName), legacyLauncher);
        File.WriteAllText(Path.Combine(cinemaDir, AccountDevice.FileName), legacyCinema);
        File.WriteAllText(Path.Combine(browserDir, AccountDevice.FileName), legacyBrowser);

        var idA = AccountDevice.Id(launcherDir);
        var idB = AccountDevice.Id(cinemaDir);
        Assert.Equal(idA, idB);
        Assert.True(AccountDevice.IsValid(idA));
        Assert.DoesNotContain("11111111", idA, StringComparison.OrdinalIgnoreCase);

        var mine = AccountDevices.OfThisPc(idB, cinemaDir, local);
        Assert.Contains(idB, mine);
        Assert.Contains(legacyLauncher, mine);
        Assert.Contains(legacyCinema, mine);
        Assert.Contains(legacyBrowser, mine);

        var rows = new List<SessionRow>
        {
            new(legacyBrowser, 100, 200, false, Name: "OLD"),
            new(legacyCinema, 150, 400, true, Name: "MAIN"),
            new(otherPc, 120, 250, false, Name: "LAPTOP-OLD"),
            new(otherPc, 130, 350, false, Name: "LAPTOP-NEW"),
        };
        var merged = AccountDevices.Merge(rows, idB, mine);

        Assert.Equal(2, merged.Count);
        Assert.True(merged[0].ThisPc);
        Assert.Equal(100, merged[0].Created);
        Assert.Equal(400, merged[0].LastUsed);
        Assert.Equal("MAIN", merged[0].Name);
        Assert.False(merged[1].ThisPc);
        Assert.Equal(otherPc, merged[1].Device);
        Assert.Equal(120, merged[1].Created);
        Assert.Equal(350, merged[1].LastUsed);
        Assert.Equal("LAPTOP-NEW", merged[1].Name);
    }

    [Fact]
    public void AccountDevice_falls_back_to_legacy_device_file_when_machine_identity_unavailable()
    {
        AccountDevice.IdentityProvider = () => null;
        var dir = Directory.CreateDirectory(Path.Combine(_root, "legacy-fallback")).FullName;
        const string legacy = "6d9d01ab3d8c171722893bea3552bfc8";
        File.WriteAllText(Path.Combine(dir, AccountDevice.FileName), legacy);

        Assert.Equal(legacy, AccountDevice.Id(dir));

        var freshDir = Directory.CreateDirectory(Path.Combine(_root, "fresh-fallback")).FullName;
        var generated = AccountDevice.Id(freshDir);
        Assert.True(AccountDevice.IsValid(generated));
        Assert.Equal(generated, AccountDevice.Id(freshDir));
    }

    [Fact]
    public void AccountSync_handles_slow_body_408_and_busy_503_retry_after()
    {
        var engine = new AccountSyncEngine(new SyncState(), new Random(7));
        engine.Write("resume", "imdb:tt0111161", "{\"ms\":1}", 1, T0);
        engine.Write("resume", "imdb:tt0111162", "{\"ms\":2}", 1, T0);
        var batch = engine.NextPush(T0.AddSeconds(3))!;

        engine.ApplyPut(batch, new AccountReply(408, null, "slow-body", null), T0.AddSeconds(3));
        Assert.Equal(1, engine.State.BatchLimit);
        Assert.Empty(engine.State.Held);

        var single = engine.NextPush(T0.AddSeconds(3))!;
        engine.ApplyPut(single, new AccountReply(408, null, "slow-body", null), T0.AddSeconds(3));
        Assert.Empty(engine.State.Held);
        Assert.Equal(1, engine.State.Failures);

        var busyEngine = new AccountSyncEngine(new SyncState(), new Random(7));
        busyEngine.Write("resume", "imdb:tt0111161", "{\"ms\":1}", 1, T0);
        var b2 = busyEngine.NextPush(T0.AddSeconds(3))!;
        busyEngine.ApplyPut(b2, new AccountReply(503, null, "busy", 30), T0.AddSeconds(3));
        Assert.True(busyEngine.State.NextAttempt >= T0.AddSeconds(33));
    }

    [Fact]
    public void Program_hardening_helpers_preserve_local_dll_loading_and_enforce_windows_11_and_host_mode()
    {
        Assert.False(WindowsRequirement.Supports(21999));
        Assert.True(WindowsRequirement.Supports(22000));
        Assert.True(WindowsRequirement.Supports(26100));

        Assert.True(NativeProcessSecurity.HardenDllSearch());
        Assert.True(NativeLibrary.TryLoad("kernel32.dll", out var k32));
        NativeLibrary.Free(k32);

        var localDll = Path.Combine(AppContext.BaseDirectory, "ExoCinema.Tests.dll");
        Assert.True(File.Exists(localDll));

        Assert.True(HostMode.TestRun);
        Assert.False(HostMode.IsDisposable);
        using (HostMode.ForceForTest(true))
        {
            Assert.True(HostMode.IsDisposable);
        }
        Assert.False(HostMode.IsDisposable);

        Assert.False(CrashReport.MayLeave(disposable: false, testRun: true, hasFakeTransport: false, never: null, testSends: "1"));
        Assert.True(CrashReport.MayLeave(disposable: false, testRun: true, hasFakeTransport: true, never: null, testSends: "1"));
        Assert.False(CrashReport.MayLeave(disposable: true, testRun: false, hasFakeTransport: false, never: null, testSends: null));
        Assert.True(CrashReport.MayLeave(disposable: false, testRun: false, hasFakeTransport: false, never: null, testSends: null));
    }

    [Fact]
    public async Task ExoHttp_ReadBodyLimitedAsync_enforces_size_cap()
    {
        var ct = TestContext.Current.CancellationToken;
        using var ok = new StringContent("hello world", Encoding.UTF8, "text/plain");
        Assert.Equal("hello world", await ExoHttp.ReadBodyLimitedAsync(ok, 32, ct));

        using var big = new StringContent(new string('x', 64), Encoding.UTF8, "text/plain");
        Assert.Null(await ExoHttp.ReadBodyLimitedAsync(big, 32, ct));
    }
}
