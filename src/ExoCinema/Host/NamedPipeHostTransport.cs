using System.Buffers;
using System.Buffers.Binary;
using System.IO.Pipes;
using System.Security.AccessControl;
using System.Security.Principal;
using System.Text;
using System.Threading.Channels;

namespace ExoCinema.Host;

internal interface IHostTransport : IDisposable
{
    event Action<string>? MessageReceived;
    event Action? ClientConnected;
    event Action? ClientDisconnected;
    void Start();
    void PostJson(string json);
    void Detach();
}

internal sealed class NamedPipeHostTransport : IHostTransport
{
    internal const int MaxMessageBytes = 16 * 1024 * 1024;
    internal const int StreamQueueCapacity = 256;

    private readonly int _maxMessageBytes;
    private readonly CancellationTokenSource _cts = new();
    private readonly Channel<byte[]> _control = Channel.CreateUnbounded<byte[]>(new UnboundedChannelOptions { SingleReader = true, SingleWriter = false });
    private readonly Channel<byte[]> _stream = Channel.CreateBounded<byte[]>(new BoundedChannelOptions(StreamQueueCapacity)
    {
        SingleReader = true,
        SingleWriter = false,
        FullMode = BoundedChannelFullMode.DropOldest,
    });
    private readonly SemaphoreSlim _wake = new(0, 1);
    private int _wakeArmed;
    private readonly Lock _pipeGate = new();
    private NamedPipeServerStream? _activePipe;
    private Task? _acceptTask;
    private int _detached;

    internal string PipeName { get; }
    internal string FullPipePath => $@"\\.\pipe\{PipeName}";

    public event Action<string>? MessageReceived;
    public event Action? ClientConnected;
    public event Action? ClientDisconnected;

    internal NamedPipeHostTransport(string? pipeName = null, int maxMessageBytes = MaxMessageBytes)
    {
        PipeName = string.IsNullOrWhiteSpace(pipeName) ? $"exo-cinema-rpc-{Environment.ProcessId}" : pipeName;
        _maxMessageBytes = maxMessageBytes > 0 && maxMessageBytes <= MaxMessageBytes ? maxMessageBytes : MaxMessageBytes;
    }

    public void Start()
    {
        lock (_pipeGate)
        {
            if (Volatile.Read(ref _detached) != 0 || _acceptTask is not null) return;
            _acceptTask = Task.Run(AcceptLoopAsync);
        }
    }

    internal static PipeSecurity CreateCurrentUserPipeSecurity()
    {
        using var identity = WindowsIdentity.GetCurrent();
        var sid = identity.User
            ?? throw new InvalidOperationException("Current Windows user SID could not be resolved.");
        var security = new PipeSecurity();
        security.AddAccessRule(new PipeAccessRule(sid, PipeAccessRights.FullControl, AccessControlType.Allow));
        return security;
    }

    public void PostJson(string json)
    {
        if (!TryEncode(json, out var bytes)) return;
        Post(StreamType(json) ? _stream : _control, bytes);
    }

    public void PostPriorityJson(string json)
    {
        if (TryEncode(json, out var bytes)) Post(_control, bytes);
    }

    public void PostStreamJson(string json)
    {
        if (TryEncode(json, out var bytes)) Post(_stream, bytes);
    }

    private bool TryEncode(string json, out byte[] bytes)
    {
        bytes = [];
        if (Volatile.Read(ref _detached) != 0 || string.IsNullOrEmpty(json)) return false;
        var encoded = Encoding.UTF8.GetBytes(json);
        if (encoded.Length == 0 || encoded.Length > _maxMessageBytes) return false;
        bytes = encoded;
        return true;
    }

    private static bool StreamType(string json)
    {
        var marker = json.IndexOf("\"type\":", StringComparison.Ordinal);
        if (marker < 0) return false;
        var start = json.IndexOf('"', marker + 7);
        if (start < 0) return false;
        var end = json.IndexOf('"', start + 1);
        if (end < 0) return false;
        var type = json.AsSpan(start + 1, end - start - 1);
        return type.SequenceEqual("prop") || type.SequenceEqual("time-pos") || type.SequenceEqual("peek");
    }

    private void Post(Channel<byte[]> lane, byte[] bytes)
    {
        if (!lane.Writer.TryWrite(bytes)) return;
        if (Interlocked.Exchange(ref _wakeArmed, 1) != 0) return;
        try { _wake.Release(); }
        catch (ObjectDisposedException) { }
        catch (SemaphoreFullException) { }
    }

    internal static async Task WriteFrameAsync(Stream stream, ReadOnlyMemory<byte> payload, CancellationToken ct)
    {
        if (payload.Length == 0 || payload.Length > MaxMessageBytes)
            throw new InvalidDataException($"Invalid frame length: {payload.Length}");
        var frameLen = 4 + payload.Length;
        var buffer = ArrayPool<byte>.Shared.Rent(frameLen);
        try
        {
            BinaryPrimitives.WriteUInt32LittleEndian(buffer.AsSpan(0, 4), (uint)payload.Length);
            payload.Span.CopyTo(buffer.AsSpan(4));
            await stream.WriteAsync(buffer.AsMemory(0, frameLen), ct).ConfigureAwait(false);
        }
        finally
        {
            ArrayPool<byte>.Shared.Return(buffer);
        }
    }

