using System.Diagnostics;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.RegularExpressions;
using ExoCinema.Mpv;

namespace ExoCinema.Tests;

/// <summary>
/// The film reader (Mpv/PlayStream.cs) against a host on this PC that goes quiet in the middle of a file, as a stream
/// host does when its link stalls. Found on 2026-11-12 in a real run: the read waited on the socket for good, so mpv's
/// stop never returned and the window froze (at Stop, at the next file, at closing). A read now ends when it is
/// cancelled, and a host that sends nothing is asked again from where it stopped.
/// </summary>
[Collection("Shared log")]
public sealed partial class PlayStreamTests : IDisposable
{
    // Bigger than what .NET would read off to keep a connection (1 MB): what is left of a film always is, so an answer
    // closed under a read lets go at once, as it does in a film.
    private const int FileSize = 3_000_000, FirstPart = 4_000;
    private readonly QuietHost _host = new();
    private readonly int _stallBefore = PlayStream.StallMs;

    public void Dispose()
    {
        PlayStream.StallMs = _stallBefore;
        _host.Dispose();
    }

    [Fact]
    public async Task A_read_waiting_on_a_quiet_host_ends_when_it_is_cancelled()
    {
        using var stream = PlayStream.OpenForTest(_host.Url)!;
        Assert.NotNull(stream);
        var buffer = new byte[FirstPart];
        var read = 0;
        while (read < FirstPart) read += Positive(stream.ReadForTest(buffer.AsSpan(0, FirstPart - read)));

        // The host sends nothing more. The next read waits, as mpv's stream thread does.
        var ct = TestContext.Current.CancellationToken;
        var waiting = Task.Run(() => stream.ReadForTest(new byte[4096]), ct);
        await Task.Delay(600, ct);
        Assert.False(waiting.IsCompleted, "the host was meant to be quiet");
        var cancelled = Stopwatch.StartNew();
        stream.CancelForTest();
        var result = await waiting.WaitAsync(TimeSpan.FromSeconds(3), ct);
        Assert.Equal(-1, result);
        Assert.True(cancelled.ElapsedMilliseconds < 1000, $"the read took {cancelled.ElapsedMilliseconds} ms to end");
        // And every read after it ends at once.
        Assert.Equal(-1, stream.ReadForTest(new byte[16]));
    }

    [Fact]
    public void Http_refusal_logs_the_status_code_without_any_address_or_token()
    {
        using var host = new StubHost(HttpStatusCode.NotFound);
        var said = new List<string>();
        const string token = "Bearer test-secret-token-value";
        var path = PlayStream.Register(host.Url, token, line => { lock (said) said.Add(line); });
        try
        {
            var rc = OpenPath(path);
            Assert.Equal(-13, rc);
        }
        finally
        {
            PlayStream.Unregister(path);
        }

        lock (said)
        {
            Assert.Contains("stream: host answered HTTP 404", said);
            Assert.All(said, line =>
            {
                Assert.DoesNotContain("127.0.0.1", line);
                Assert.DoesNotContain("film.mkv", line);
                Assert.DoesNotContain(token, line);
                Assert.DoesNotContain("://", line);
            });
        }
    }

    [Fact]
    public async Task Unregister_cancels_an_in_flight_open_immediately()
    {
        using var host = new StubHost(hangHeaders: true);
        var ct = TestContext.Current.CancellationToken;
        var path = PlayStream.Register(host.Url, null, null);
        var opening = Task.Run(() => OpenPath(path), ct);
        await host.RequestArrived.Task.WaitAsync(TimeSpan.FromSeconds(5), ct);
        Assert.False(opening.IsCompleted);

        var sw = Stopwatch.StartNew();
        PlayStream.Unregister(path);
        var rc = await opening.WaitAsync(TimeSpan.FromSeconds(2), ct);

        Assert.Equal(-13, rc);
        Assert.True(sw.ElapsedMilliseconds < 2000, $"Open took {sw.ElapsedMilliseconds} ms to cancel after Unregister");

        // Unregistering before Open runs also fails immediately without contacting the host.
        var skipped = PlayStream.Register(host.Url, null, null);
        PlayStream.Unregister(skipped);
        Assert.Equal(-13, OpenPath(skipped));
    }

