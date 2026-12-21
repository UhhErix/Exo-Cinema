using System.Net;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using ExoCinema.Net;
namespace ExoCinema;

/// <summary>
/// Crash, freeze and playback error reports, sent only when the person turns them on (cloud/reports; PRIVACY.md). A report is the
/// <see cref="Payload"/> and nothing else: the app, its version, the Windows build, an error's name and a few log lines.
/// The lines are scrubbed here, on this PC, before anything leaves it: addresses (the Jellyfin server's, a film's link,
/// any web address), file paths and file names, titles, the user and machine names, emails, ids and tokens. A line that
/// still looks personal after that is replaced whole. The service refuses what this lets through (cloud/reports/src/validate.js),
/// so the two lists match. A report is kept on disk and sent at the next start, or straight away for a freeze or a
/// playback error; at most once a day per signature, and five a day in all. No install id is sent.
/// </summary>
internal static partial class CrashReport
{
    internal const string Endpoint = "https://reports.getexo.app/v1/report";
    internal const int MaxExcerpt = 8192;
    internal const int MaxScrubInput = MaxExcerpt * 8;
    internal const int MaxPerDay = 5;
    internal const int MaxPending = 20;
    internal const string AppName = "cinema";
    internal const int MaxShown = 20;
    internal const long MaxHistoryBytes = 256 * 1024;

    internal static volatile bool LogsOn;

    /// <summary>What a report holds. Nothing else is ever put in one.</summary>
    internal sealed record Payload(string App, string Version, string OsBuild, string ErrorType, string Excerpt);

    /// <summary>Tests only: the transport a post goes through instead of the network (still through Egress).</summary>
    internal static Func<HttpMessageHandler>? FakeTransport { get; set; }

    private static readonly TimeSpan RegexTimeout = TimeSpan.FromSeconds(2);
    private static readonly object Gate = new();
    private static readonly List<string> Known = [];
    private static readonly HashSet<string> KeptThisRun = [];
    private static readonly SemaphoreSlim Sending = new(1, 1);
    private const int MaxKnown = 64;

    /// <summary>What the page or the player is doing now (an operation's name, never its arguments): a freeze's report says it.</summary>
    internal static volatile string Running = "start";

