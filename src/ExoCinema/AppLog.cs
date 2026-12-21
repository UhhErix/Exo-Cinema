using System.Net;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
namespace ExoCinema;

/// <summary>
/// Timings, mpv's warnings and what fails quietly, kept for the page and written to %LOCALAPPDATA%\ExoCinema\app.log.
/// Each run starts a new app.log; the run before is kept as app.prev.log. Each file stops at 512 KB (the newest lines
/// stay). One log is shared by the whole app (<see cref="Shared"/>), so the network, sync and the player write to it too.
/// </summary>
internal sealed partial class AppLog
{
    public const long DefaultMaxBytes = 512 * 1024;
    public const int DefaultMaxLines = 4000;
    private static readonly TimeSpan RegexTimeout = TimeSpan.FromSeconds(2);

    /// <summary>A media file's name: the text before its extension, up to a quote, a bracket-free path or a line break. Not a "*", so an address keeps its kind.</summary>
    public const string MediaFilePattern = @"[^\\/\r\n""'<>|*]+?\.(?:mkv|mp4|m4v|avi|mov|wmv|webm|mpg|mpeg|ts|m2ts|iso|srt|ass|ssa|vtt|sub|idx)\b";

    [GeneratedRegex(MediaFilePattern, RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex MediaFile();

    [GeneratedRegex(@"(%USERPROFILE%|\b[A-Za-z]:|\\\\[^\\\s""'<>|]+)\\[^\r\n""'<>|*]*", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex LocalPath();

    private static readonly object SharedGate = new();
    private static AppLog? s_shared;

    private readonly List<string> _lines = [];
    private readonly string _path;
    private readonly long _maxBytes;
    private readonly int _maxLines;
    private long _bytes;
    private int _flushedCount;
    private bool _dirReady;
    private bool _fileStarted;

    public Dictionary<string, double> Marks { get; } = [];

    public Dictionary<string, double> MarksSnapshot()
    {
        lock (_lines) return new Dictionary<string, double>(Marks);
    }

    /// <summary>The app's one log. The first use of this run starts app.log afresh (the last run's becomes app.prev.log).</summary>
    internal static AppLog Shared
    {
        get
        {
            lock (SharedGate)
            {
                if (s_shared is null)
                {
                    var path = Path.Combine(AppInfo.Data, "app.log");
                    RotatePrevious(path);
                    s_shared = new AppLog(path);
                }
                return s_shared;
            }
        }
        set { lock (SharedGate) s_shared = value; }
    }

    /// <summary>A log at <paramref name="path"/>. The caps are for tests; the app uses the defaults.</summary>
    internal AppLog(string path, long maxBytes = DefaultMaxBytes, int maxLines = DefaultMaxLines)
    {
        _path = path;
        _maxBytes = maxBytes;
        _maxLines = maxLines;
    }

    /// <summary>This run starts app.log afresh: the file the last run left becomes app.prev.log (replacing the one before it).</summary>
    internal static void RotatePrevious(string path)
    {
        try
        {
            if (File.Exists(path)) File.Move(path, PreviousPath(path), overwrite: true);
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }

    internal static string PreviousPath(string path) =>
        Path.Combine(Path.GetDirectoryName(path)!, Path.GetFileNameWithoutExtension(path) + ".prev.log");

    /// <summary>The first line to keep of <paramref name="lines"/> so the rest fit both caps: the newest lines win.</summary>
    internal static int FirstKept(IReadOnlyList<string> lines, long maxBytes, int maxLines)
    {
        long bytes = 0;
        var first = lines.Count;
        while (first > 0 && lines.Count - first < maxLines)
        {
            bytes += Encoding.UTF8.GetByteCount(lines[first - 1]) + 2;
            if (bytes > maxBytes) break;
            first--;
        }
        return first;
    }

    /// <summary>What a failure is, in a word, for the log and a report: an HTTP status, no answer, a timeout, bad data. Never its message.</summary>
    internal static string Kind(Exception e) => e switch
    {
        HttpRequestException { StatusCode: { } code } => $"HTTP {(int)code}",
        HttpRequestException => "no answer",
        TaskCanceledException => "timed out",
        JsonException => "not JSON",
        InvalidDataException => "bad data",
        _ => e.GetType().Name,
    };

    /// <summary>A failure's types and stack, for crash.log and a report: never its messages, which can carry a title, an address or a path.</summary>
    internal static string Trace(Exception? e)
    {
        var text = new StringBuilder();
        for (var x = e; x is not null; x = x.InnerException)
            text.Append(x.GetType().FullName).Append('\n').Append(x.StackTrace).Append('\n');
        return text.ToString().TrimEnd();
    }

    /// <summary>Blanks this server's host in every line from now on.</summary>
    public void Hide(string? address)
    {
        if (string.IsNullOrWhiteSpace(address)) return;
        if (!address.Contains("://")) address = "http://" + address.Trim();
        if (!Uri.TryCreate(address, UriKind.Absolute, out var uri) || uri.Host.Length == 0) return;
        var pattern = $@"(?<![\w.-]){Regex.Escape(uri.Host)}(?![\w-])";
        lock (_lines)
            if (!_hidden.Exists(r => r.ToString() == pattern)) _hidden.Add(new Regex(pattern, RegexOptions.IgnoreCase | RegexOptions.CultureInvariant, RegexTimeout));
    }

    /// <summary>Blanks this exact text (a sign-in's token) in every line from now on.</summary>
    public void HideText(string? text)
    {
        if (string.IsNullOrWhiteSpace(text)) return;
        var pattern = Regex.Escape(text);
        lock (_lines)
            if (!_hidden.Exists(r => r.ToString() == pattern)) _hidden.Add(new Regex(pattern, RegexOptions.IgnoreCase | RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, RegexTimeout));
    }

    internal void Forget()
    {
        lock (_lines)
        {
            _lines.Clear();
            Marks.Clear();
            _bytes = 0;
            _flushedCount = 0;
            _fileStarted = false;
            _dirReady = false;
        }
    }

    internal static void ForgetShared()
    {
        lock (SharedGate) s_shared?.Forget();
    }

    public void Mark(string what, double ms)
    {
        var line = $"{DateTime.Now:HH:mm:ss.fff} {what} {ms:0.0} ms";
        lock (_lines)
        {
            Marks[what] = Math.Round(ms, 1);
            AppendLineLocked(line);
        }
    }

    public void Write(string text)
    {
        var cleaned = Clean(text);
        var stamp = $"{DateTime.Now:HH:mm:ss.fff} ";
        lock (_lines)
        {
            foreach (var host in _hidden) cleaned = host.Replace(cleaned, "…");
            AppendLineLocked(stamp + cleaned);
        }
    }

    // The log gets attached to public issues, so nothing personal goes in it: every web address keeps only its scheme
    // and its kind of file (https://…/*.mkv), which drops the server, its access token, a file's link and the
    // title; the server in use is blanked wherever else it's named (a "host not found" error); a media
    // file's name is blanked; and the Windows user's folder reads %USERPROFILE%.
    private readonly List<Regex> _hidden = [];

    [GeneratedRegex(@"\b[a-zA-Z][a-zA-Z0-9+.-]*://[^\s""'<>]+", RegexOptions.CultureInvariant | RegexOptions.NonBacktracking, 2000)]
    private static partial Regex Address();

    private static readonly string Profile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);

    /// <summary>The addresses, media file names, local paths and the user's folder taken out, for app.log, crash.log and reports alike.</summary>
    internal static string Clean(string text)
    {
        text = Address().Replace(text, m =>
        {
            var at = m.Value.IndexOf("://", StringComparison.Ordinal);
            var path = m.Value[(at + 3)..].Split('?', '#')[0];
            var name = path.Contains('/') ? path[(path.LastIndexOf('/') + 1)..] : "";
            var dot = name.LastIndexOf('.');
            var kind = dot > 0 && name.Length - dot is > 1 and <= 6 && name[(dot + 1)..].All(char.IsAsciiLetterOrDigit) ? $"/*{name[dot..]}" : "";
            return $"{m.Value[..at]}://…{kind}";
        });
        text = MediaFile().Replace(text, "<file>");
        text = Profile.Length > 0 ? text.Replace(Profile, "%USERPROFILE%", StringComparison.OrdinalIgnoreCase) : text;
        // A folder can carry a title too ("D:\Films\Quantum Night (2010)\"), so a path keeps only its drive, its user folder or its server.
        return LocalPath().Replace(text, m => m.Groups[1].Value + "\\…");
    }

    /// <summary>The last lines, as written (already cleaned), for Copy logs and reports.</summary>
    public string Tail(int count)
    {
        lock (_lines) return string.Join(Environment.NewLine, _lines.Skip(Math.Max(0, _lines.Count - count)));
    }

    public void Flush()
    {
        lock (_lines)
        {
            try
            {
                EnsureDirLocked();
                CompactAndWriteAtomicLocked(hysteresis: false);
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException)
            {
                if (e is DirectoryNotFoundException) ResetMissingDirLocked();
            }
        }
    }

    private void AppendLineLocked(string entry)
    {
        _lines.Add(entry);
        _bytes += Encoding.UTF8.GetByteCount(entry) + 2;
        try
        {
            EnsureDirLocked();
            if (_lines.Count > _maxLines || _bytes > _maxBytes)
            {
                CompactAndWriteAtomicLocked(hysteresis: true);
            }
            else if (_flushedCount < _lines.Count)
            {
                if (!_fileStarted)
                {
                    WriteAtomicLocked();
                }
                else
                {
                    File.AppendAllLines(_path, _lines.Skip(_flushedCount));
                    _flushedCount = _lines.Count;
                }
            }
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException)
        {
            if (e is DirectoryNotFoundException) ResetMissingDirLocked();
        }
    }

    private void ResetMissingDirLocked()
    {
        _dirReady = false;
        _fileStarted = false;
        _flushedCount = 0;
    }

    private void EnsureDirLocked()
    {
        if (_dirReady) return;
        var dir = Path.GetDirectoryName(_path);
        if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
        _dirReady = true;
    }

    private void CompactAndWriteAtomicLocked(bool hysteresis)
    {
        var first = hysteresis ? CompactIndexLocked() : FirstKept(_lines, _maxBytes, _maxLines);
        if (first > 0)
        {
            _lines.RemoveRange(0, first);
            _bytes = SumBytes(_lines);
            _fileStarted = false;
            _flushedCount = 0;
        }
        WriteAtomicLocked();
    }

    private int CompactIndexLocked()
    {
        // Trim down to ~75% of caps so a long session does not compact and rewrite on every subsequent log line.
        var keepBytes = _maxBytes * 3 / 4;
        var keepLines = Math.Max(1, _maxLines * 3 / 4);
        var first = FirstKept(_lines, keepBytes, keepLines);
        return first == _lines.Count ? FirstKept(_lines, _maxBytes, _maxLines) : first;
    }

    private static long SumBytes(List<string> lines)
    {
        long total = 0;
        foreach (var line in lines) total += Encoding.UTF8.GetByteCount(line) + 2;
        return total;
    }

    private static readonly UTF8Encoding Utf8NoBom = new(encoderShouldEmitUTF8Identifier: false);

    private void WriteAtomicLocked()
    {
        AtomicFile.Write(_path, stream =>
        {
            using var writer = new StreamWriter(stream, Utf8NoBom, bufferSize: 4096, leaveOpen: true);
            foreach (var line in _lines) writer.WriteLine(line);
            writer.Flush();
        });
        _fileStarted = true;
        _flushedCount = _lines.Count;
    }
}
