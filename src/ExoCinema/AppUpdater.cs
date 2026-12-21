using System.Diagnostics;
using System.Net;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

namespace ExoCinema;

/// <summary>
/// New versions, from Exo's update address first: it names the latest release and hands its files over from Exo's own
/// copy on Cloudflare. Nothing else is asked: when the address doesn't answer, there is no update this time. Install
/// downloads that release's Setup and its SHA-256, checks the file against it and against its own version details,
/// and runs it silently: Setup closes Exo Cinema, swaps the new version in and opens it again.
/// An installed copy first tries a file-level update (Updates\, misc\updates\file-level-updates.md): only the files
/// that changed are downloaded and the new app folder is put together beside the old one; Setup stays the way whenever
/// that can't be used (no file list for the release, a file that doesn't check out, a swap that didn't finish).
/// </summary>
internal sealed partial class AppUpdater
{
    private const string Exo = "https://updates.getexo.app/v1/cinema";
    private const string SetupName = "ExoCinema-Setup.exe";
    private static readonly string Folder = Path.Combine(AppInfo.Data, "updates");

    private readonly HttpClient _http;

    /// <summary>The newer version found by the last check, with its What's New, or null.</summary>
    public string? Latest { get; private set; }
    public JsonNode? Notes { get; private set; }
    // Setup's size for the newest release, when Exo's address gave it: changed files that weigh as much aren't worth fetching one by one.
    private long? _setupBytes;

    public AppUpdater()
    {
        _http = Net.ExoHttp.Create(Net.Egress.Purpose.Updates, TimeSpan.FromSeconds(30), new SocketsHttpHandler { AllowAutoRedirect = false, AutomaticDecompression = DecompressionMethods.All });
        _http.DefaultRequestHeaders.UserAgent.ParseAdd($"ExoCinema/{AppInfo.Version}");
    }

    /// <summary>Setups from earlier updates, which are done with once Exo Cinema starts again.</summary>
    public static void CleanUp()
    {
        if (AppInfo.IsUnderRoot(Folder, AppInfo.Data)) Updates.FileUpdater.TryDelete(Folder);
        // A file-level update that was cut short: its folders go, and how it ended is recorded (Updates\UpdateSwap.cs).
        if (AppInfo.Installed && !HostMode.IsDisposable) Updates.UpdateSwap.OnStart(AppContext.BaseDirectory, AppLog.Shared.Write);
    }

    public async Task<string?> CheckAsync(CancellationToken ct = default)
    {
        var found = await LatestFromExoAsync(ct);
        if (found is not { } latest || latest <= System.Version.Parse(AppInfo.Version))
        {
            Latest = null;
            Notes = null;
            return null;
        }
        var version = latest.ToString(3);
        if (version != Latest)
        {
            Notes = null;
            try { Notes = CheckedNotes(await GetAssetStringAsync(version, "whats-new.json", 64 * 1024, ct), version); } catch (Exception e) when (e is HttpRequestException or InvalidDataException or TaskCanceledException) { }
        }
        Latest = version;
        return version;
    }

    internal const int CurrentReleaseEpoch = 2;

    internal static System.Version? ReadLatest(JsonNode? n) =>
        (string?)n?["app"] == "cinema" && (string?)n?["tag"] is { } tag && TagOnly().Match(tag) is { Success: true } m
        && n?["epoch"] is JsonValue e && e.TryGetValue<int>(out var epoch) && epoch >= CurrentReleaseEpoch
        && System.Version.TryParse(m.Groups[1].Value, out var v) ? v : null;