    [GeneratedRegex(@"\b[a-z][a-z0-9+.-]{1,15}://[^\s""'<>]*", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex Url();

    // Windows drive, %USERPROFILE% or <user> followed by a path; a UNC share; a Unix home folder; a drive written with a slash.
    [GeneratedRegex(@"(?:%[A-Za-z_]+%\\|<user>\\|\b[A-Za-z]:\\|\b[A-Za-z]:/)[^\r\n""'|()\[\]]*", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex WindowsPath();

    [GeneratedRegex(@"\\\\[^\s\\""'<>|]+(?:\\[^\r\n""'|()\[\]]*)?", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex SharePath();

    [GeneratedRegex(@"/(?:home|Users|root)/[^\r\n""'|()\[\]]*", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex UnixHome();

    [GeneratedRegex(@"\b(?:[a-z0-9-]+\.)+(?:com|net|org|io|gg|app|dev|local|lan|gl|tv|de|co|uk|us|xyz|ru|jp|me|edu|gov)\b", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex HostName();

    [GeneratedRegex(@"\b\d{1,3}(?:\.\d{1,3}){3}\b", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex IpAddress();

    [GeneratedRegex(@"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex Email();

    [GeneratedRegex(@"\b[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}\b", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex GuidId();

    [GeneratedRegex(@"[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F]", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex ControlChar();

    // A three-part token (JWT-like) logged with no label; the same rule as the Launcher's log redaction.
    [GeneratedRegex(@"[A-Za-z0-9_-]{16,}\.[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{16,}", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex DottedToken();

    [GeneratedRegex(@"\d{9,}", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex LongNumber();

    [GeneratedRegex(@"\b[A-Za-z][A-Za-z0-9_]{0,70}(?:Exception|Error)\b", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex ErrorName();

    [GeneratedRegex(@"^\d{1,4}(?:\.\d{1,4}){2}", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex VersionHead();

    [GeneratedRegex(@"^\d{1,4}\.\d{1,4}\.\d{1,4}$", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex VersionShape();

    [GeneratedRegex(@"^\d{1,5}\.\d{1,6}(\.\d{1,6}){0,2}$", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex OsBuildShape();

    [GeneratedRegex(@"^[A-Za-z][A-Za-z0-9_.]{0,79}$", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex ErrorTypeShape();

    [GeneratedRegex(@"[A-Za-z]:\\|\b[A-Za-z]:/", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)] private static partial Regex WindowsPathSweep();
    [GeneratedRegex(@"\\\\[^\s\\]+\\", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)] private static partial Regex SharePathSweep();
    [GeneratedRegex(@"(^|[^A-Za-z0-9])/(home|Users)/", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)] private static partial Regex UnixHomeSweep();
    [GeneratedRegex(@"[a-z][a-z0-9+.-]{1,15}://", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)] private static partial Regex UrlSweep();
    [GeneratedRegex(@"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+\.[A-Za-z]{2,}", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)] private static partial Regex EmailSweep();
    [GeneratedRegex(@"\d{15,}", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)] private static partial Regex LongRun();
    [GeneratedRegex(@"[A-Za-z0-9_-]{16,}\.[A-Za-z0-9_-]{6,}\.[A-Za-z0-9_-]{16,}", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)] private static partial Regex TokenSweep();
    [GeneratedRegex(@"\[[^\]]*\]|\d+", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)] private static partial Regex SignatureNoise();

    /// <summary>
    /// A media file's name (Cinema's own: a title's file), from the last dot-name before a line break. A line holding one
    /// goes whole, and app.log takes the name out too (AppLog.Clean).
    /// </summary>
    [GeneratedRegex(AppLog.MediaFilePattern, RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex MediaFile();

    /// <summary>What the service also refuses (cloud/reports/src/validate.js › PERSONAL), and the media file names. A line matching any is removed whole.</summary>
    private static readonly Regex[] PersonalPatterns =
    [
        WindowsPathSweep(), SharePathSweep(), UnixHomeSweep(), UrlSweep(), EmailSweep(), LongRun(), TokenSweep(), MediaFile(),
    ];

    /// <summary>Remembers a text that must never reach a report: an address (its host and path too), a sign-in's token, a title.</summary>
    internal static void Note(string? secret)
    {
        if (string.IsNullOrWhiteSpace(secret)) return;
        lock (Gate)
        {
            if (Known.Contains(secret.Trim(), StringComparer.OrdinalIgnoreCase)) return;
            Known.Add(secret.Trim());
            if (Known.Count > MaxKnown) Known.RemoveAt(0);
        }
    }

    private static string[] KnownSecrets()
    {
        lock (Gate) return [.. Known];
    }

    /// <summary>The secrets with the parts an address leaks by (its host, its path), longest first.</summary>
    internal static IEnumerable<string> Expand(IEnumerable<string> secrets)
    {
        var all = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var raw in secrets)
        {
            var s = raw?.Trim() ?? "";
            if (s.Length < 4) continue;
            all.Add(s);
            if (Uri.TryCreate(s, UriKind.Absolute, out var uri) && uri.Host.Length >= 4)
            {
                all.Add(uri.Host);
                var path = uri.AbsolutePath.Trim('/');
                if (path.Length >= 4)
                {
                    all.Add(path);
                    all.Add(uri.Host + "/" + path);
                }
            }
        }
        return all.OrderByDescending(x => x.Length);
    }

    /// <summary>
    /// The report for an error, as the service takes it. <paramref name="report"/> is the log's lines and the error's text;
    /// <paramref name="errorType"/> names a report type (Hang.Ui, Hang.Page, PlaybackFailed, ServerUnreachable), or null to
    /// take the first exception or error name in the text.
    /// </summary>
    internal static Payload Build(string error, string report, string version, string windows, string userName, string profile, string machineName, IEnumerable<string> secrets, string? errorType = null) =>
        BuildCore(error, report, headline: null, version, windows, userName, profile, machineName, secrets, errorType);

    private static Payload BuildCore(string error, string report, string? headline, string version, string windows, string userName, string profile, string machineName, IEnumerable<string> secrets, string? errorType)
    {
        var raw = TailWindow(report.Replace("\r", ""), MaxExcerpt * 4);
        var type = errorType ?? (ErrorName().Match(error + "\n" + raw) is { Success: true } named ? named.Value : "AppError");
        var logLines = ScrubAndFilterLines(raw, userName, profile, machineName, secrets);
        string excerpt;
        if (headline is null)
        {
            excerpt = JoinTailWithin(logLines, MaxExcerpt);
        }
        else
        {
            var headlineLines = ScrubAndFilterLines(headline.Replace("\r", "").TrimEnd('\n'), userName, profile, machineName, secrets);
            var scrubbedHeadline = JoinHeadWithin(headlineLines, MaxExcerpt);
            if (scrubbedHeadline.Length == 0)
            {
                excerpt = JoinTailWithin(logLines, MaxExcerpt);
            }
            else
            {
                var logCount = logLines.Length;
                while (logCount > 0 && logLines[logCount - 1].Length == 0) logCount--;
                var logBudget = MaxExcerpt - scrubbedHeadline.Length - 1;
                var logTail = logBudget > 0 && logCount > 0 ? JoinCompleteTailWithin(logLines, logCount, logBudget) : "";
                excerpt = logTail.Length > 0 ? logTail + "\n" + scrubbedHeadline : scrubbedHeadline;
            }
        }
        if (!LogsOn) excerpt = "";
        var head = VersionHead().Match(version);
        return new Payload(AppName, head.Success ? head.Value : "0.0.0", OsBuild(windows), type, excerpt);
    }

    private static string TailWindow(string text, int maxChars)
    {
        if (text.Length <= maxChars) return text;
        var start = text.Length - maxChars;
        var nl = text.IndexOf('\n', start);
        // Start on a complete line boundary so Scrub never sees a half-cut token or path.
        return nl >= 0 && nl + 1 < text.Length ? text[(nl + 1)..] : text[start..];
    }

    private static string TailLinesText(IEnumerable<string> lines, int maxChars)
    {
        var kept = new Queue<string>();
        var total = 0;
        foreach (var raw in lines)
        {
            var clean = raw.Replace("\r", "");
            foreach (var part in clean.Split('\n'))
            {
                kept.Enqueue(part);
                total += part.Length + (kept.Count > 1 ? 1 : 0);
                while (kept.Count > 1 && total > maxChars)
                {
                    var dropped = kept.Dequeue();
                    total -= dropped.Length + 1;
                }
            }
        }
        var arr = kept.ToArray();
        var count = arr.Length;
        while (count > 0 && arr[count - 1].Length == 0) count--;
        return count == 0 ? "" : string.Join('\n', arr.Take(count));
    }

    private static string[] ScrubAndFilterLines(string text, string userName, string profile, string machineName, IEnumerable<string> secrets)
    {
        if (text.Length == 0) return [];
        var lines = Scrub(text, userName, profile, machineName, secrets).Split('\n');
        for (var i = 0; i < lines.Length; i++)
            if (PersonalPatterns.Any(p => p.IsMatch(lines[i]))) lines[i] = "<removed>";
        return lines;
    }

    private static string JoinCompleteTailWithin(string[] lines, int count, int maxChars)
    {
        if (count == 0 || maxChars <= 0) return "";
        var total = 0;
        var first = count;
        for (var i = count - 1; i >= 0; i--)
        {
            var add = lines[i].Length + (first < count ? 1 : 0);
            if (total + add > maxChars) break;
            total += add;
            first = i;
        }
        return first < count ? string.Join('\n', lines[first..count]) : "";
    }

    private static string JoinTailWithin(string[] lines, int maxChars)
    {
        if (lines.Length == 0 || maxChars <= 0) return "";
        var complete = JoinCompleteTailWithin(lines, lines.Length, maxChars);
        if (complete.Length > 0 || lines[^1].Length == 0) return complete;
        // Single newest line alone exceeds maxChars: trim it safely to fit the cap.
        var trimmed = lines[^1][..maxChars];
        return PersonalPatterns.Any(p => p.IsMatch(trimmed)) ? "<removed>" : trimmed;
    }

    private static string JoinHeadWithin(string[] lines, int maxChars)
    {
        if (lines.Length == 0 || maxChars <= 0) return "";
        var total = 0;
        var count = 0;
        for (var i = 0; i < lines.Length; i++)
        {
            var add = lines[i].Length + (count > 0 ? 1 : 0);
            if (total + add > maxChars) break;
            total += add;
            count++;
        }
        if (count > 0) return string.Join('\n', lines[..count]);
        var trimmed = lines[0][..maxChars];
        return PersonalPatterns.Any(p => p.IsMatch(trimmed)) ? "<removed>" : trimmed;
    }

    /// <summary>The personal parts out of a report's text: addresses and the secrets, paths, hosts and machine names, addresses, emails, ids.</summary>
    internal static string Scrub(string text, string userName, string profile, string machineName, IEnumerable<string> secrets)
    {
        try
        {
            return ScrubCore(text, userName, profile, machineName, secrets);
        }
        catch (Exception ex) when (ex is RegexMatchTimeoutException or ArgumentException)
        {
            return "<redacted: scrub fallback>";
        }
    }

    private static string ScrubCore(string text, string userName, string profile, string machineName, IEnumerable<string> secrets)
    {
        if (text.Length > MaxScrubInput) text = TailWindow(text, MaxScrubInput);
        // Control characters but tab and newline are refused by the service: take them out first, so a report never fails on one.
        text = ControlChar().Replace(text.Replace("\r", ""), "");
        foreach (var secret in Expand(secrets))
            text = Regex.Replace(text, Regex.Escape(secret), "<hidden>", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, RegexTimeout);
        text = ReplaceUser(AppLog.Clean(text), userName, profile);
        text = DottedToken().Replace(text, m => IsTokenWordChar(text, m.Index - 1) || IsTokenWordChar(text, m.Index + m.Length) ? m.Value : "<token>");
        text = Url().Replace(text, "<url>");
        text = SharePath().Replace(text, "<path>");
        text = WindowsPath().Replace(text, "<path>");
        text = UnixHome().Replace(text, m => m.Index > 0 && char.IsAsciiLetterOrDigit(text[m.Index - 1]) ? m.Value : "<path>");
        text = Email().Replace(text, "<email>");
        text = GuidId().Replace(text, "<id>");
        text = IpAddress().Replace(text, "<address>");
        text = HostName().Replace(text, "<host>");
        if (machineName.Length >= 3)
            text = ReplaceWholeToken(text, machineName, "<host>", dashIsWordChar: true);
        return LongNumber().Replace(text, "<id>");
    }

    private static bool IsTokenWordChar(string text, int index)
    {
        if ((uint)index >= (uint)text.Length) return false;
        var ch = text[index];
        return char.IsAsciiLetterOrDigit(ch) || ch is '_' or '-';
    }

    internal static string ReplaceWholeToken(string text, string token, string replacement, bool dashIsWordChar)
    {
        if (text.Length == 0 || token.Length == 0) return text;
        var idx = text.IndexOf(token, 0, StringComparison.OrdinalIgnoreCase);
        if (idx < 0) return text;
        var sb = new StringBuilder(text.Length);
        var pos = 0;
        while (idx >= 0)
        {
            var end = idx + token.Length;
            var leftOk = idx == 0 || !IsWordChar(text[idx - 1], dashIsWordChar);
            var rightOk = end == text.Length || !IsWordChar(text[end], dashIsWordChar);
            if (leftOk && rightOk)
            {
                sb.Append(text, pos, idx - pos);
                sb.Append(replacement);
                pos = end;
                idx = text.IndexOf(token, pos, StringComparison.OrdinalIgnoreCase);
            }
            else
            {
                idx = text.IndexOf(token, idx + 1, StringComparison.OrdinalIgnoreCase);
            }
        }
        if (pos == 0) return text;
        sb.Append(text, pos, text.Length - pos);
        return sb.ToString();
    }

    private static bool IsWordChar(char ch, bool dashIsWordChar) =>
        char.IsAsciiLetterOrDigit(ch) || (dashIsWordChar && ch == '-');

    private static string ReplaceUser(string text, string userName, string profile)
    {
        if (profile.Length > 3) text = text.Replace(profile, "%USERPROFILE%", StringComparison.OrdinalIgnoreCase);
        if (userName.Length >= 3) text = ReplaceWholeToken(text, userName, "<user>", dashIsWordChar: false);
        return text;
    }

    /// <summary>Whether the service would take this report: the same shapes and the same personal-data refusals.</summary>
    internal static bool Acceptable(Payload p) =>
        p.App == AppName && VersionShape().IsMatch(p.Version) && OsBuildShape().IsMatch(p.OsBuild)
        && ErrorTypeShape().IsMatch(p.ErrorType) && p.Excerpt.Length <= MaxExcerpt
        && !ControlChar().IsMatch(p.Excerpt)
        && !PersonalPatterns.Any(x => x.IsMatch(p.Excerpt) || x.IsMatch(p.ErrorType));

    /// <summary>The report as the service takes it, now: <paramref name="headline"/> is its last line.</summary>
    internal static Payload Current(string headline, IEnumerable<string> lines, string? errorType = null)
    {
        var normalizedHeadline = headline.Replace("\r", "");
        var logTail = TailLinesText(lines, MaxExcerpt * 4);
        return BuildCore(normalizedHeadline, logTail, normalizedHeadline, AppInfo.Version, Environment.OSVersion.Version.ToString(),
            Environment.UserName, Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), Environment.MachineName, KnownSecrets(), errorType);
    }

    /// <summary>The JSON a report is posted as: exactly its five fields.</summary>
    public static string ToJson(Payload payload) => new JsonObject
    {
        ["app"] = payload.App,
        ["version"] = payload.Version,
        ["osBuild"] = payload.OsBuild,
        ["errorType"] = payload.ErrorType,
        ["excerpt"] = payload.Excerpt,
    }.ToJsonString(new System.Text.Json.JsonSerializerOptions { WriteIndented = true });

    private static Payload? FromJson(string text)
    {
        try
        {
            var n = JsonNode.Parse(text)?.AsObject();
            if (n is null) return null;
            return new Payload((string?)n["app"] ?? "", (string?)n["version"] ?? "", (string?)n["osBuild"] ?? "", (string?)n["errorType"] ?? "", (string?)n["excerpt"] ?? "");
        }
        catch (Exception e) when (e is System.Text.Json.JsonException or InvalidOperationException or InvalidCastException) { return null; }
    }

    private static bool IsReportLogLine(string line) =>
        line.StartsWith("report: ", StringComparison.Ordinal) || line.Contains(" report: ", StringComparison.Ordinal);

    /// <summary>The signature for the once-a-day rule: the error type and its line's words, without times, numbers or brackets. Kept here; never sent.</summary>
    internal static string Signature(Payload p)
    {
        var candidates = p.Excerpt
            .Split('\n')
            .Where(l => !string.IsNullOrWhiteSpace(l) && !IsReportLogLine(l))
            .ToArray();
        var target = candidates.LastOrDefault(l => l.Contains(p.ErrorType, StringComparison.Ordinal))
            ?? candidates.LastOrDefault()
            ?? "";
        var norm = SignatureNoise().Replace(target, "").Trim();
        return p.ErrorType + "-" + Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(norm)))[..12];
    }

    internal static string PendingDir(string folder) => Path.Combine(folder, "reports");

    private static string StatePath(string folder) => Path.Combine(folder, "reports-state.json");

    private static void WriteAtomic(string path, string content) => AtomicFile.WriteAllText(path, content);

    private static void TryDelete(string path)
    {
        try { if (File.Exists(path)) File.Delete(path); }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }

    /// <summary>
    /// Keeps one report for the next start (<paramref name="sendNow"/> false: a crash, which ends the process), or sends it
    /// in the background straight away (a freeze or a playback error). The same signature is kept once a run.
    /// </summary>
    internal static void Keep(string? errorType, string headline, IEnumerable<string> lines, string folder, bool sendNow = false)
    {
        try
        {
            var payload = Current(headline, lines, errorType);
            if (!Acceptable(payload))
            {
                AppLog.Shared.Write("report: not kept (it didn't pass the check)");
                return;
            }
            var signature = Signature(payload);
            lock (Gate) { if (!KeptThisRun.Add(signature)) return; }
            var dir = PendingDir(folder);
            Directory.CreateDirectory(dir);
            if (Directory.GetFiles(dir, "*.json").Length >= MaxPending) return;
            WriteAtomic(Path.Combine(dir, Guid.NewGuid().ToString("N") + ".json"), ToJson(payload));
            AppLog.Shared.Write($"report: {payload.ErrorType} kept for sending");
            if (sendNow && !SendingOff) _ = Task.Run(() => SendPendingAsync(folder, DateTime.UtcNow));
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }

    /// <summary>
    /// Test copies only: EXO_CINEMA_NO_REPORT_SEND=1 keeps every report on disk and sends none (a freeze's or a start's),
    /// so a live run on a test copy cannot send a stray report to the service.
    /// </summary>
    internal static volatile bool UserAllows;

    internal static bool SendingOff => !UserAllows || !MayLeave(
        HostMode.IsDisposable || AppInfo.OwnData,
        HostMode.TestRun,
        FakeTransport is not null,
        Environment.GetEnvironmentVariable("EXO_CINEMA_NO_REPORT_SEND"),
        Environment.GetEnvironmentVariable("EXO_CINEMA_REPORT_SEND"));

    /// <summary>A test copy (its own data folder, EXO_CINEMA_DATA) sends nothing unless EXO_CINEMA_REPORT_SEND=1 asks for
    /// it: a test's freeze or crash is not a person's, and would count and alert as one. Any copy sends nothing with
    /// EXO_CINEMA_NO_REPORT_SEND=1.</summary>
    internal static bool SendingOffFor(bool testCopy, string? never, string? testSends) => never == "1" || testCopy && testSends != "1";

    internal static bool MayLeave(bool disposable, bool testRun, bool hasFakeTransport, string? never, string? testSends) =>
        (!testRun || hasFakeTransport) && !SendingOffFor(disposable, never, testSends);

    /// <summary>Tests only: a run starts with no signature kept.</summary>
    internal static void ForgetKeptThisRun()
    {
        lock (Gate) KeptThisRun.Clear();
    }

    private sealed class SendState
    {
        public string Day { get; set; } = "";
        public int Count { get; set; }
        public Dictionary<string, string> Sent { get; set; } = [];
        public List<string> History { get; set; } = [];
    }

    internal static Payload Outgoing(Payload payload) => LogsOn ? payload : payload with { Excerpt = "" };

    internal static (IReadOnlyList<string> Pending, IReadOnlyList<string> Sent) WhatsSent(string folder)
    {
        var pending = new List<string>();
        var dir = PendingDir(folder);
        if (Directory.Exists(dir))
            foreach (var file in Directory.GetFiles(dir, "*.json").OrderBy(f => f, StringComparer.Ordinal))
            {
                Payload? payload = null;
                try { payload = FromJson(File.ReadAllText(file)); }
                catch (Exception e) when (e is IOException or UnauthorizedAccessException) { continue; }
                if (payload is not null && Acceptable(payload)) pending.Add(ToJson(Outgoing(payload)));
            }
        return (pending, SavedState(folder)?.History ?? []);
    }

    private static SendState ReadState(string folder, DateTime utcNow)
    {
        var today = utcNow.ToString("yyyy-MM-dd");
        var saved = SavedState(folder);
        // A new day starts the count again, and any signature may be sent once more.
        return saved is null || saved.Day != today ? new SendState { Day = today, History = saved?.History ?? [] } : saved;
    }

    private static SendState? SavedState(string folder)
    {
        try
        {
            if (JsonNode.Parse(File.ReadAllText(StatePath(folder)))?.AsObject() is not { } n) return null;
            var state = new SendState { Day = (string?)n["day"] ?? "", Count = (int?)n["count"] ?? 0 };
            if (n["sent"] is JsonObject sent) foreach (var pair in sent) state.Sent[pair.Key] = (string?)pair.Value ?? "";
            if (n["history"] is JsonArray history) foreach (var line in history) if ((string?)line is { Length: > 0 } text) state.History.Add(text);
            return state;
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or System.Text.Json.JsonException or InvalidOperationException or InvalidCastException) { return null; }
    }

    private static void WriteState(string folder, SendState state)
    {
        try
        {
            Directory.CreateDirectory(folder);
            var n = new JsonObject { ["day"] = state.Day, ["count"] = state.Count };
            var sent = new JsonObject();
            foreach (var pair in state.Sent) sent[pair.Key] = pair.Value;
            n["sent"] = sent;
            var history = new JsonArray();
            foreach (var line in state.History) history.Add(line);
            n["history"] = history;
            WriteAtomic(StatePath(folder), n.ToJsonString());
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }

    private static void TrimHistory(SendState state)
    {
        while (state.History.Count > MaxShown) state.History.RemoveAt(0);
        while (state.History.Count > 1 && state.History.Sum(line => (long)Encoding.UTF8.GetByteCount(line) + 1) > MaxHistoryBytes) state.History.RemoveAt(0);
    }

    private enum PostOutcome
    {
        Accepted,
        PermanentReject,
        TransientFailure,
    }

    /// <summary>
    /// Sends the kept reports, within the day's limits: each signature once a day and <see cref="MaxPerDay"/> in all.
    /// Accepted, invalid, duplicate, and permanently rejected (400/413/415/422) files are deleted; transient failures stay on
    /// disk for retry without counting against the day's quota. Returns how many the service stored.
    /// </summary>
    internal static async Task<int> SendPendingAsync(string folder, DateTime utcNow, CancellationToken ct = default)
    {
        var dir = PendingDir(folder);
        if (SendingOff || !Directory.Exists(dir)) return 0;
        await Sending.WaitAsync(ct).ConfigureAwait(false);
        try
        {
            var state = ReadState(folder, utcNow);
            var stored = 0;
            foreach (var file in Directory.GetFiles(dir, "*.json").OrderBy(f => f, StringComparer.Ordinal))
            {
                // The day's five are sent: the rest stay where they are, for tomorrow (the folder's cap keeps them bounded).
                if (state.Count >= MaxPerDay)
                {
                    AppLog.Shared.Write("report: today's five are sent; the rest wait for tomorrow");
                    break;
                }
                Payload? payload;
                try { payload = FromJson(File.ReadAllText(file)); }
                catch (Exception e) when (e is IOException or UnauthorizedAccessException) { continue; }
                if (payload is null || !Acceptable(payload))
                {
                    TryDelete(file);
                    continue;
                }
                var signature = Signature(payload);
                if (state.Sent.ContainsKey(signature))
                {
                    TryDelete(file);
                    continue;
                }
                var outcome = await PostAsync(payload, ct).ConfigureAwait(false);
                if (outcome == PostOutcome.Accepted)
                {
                    TryDelete(file);
                    state.Count++;
                    state.Sent[signature] = state.Day;
                    state.History.Add(ToJson(Outgoing(payload)));
                    TrimHistory(state);
                    stored++;
                }
                else if (outcome == PostOutcome.PermanentReject)
                {
                    TryDelete(file);
                }
                else if (ct.IsCancellationRequested)
                {
                    break;
                }
            }
            WriteState(folder, state);
            return stored;
        }
        finally
        {
            Sending.Release();
        }
    }

    private static readonly Lazy<HttpClient> SharedHttp = new(() =>
        ExoHttp.Create(Egress.Purpose.Reports, TimeSpan.FromSeconds(15), new SocketsHttpHandler { AllowAutoRedirect = false, AutomaticDecompression = DecompressionMethods.All }));

    private static async Task<PostOutcome> PostAsync(Payload payload, CancellationToken ct)
    {
        payload = Outgoing(payload);
        try
        {
            HttpClient? owned = FakeTransport is { } fake
                ? ExoHttp.Create(Egress.Purpose.Reports, TimeSpan.FromSeconds(15), fake())
                : null;
            using var _ = owned;
            var http = owned ?? SharedHttp.Value;
            using var content = new StringContent(ToJson(payload), Encoding.UTF8, "application/json");
            using var response = await http.PostAsync(Endpoint, content, ct).ConfigureAwait(false);
            if (response.StatusCode == HttpStatusCode.Accepted)
            {
                AppLog.Shared.Write($"report: {payload.ErrorType} stored by the service (202)");
                return PostOutcome.Accepted;
            }
            var code = (int)response.StatusCode;
            AppLog.Shared.Write($"report: the service answered {code}");
            return response.StatusCode is HttpStatusCode.BadRequest or HttpStatusCode.RequestEntityTooLarge
                or HttpStatusCode.UnsupportedMediaType or HttpStatusCode.UnprocessableEntity
                ? PostOutcome.PermanentReject
                : PostOutcome.TransientFailure;
        }
        catch (Exception e) when (e is not OutOfMemoryException)
        {
            AppLog.Shared.Write($"report: not sent ({e.GetType().Name})");
            return PostOutcome.TransientFailure;
        }
    }

    /// <summary>"10.0.26300.0" as the service takes it: the first four parts, digits only.</summary>
    private static string OsBuild(string windows)
    {
        var parts = windows.Split('.').Where(part => part.Length > 0 && part.All(char.IsAsciiDigit)).Take(4).ToArray();
        return parts.Length >= 2 ? string.Join('.', parts) : "0.0";
    }
}
