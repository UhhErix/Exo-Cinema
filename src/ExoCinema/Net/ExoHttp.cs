using System.Text;

namespace ExoCinema.Net;

internal static class ExoHttp
{
    internal static HttpClient Create(
        Egress.Purpose purpose,
        TimeSpan timeout,
        HttpMessageHandler? handler = null,
        bool disposeHandler = true)
    {
        var inner = handler ?? new SocketsHttpHandler { AllowAutoRedirect = false };
        var gated = Egress.Checkpoint(purpose, inner);
#pragma warning disable RS0030
        var http = new HttpClient(gated, disposeHandler);
#pragma warning restore RS0030
        http.Timeout = timeout;
        return http;
    }

    internal static HttpMessageInvoker CreateInvoker(
        Egress.Purpose purpose,
        HttpMessageHandler handler,
        bool disposeHandler = true)
    {
        var gated = Egress.Checkpoint(purpose, handler);
#pragma warning disable RS0030
        return new HttpMessageInvoker(gated, disposeHandler);
#pragma warning restore RS0030
    }

    internal static async Task<string?> ReadBodyLimitedAsync(HttpContent content, int maxBytes, CancellationToken ct)
    {
        await using var stream = await content.ReadAsStreamAsync(ct).ConfigureAwait(false);
        using var buffer = new MemoryStream(capacity: Math.Min(maxBytes, 64 * 1024));
        var chunk = new byte[64 * 1024];
        while (true)
        {
            var read = await stream.ReadAsync(chunk.AsMemory(), ct).ConfigureAwait(false);
            if (read == 0) break;
            if (buffer.Length + read > maxBytes) return null;
            buffer.Write(chunk, 0, read);
        }

        return Encoding.UTF8.GetString(buffer.GetBuffer(), 0, checked((int)buffer.Length));
    }
}