    internal static async Task<byte[]?> ReadFrameAsync(Stream stream, int maxMessageBytes, CancellationToken ct)
    {
        var header = ArrayPool<byte>.Shared.Rent(4);
        try
        {
            var got = await ReadExactOrEofAsync(stream, header.AsMemory(0, 4), ct).ConfigureAwait(false);
            if (got == 0) return null;
            if (got < 4) throw new EndOfStreamException("Truncated frame header.");
            var length = BinaryPrimitives.ReadUInt32LittleEndian(header.AsSpan(0, 4));
            if (length == 0 || length > (uint)maxMessageBytes)
                throw new InvalidDataException($"Frame length out of bounds: {length}");
            var payload = new byte[length];
            var read = await ReadExactOrEofAsync(stream, payload, ct).ConfigureAwait(false);
            if (read < payload.Length) throw new EndOfStreamException("Truncated frame payload.");
            return payload;
        }
        finally
        {
            ArrayPool<byte>.Shared.Return(header);
        }
    }

    private static async Task<int> ReadExactOrEofAsync(Stream stream, Memory<byte> buffer, CancellationToken ct)
    {
        var offset = 0;
        while (offset < buffer.Length)
        {
            var n = await stream.ReadAsync(buffer[offset..], ct).ConfigureAwait(false);
            if (n == 0) return offset;
            offset += n;
        }
        return offset;
    }

    private async Task AcceptLoopAsync()
    {
        var security = CreateCurrentUserPipeSecurity();
        while (!_cts.IsCancellationRequested && Volatile.Read(ref _detached) == 0)
        {
            NamedPipeServerStream? pipe = null;
            var connected = false;
            try
            {
                pipe = NamedPipeServerStreamAcl.Create(
                    PipeName,
                    PipeDirection.InOut,
                    maxNumberOfServerInstances: 1,
                    PipeTransmissionMode.Byte,
                    PipeOptions.Asynchronous,
                    inBufferSize: 256 * 1024,
                    outBufferSize: 256 * 1024,
                    security);

                lock (_pipeGate)
                {
                    if (Volatile.Read(ref _detached) != 0)
                    {
                        pipe.Dispose();
                        break;
                    }
                    _activePipe = pipe;
                }

                await pipe.WaitForConnectionAsync(_cts.Token).ConfigureAwait(false);
                connected = true;
                while (_control.Reader.TryRead(out _)) { }
                while (_stream.Reader.TryRead(out _)) { }
                try { ClientConnected?.Invoke(); } catch { }

                using var sessionCts = CancellationTokenSource.CreateLinkedTokenSource(_cts.Token);
                var readTask = ReadLoopAsync(pipe, sessionCts.Token);
                var writeTask = WriteLoopAsync(pipe, sessionCts.Token);
                await Task.WhenAny(readTask, writeTask).ConfigureAwait(false);
                sessionCts.Cancel();
                try { await Task.WhenAll(readTask, writeTask).ConfigureAwait(false); } catch { }
            }
            catch (OperationCanceledException) when (_cts.IsCancellationRequested)
            {
                break;
            }
            catch (Exception ex) when (ex is not OutOfMemoryException)
            {
                AppLog.Shared.Write($"pipe: session ended ({AppLog.Kind(ex)})");
            }
            finally
            {
                if (connected)
                {
                    try { ClientDisconnected?.Invoke(); } catch { }
                }
                lock (_pipeGate)
                {
                    if (ReferenceEquals(_activePipe, pipe)) _activePipe = null;
                }
                if (pipe is not null)
                {
                    try { await pipe.DisposeAsync().ConfigureAwait(false); } catch { }
                }
            }
        }
    }

    private async Task ReadLoopAsync(NamedPipeServerStream pipe, CancellationToken ct)
    {
        while (!ct.IsCancellationRequested && pipe.IsConnected)
        {
            var payload = await ReadFrameAsync(pipe, _maxMessageBytes, ct).ConfigureAwait(false);
            if (payload is null) break;
            var json = Encoding.UTF8.GetString(payload);
            try { MessageReceived?.Invoke(json); } catch { }
        }
    }

    private async Task WriteLoopAsync(NamedPipeServerStream pipe, CancellationToken ct)
    {
        while (!ct.IsCancellationRequested && pipe.IsConnected)
        {
            await _wake.WaitAsync(ct).ConfigureAwait(false);
            while (true)
            {
                Interlocked.Exchange(ref _wakeArmed, 0);
                while (TryTake(out var payload))
                {
                    if (ct.IsCancellationRequested || !pipe.IsConnected) return;
                    await WriteFrameAsync(pipe, payload, ct).ConfigureAwait(false);
                }
                if (!_control.Reader.TryPeek(out _) && !_stream.Reader.TryPeek(out _)) break;
            }
        }
    }

    internal bool TryTake(out byte[] payload)
    {
        if (_control.Reader.TryRead(out var control)) { payload = control; return true; }
        if (_stream.Reader.TryRead(out var stream)) { payload = stream; return true; }
        payload = [];
        return false;
    }

    internal int StreamQueued => _stream.Reader.Count;

    public void Detach()
    {
        if (Interlocked.Exchange(ref _detached, 1) != 0) return;
        _control.Writer.TryComplete();
        _stream.Writer.TryComplete();
        try { _cts.Cancel(); } catch { }
        NamedPipeServerStream? pipe;
        Task? acceptTask;
        lock (_pipeGate)
        {
            pipe = _activePipe;
            _activePipe = null;
            acceptTask = _acceptTask;
        }
        if (pipe is not null)
        {
            try { pipe.Dispose(); } catch { }
        }
        if (acceptTask is not null)
        {
            try { acceptTask.Wait(TimeSpan.FromSeconds(2)); } catch { }
        }
        _cts.Dispose();
        _wake.Dispose();
    }

    public void Dispose() => Detach();
}