    [Fact]
    public async Task CancelAllOpening_cancels_an_in_flight_open_immediately()
    {
        using var host = new StubHost(hangHeaders: true);
        var ct = TestContext.Current.CancellationToken;
        var path = PlayStream.Register(host.Url, null, null);
        var opening = Task.Run(() => OpenPath(path), ct);
        await host.RequestArrived.Task.WaitAsync(TimeSpan.FromSeconds(5), ct);
        Assert.False(opening.IsCompleted);

        var sw = Stopwatch.StartNew();
        PlayStream.CancelAllOpening();
        var rc = await opening.WaitAsync(TimeSpan.FromSeconds(2), ct);

        Assert.Equal(-13, rc);
        Assert.True(sw.ElapsedMilliseconds < 2000, $"Open took {sw.ElapsedMilliseconds} ms to cancel after CancelAllOpening");
    }

    [Fact]
    public void Double_dispose_and_cancel_after_dispose_do_not_throw()
    {
        var stream = PlayStream.OpenForTest(_host.Url)!;
        Assert.NotNull(stream);
        stream.Dispose();
        stream.Dispose();
        stream.CancelForTest();
    }

    private static unsafe int OpenPath(string path)
    {
        MpvNative.StreamCbInfo info = default;
        return PlayStream.OpenStream(path, &info);
    }

    [Fact]
    public void A_host_that_goes_quiet_is_asked_again_from_where_it_stopped()
    {
        PlayStream.StallMs = 400;
        var said = new List<string>();
        using var stream = PlayStream.OpenForTest(_host.Url, line => { lock (said) said.Add(line); })!;
        Assert.NotNull(stream);
        var all = new byte[FileSize];
        var read = 0;
        var started = Stopwatch.StartNew();
        while (read < FileSize)
        {
            var got = stream.ReadForTest(all.AsSpan(read, Math.Min(65536, FileSize - read)));
            Assert.True(got > 0, $"the read gave up at {read} with {got}");
            read += got;
            Assert.True(started.ElapsedMilliseconds < 15_000, "the file never came");
        }
        // Every byte is the file's own, in order, across the second request.
        for (var i = 0; i < FileSize; i++) Assert.True(all[i] == (byte)(i % 251), $"byte {i} is wrong");
        Assert.Equal([0, FirstPart], _host.AskedFrom);
        lock (said) Assert.Contains(said, l => l.StartsWith("stream: nothing came for 0.4 s", StringComparison.Ordinal));
    }

    [Fact]
    public async Task A_fetch_waiting_on_a_quiet_host_ends_after_the_stall_timeout()
    {
        PlayStream.StallMs = 400;
        using var host = new QuietBodyHost();
        using var stream = PlayStream.OpenForTest(host.Url)!;
        Assert.NotNull(stream);
        var ct = TestContext.Current.CancellationToken;
        var started = Stopwatch.StartNew();
        Exception? error = null;
        try
        {
            await stream.FetchForTest(4100, 4900, ct).WaitAsync(TimeSpan.FromSeconds(5), ct);
        }
        catch (Exception e) when (e is OperationCanceledException or HttpRequestException or IOException or ObjectDisposedException)
        {
            error = e;
        }
        Assert.NotNull(error);
        Assert.True(started.ElapsedMilliseconds >= 200, $"the fetch ended after {started.ElapsedMilliseconds} ms, before the stall timeout");
        Assert.True(started.ElapsedMilliseconds < 5000, $"the fetch took {started.ElapsedMilliseconds} ms to end");
    }