    // Exo's address: {"app":"cinema","tag":"vX.Y.Z","epoch":2,...}; only tag and epoch are read. Without epoch 2 it is the
    // line before the 0.1.0 reset (up to 1.6.0), never newer. Ten seconds, and no answer means no update this time.
    private async Task<System.Version?> LatestFromExoAsync(CancellationToken ct)
    {
        try
        {
            using var wait = CancellationTokenSource.CreateLinkedTokenSource(ct);
            wait.CancelAfter(TimeSpan.FromSeconds(10));
            var n = JsonNode.Parse(await GetStringAsync($"{Exo}/latest", 4 * 1024, wait.Token));
            _setupBytes = n?["checks"]?["setup"]?["size"] is JsonValue size && size.TryGetValue<long>(out var bytes) && bytes > 0 ? bytes : null;
            return ReadLatest(n);
        }
        catch (Exception e) when (e is HttpRequestException or InvalidDataException or TaskCanceledException or System.Text.Json.JsonException or InvalidOperationException)
        {
            return null;
        }
    }

    /// <summary>Downloads and checks the latest Setup; returns its path once it is safe to run.</summary>
    public async Task<string> DownloadAsync(Action<double> progress, CancellationToken ct = default)
    {
        var version = Latest ?? throw new InvalidOperationException("No update to install.");
        // Only the files that changed, for the copy Setup installed. Anything that stops it leaves the app as it was,
        // and Setup is downloaded as before.
        if (AppInfo.Installed && !HostMode.IsDisposable)
        {
            try
            {
                var files = new Updates.FileUpdater(AppContext.BaseDirectory, Exo, GetAsync, AppLog.Shared.Write);
                var staged = await files.StageAsync(version, _setupBytes, progress, ct);
                return Updates.UpdateSwap.Arm(staged, Environment.ProcessId);
            }
            catch (Exception e) when (Updates.FileUpdater.FallsBack(e))
            {
                AppLog.Shared.Write($"update: Setup is used instead of a file-level update ({(e as Updates.FileUpdateUnavailable)?.Reason ?? AppLog.Kind(e)})");
                progress(0);
            }
        }
        var sumText = await GetAssetStringAsync(version, SetupName + ".sha256", 1024, ct);
        var sum = Sha256Head().Match(sumText).Value;
        if (sum.Length != 64) throw new InvalidDataException("The release's checksum couldn't be read.");

        Directory.CreateDirectory(Folder);
        if (Updates.PayloadManifest.IsReparsePoint(Folder))
            throw new InvalidDataException("The updates folder is a link, so Setup wasn't written.");
        var exe = Path.Combine(Folder, $"ExoCinema-Setup-{version}.exe");
        var part = $"{exe}.{Environment.ProcessId}.{Guid.NewGuid():N}.part";
        var promoted = false;
        try
        {
            using (var r = await GetAssetAsync(version, SetupName, ct))
            await using (var from = await r.Content.ReadAsStreamAsync(ct))
            await using (var to = new FileStream(part, FileMode.CreateNew, FileAccess.Write, FileShare.None, 1 << 16, FileOptions.Asynchronous))
            {
                var total = r.Content.Headers.ContentLength ?? 0;
                using var hash = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
                var buffer = new byte[1 << 16];
                long done = 0;
                int n;
                while ((n = await from.ReadAsync(buffer, ct)) > 0)
                {
                    await to.WriteAsync(buffer.AsMemory(0, n), ct);
                    hash.AppendData(buffer, 0, n);
                    done += n;
                    if (total > 0) progress((double)done / total);
                }
                if (total > 0 && done != total) throw new InvalidDataException("The download stopped short. Try again.");
                if (!CryptographicOperations.FixedTimeEquals(hash.GetHashAndReset(), Convert.FromHexString(sum)))
                    throw new InvalidDataException("The download doesn't match the release's checksum, so it wasn't run.");
            }
            var info = FileVersionInfo.GetVersionInfo(part);
            if (info.ProductName != "Exo Cinema" || info.FileDescription != "Exo Cinema Setup")
                throw new InvalidDataException("The download isn't Exo Cinema's Setup, so it wasn't run.");
            File.Move(part, exe, overwrite: true);
            promoted = true;
            return exe;
        }
        finally
        {
            if (!promoted)
            {
                try { if (File.Exists(part)) File.Delete(part); }
                catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
            }
        }
    }