    [Fact]
    public async Task A_fetch_from_a_host_that_trickles_bytes_is_not_cut_at_the_stall_timeout()
    {
        PlayStream.StallMs = 400;
        using var host = new TrickleBodyHost();
        using var stream = PlayStream.OpenForTest(host.Url)!;
        Assert.NotNull(stream);
        var ct = TestContext.Current.CancellationToken;
        var started = Stopwatch.StartNew();
        var fetched = await stream.FetchForTest(4100, 800, ct).WaitAsync(TimeSpan.FromSeconds(10), ct);
        Assert.True(fetched is { Length: 800 }, $"the fetch from a trickling host held {fetched?.Length.ToString() ?? "nothing"} of 800 bytes, so it was cut at the stall timeout instead of only a wait without a byte");
        Assert.True(started.ElapsedMilliseconds > PlayStream.StallMs, $"the fetch finished after {started.ElapsedMilliseconds} ms, at or under the stall timeout, so it never proved a longer fetch survives");
        for (var i = 0; i < fetched!.Length; i++) Assert.True(fetched[i] == (byte)((4100 + i) % 251), $"byte {i} is wrong");
    }

    [Fact]
    public async Task A_seek_ahead_fetch_waiting_on_a_quiet_host_ends_after_the_stall_timeout()
    {
        PlayStream.StallMs = 400;
        using var host = new QuietBodyHost();
        using var stream = PlayStream.OpenForTest(host.Url)!;
        Assert.NotNull(stream);
        stream.SetIndexForTest(TestIndex());
        var ct = TestContext.Current.CancellationToken;
        var started = Stopwatch.StartNew();
        stream.PrefetchForTest(3.5);
        var (over, got) = stream.AheadForTest();
        while (!over && started.ElapsedMilliseconds < 5000)
        {
            await Task.Delay(50, ct);
            (over, got) = stream.AheadForTest();
        }
        Assert.True(over, $"the seek ahead fetch never ended (got {got})");
        Assert.True(got is > 0 and < 4900, $"the seek ahead fetch held {got} bytes when it ended");
        Assert.True(started.ElapsedMilliseconds >= 200, $"the fetch ended after {started.ElapsedMilliseconds} ms, before the stall timeout");
    }

    private static MkvIndex TestIndex()
    {
        var cues = El(0x1C53BB6B, CueEl(0, 100), CueEl(2000, 4100), CueEl(4000, 9000), CueEl(6000, 15000));
        var index = MkvIndex.ReadCues(cues, segmentStart: 0, scale: 1_000_000);
        Assert.NotNull(index);
        return index;
    }

    private static byte[] El(uint id, params byte[][] parts)
    {
        var body = parts.SelectMany(p => p).ToArray();
        var idBytes = BitConverter.GetBytes(id).Reverse().SkipWhile(b => b == 0).ToArray();
        var size = new byte[8];
        size[0] = 0x01;
        for (var i = 0; i < 7; i++) size[7 - i] = (byte)((long)body.Length >> (8 * i));
        return [.. idBytes, .. size, .. body];
    }

    private static byte[] UintEl(uint id, ulong value)
    {
        var bytes = BitConverter.GetBytes(value).Reverse().SkipWhile(b => b == 0).DefaultIfEmpty((byte)0).ToArray();
        return El(id, bytes);
    }

    private static byte[] CueEl(ulong timeMs, ulong cluster) =>
        El(0xBB, UintEl(0xB3, timeMs), El(0xB7, UintEl(0xF7, 1), UintEl(0xF1, cluster)));

    private static int Positive(int got)
    {
        Assert.True(got > 0, $"read gave {got}");
        return got;
    }

    /// <summary>Serves one file by byte range. The first request gets <see cref="FirstPart"/> bytes and then silence, the
    /// connection left open; a later request gets everything from where it asks.</summary>
    private sealed partial class QuietHost : IDisposable
    {
        private readonly TcpListener _listener = new(IPAddress.Loopback, 0);
        private readonly List<TcpClient> _held = [];
        public string Url { get; }
        public List<long> AskedFrom { get; } = [];

        public QuietHost()
        {
            _listener.Start();
            Url = $"http://127.0.0.1:{((IPEndPoint)_listener.LocalEndpoint).Port}/film.mkv";
            _ = Task.Run(ServeAsync);
        }

        private async Task ServeAsync()
        {
            for (var n = 0; ; n++)
            {
                TcpClient client;
                try { client = await _listener.AcceptTcpClientAsync(); }
                catch (Exception e) when (e is SocketException or ObjectDisposedException) { return; }
                lock (_held) _held.Add(client);
                _ = AnswerAsync(client, first: n == 0);
            }
        }

        private async Task AnswerAsync(TcpClient client, bool first)
        {
            try
            {
                var io = client.GetStream();
                var request = new StringBuilder();
                var one = new byte[1];
                while (!request.ToString().EndsWith("\r\n\r\n", StringComparison.Ordinal))
                    if (await io.ReadAsync(one) == 0) return;
                    else request.Append((char)one[0]);
                var from = long.Parse(Range().Match(request.ToString()).Groups[1].Value);
                lock (AskedFrom) AskedFrom.Add(from);
                var head = $"HTTP/1.1 206 Partial Content\r\nContent-Type: video/x-matroska\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {from}-{FileSize - 1}/{FileSize}\r\nContent-Length: {FileSize - from}\r\n\r\n";
                await io.WriteAsync(Encoding.ASCII.GetBytes(head));
                var until = first ? from + FirstPart : FileSize;
                var body = new byte[until - from];
                for (var i = 0; i < body.Length; i++) body[i] = (byte)((from + i) % 251);
                await io.WriteAsync(body);
                await io.FlushAsync();
                // The first connection now says nothing and stays open.
                if (!first) client.Close();
            }
            catch (Exception e) when (e is IOException or SocketException or ObjectDisposedException) { }
        }

        public void Dispose()
        {
            _listener.Stop();
            lock (_held) foreach (var c in _held) c.Dispose();
        }

        [GeneratedRegex(@"Range: bytes=(\d+)-", RegexOptions.IgnoreCase)]
        private static partial Regex Range();
    }

    private sealed partial class QuietBodyHost : IDisposable
    {
        private const int Total = 100_000, PartialBytes = 1_000;
        private readonly TcpListener _listener = new(IPAddress.Loopback, 0);
        private readonly List<TcpClient> _held = [];
        public string Url { get; }

        public QuietBodyHost()
        {
            _listener.Start();
            Url = $"http://127.0.0.1:{((IPEndPoint)_listener.LocalEndpoint).Port}/film.mkv";
            _ = Task.Run(ServeAsync);
        }

        private async Task ServeAsync()
        {
            while (true)
            {
                TcpClient client;
                try { client = await _listener.AcceptTcpClientAsync(); }
                catch (Exception e) when (e is SocketException or ObjectDisposedException) { return; }
                lock (_held) _held.Add(client);
                _ = AnswerAsync(client);
            }
        }

        private async Task AnswerAsync(TcpClient client)
        {
            try
            {
                var io = client.GetStream();
                var request = new StringBuilder();
                var one = new byte[1];
                while (!request.ToString().EndsWith("\r\n\r\n", StringComparison.Ordinal))
                    if (await io.ReadAsync(one) == 0) return;
                    else request.Append((char)one[0]);
                var from = long.Parse(Range().Match(request.ToString()).Groups[1].Value);
                var head = $"HTTP/1.1 206 Partial Content\r\nContent-Type: video/x-matroska\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {from}-{Total - 1}/{Total}\r\nContent-Length: {Total - from}\r\n\r\n";
                await io.WriteAsync(Encoding.ASCII.GetBytes(head));
                var body = new byte[PartialBytes];
                for (var i = 0; i < body.Length; i++) body[i] = (byte)((from + i) % 251);
                await io.WriteAsync(body);
                await io.FlushAsync();
            }
            catch (Exception e) when (e is IOException or SocketException or ObjectDisposedException) { }
        }

        public void Dispose()
        {
            _listener.Stop();
            lock (_held) foreach (var c in _held) c.Dispose();
        }

        [GeneratedRegex(@"Range: bytes=(\d+)-", RegexOptions.IgnoreCase)]
        private static partial Regex Range();
    }

    private sealed partial class TrickleBodyHost : IDisposable
    {
        private const int Total = 100_000, ChunkBytes = 100, ChunkDelayMs = 150;
        private readonly TcpListener _listener = new(IPAddress.Loopback, 0);
        private readonly List<TcpClient> _held = [];
        public string Url { get; }