    /// <summary>Runs Setup with no window of its own; it closes this copy and opens the new one.</summary>
    public static void Run(string setup, nint window = 0)
    {
        var pictureOf = Updates.UpdatePicture.Window(window);
        // A file-level update is already waiting for Exo Cinema to close (UpdateSwap.Arm): there is no Setup to run.
        if (Updates.UpdateSwap.IsToken(setup))
        {
            if (pictureOf != 0) Updates.UpdatePicture.HoldForSwap(pictureOf, AppContext.BaseDirectory, Folder, Environment.ProcessId);
            return;
        }
        using var held = Updates.UpdatePicture.HeldEvent(pictureOf);
        var start = new ProcessStartInfo(setup) { UseShellExecute = false, CreateNoWindow = true, WorkingDirectory = AppInfo.Data };
        foreach (var a in Updates.UpdatePicture.SetupArguments(held is null ? 0 : pictureOf)) start.ArgumentList.Add(a);
        start.Environment["EXO_CINEMA_SILENT_INSTALL"] = "1";
        Process.Start(start)?.Dispose();
        held?.WaitOne(Updates.UpdatePicture.HeldMost);
    }

    // A release file, from Exo's address only. The checksum decides what runs.
    private static string AssetUrl(string version, string name) => $"{Exo}/download/v{version}/{name}";

    private Task<HttpResponseMessage> GetAssetAsync(string version, string name, CancellationToken ct) => GetAsync(AssetUrl(version, name), ct);

    private Task<string> GetAssetStringAsync(string version, string name, int limit, CancellationToken ct) => GetStringAsync(AssetUrl(version, name), limit, ct);

    // Redirects are followed by hand, and only within Exo's update address (Net/Egress.cs).
    private async Task<HttpResponseMessage> GetAsync(string url, CancellationToken ct)
    {
        var uri = new Uri(url);
        for (var hop = 0; hop < 6; hop++)
        {
            if (!Net.Egress.Allowed(uri, Net.Egress.Purpose.Updates))
                throw new HttpRequestException($"The update pointed somewhere other than Exo's update address ({uri.Host}).");
            var r = await _http.GetAsync(uri, HttpCompletionOption.ResponseHeadersRead, ct);
            if ((int)r.StatusCode is >= 300 and < 400 && r.Headers.Location is { } next)
            {
                uri = next.IsAbsoluteUri ? next : new Uri(uri, next);
                r.Dispose();
                continue;
            }
            if (!r.IsSuccessStatusCode)
            {
                r.Dispose();
                throw new HttpRequestException($"{uri.Host} answered {(int)r.StatusCode}.");
            }
            return r;
        }
        throw new HttpRequestException("Too many redirects.");
    }

    private async Task<string> GetStringAsync(string url, int limit, CancellationToken ct)
    {
        using var r = await GetAsync(url, ct);
        var bytes = await r.Content.ReadAsByteArrayAsync(ct);
        if (bytes.Length > limit) throw new InvalidDataException("Too large.");
        return Encoding.UTF8.GetString(bytes);
    }

    // A release's What's New, as the page will draw it: its version, then 1 to 30 short items of plain text.
    private static JsonNode CheckedNotes(string text, string version)
    {
        var n = JsonNode.Parse(text) ?? throw new InvalidDataException("Empty.");
        if ((string?)n["version"] != version || n["items"] is not JsonArray items || items.Count is < 1 or > 30)
            throw new InvalidDataException("Not this release's notes.");
        foreach (var item in items)
        {
            static bool Plain(string? s, int max) => s is { Length: > 0 } && s.Length <= max && !s.Any(char.IsControl);
            if (!Plain((string?)item?["title"], 80) || !Plain((string?)item?["detail"], 240) || (string?)item?["icon"] is not { } icon || !IconName().IsMatch(icon))
                throw new InvalidDataException("An item isn't plain text.");
        }
        return n;
    }

    [GeneratedRegex(@"^v(\d+\.\d+\.\d+)$", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex TagOnly();

    [GeneratedRegex(@"^[0-9a-fA-F]{64}", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex Sha256Head();

    [GeneratedRegex(@"^[A-Za-z]{1,32}$", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex IconName();
}