        public TrickleBodyHost()
        {
            _listener.Start();
            Url = $"http://127.0.0.1:{((IPEndPoint)_listener.LocalEndpoint).Port}/film.mkv";
            _ = Task.Run(ServeAsync);
        }

        private async Task ServeAsync()
        {
            while (true)
            {
                TcpClient client;
                try { client = await _listener.AcceptTcpClientAsync(); }
                catch (Exception e) when (e is SocketException or ObjectDisposedException) { return; }
                lock (_held) _held.Add(client);
                _ = AnswerAsync(client);
            }
        }

        private async Task AnswerAsync(TcpClient client)
        {
            try
            {
                var io = client.GetStream();
                var request = new StringBuilder();
                var one = new byte[1];
                while (!request.ToString().EndsWith("\r\n\r\n", StringComparison.Ordinal))
                    if (await io.ReadAsync(one) == 0) return;
                    else request.Append((char)one[0]);
                var from = long.Parse(Range().Match(request.ToString()).Groups[1].Value);
                var head = $"HTTP/1.1 206 Partial Content\r\nContent-Type: video/x-matroska\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {from}-{Total - 1}/{Total}\r\nContent-Length: {Total - from}\r\n\r\n";
                await io.WriteAsync(Encoding.ASCII.GetBytes(head));
                var sent = 0;
                while (sent < Total - from)
                {
                    var chunk = new byte[(int)Math.Min(ChunkBytes, Total - from - sent)];
                    for (var i = 0; i < chunk.Length; i++) chunk[i] = (byte)((from + sent + i) % 251);
                    await io.WriteAsync(chunk);
                    await io.FlushAsync();
                    sent += chunk.Length;
                    await Task.Delay(ChunkDelayMs);
                }
            }
            catch (Exception e) when (e is IOException or SocketException or ObjectDisposedException) { }
        }

        public void Dispose()
        {
            _listener.Stop();
            lock (_held) foreach (var c in _held) c.Dispose();
        }

        [GeneratedRegex(@"Range: bytes=(\d+)-", RegexOptions.IgnoreCase)]
        private static partial Regex Range();
    }

    /// <summary>Answers every request with a fixed status code or holds the connection open without response headers.</summary>
    private sealed class StubHost : IDisposable
    {
        private readonly TcpListener _listener = new(IPAddress.Loopback, 0);
        private readonly List<TcpClient> _held = [];
        private readonly HttpStatusCode _status;
        private readonly bool _hangHeaders;

        public string Url { get; }
        public TaskCompletionSource RequestArrived { get; } = new(TaskCreationOptions.RunContinuationsAsynchronously);

        public StubHost(HttpStatusCode status = HttpStatusCode.NotFound, bool hangHeaders = false)
        {
            _status = status;
            _hangHeaders = hangHeaders;
            _listener.Start();
            Url = $"http://127.0.0.1:{((IPEndPoint)_listener.LocalEndpoint).Port}/film.mkv";
            _ = Task.Run(ServeAsync);
        }

        private async Task ServeAsync()
        {
            while (true)
            {
                TcpClient client;
                try { client = await _listener.AcceptTcpClientAsync(); }
                catch (Exception e) when (e is SocketException or ObjectDisposedException) { return; }
                lock (_held) _held.Add(client);
                _ = AnswerAsync(client);
            }
        }

        private async Task AnswerAsync(TcpClient client)
        {
            try
            {
                var io = client.GetStream();
                var request = new StringBuilder();
                var one = new byte[1];
                while (!request.ToString().EndsWith("\r\n\r\n", StringComparison.Ordinal))
                    if (await io.ReadAsync(one) == 0) return;
                    else request.Append((char)one[0]);
                RequestArrived.TrySetResult();
                if (_hangHeaders) return;
                var head = $"HTTP/1.1 {(int)_status} {_status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                await io.WriteAsync(Encoding.ASCII.GetBytes(head));
                await io.FlushAsync();
                client.Close();
            }
            catch (Exception e) when (e is IOException or SocketException or ObjectDisposedException) { }
        }

        public void Dispose()
        {
            _listener.Stop();
            lock (_held) foreach (var c in _held) c.Dispose();
        }
    }
}
