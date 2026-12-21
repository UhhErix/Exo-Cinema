using System.Net;
using System.Net.NetworkInformation;
using System.Net.Sockets;
using System.Text.Json;

namespace ExoCinema.Jellyfin;

internal static class JellyfinDiscovery
{
    public const int Port = 7359;
    public static readonly TimeSpan Window = TimeSpan.FromMilliseconds(1500);
    private const int MostServers = 16;
    private static readonly byte[] Question = "who is JellyfinServer?"u8.ToArray();

    public sealed record Found(string Id, string Name, string Address);

    public static Found? Read(ReadOnlySpan<byte> reply) => Read(reply.ToArray().AsMemory());

    public static Found? Read(ReadOnlyMemory<byte> reply)
    {
        try
        {
            using var doc = JsonDocument.Parse(reply);
            var root = doc.RootElement;
            if (root.ValueKind != JsonValueKind.Object) return null;
            if (Text(root, "Id") is not { Length: > 0 and <= 64 } id || Text(root, "Address") is not { } typed) return null;
            if (!typed.Contains("://", StringComparison.Ordinal) || JellyfinClient.Normalize(typed) is not { } address) return null;
            var uri = new Uri(address);
            if (uri.Scheme != Uri.UriSchemeHttps && !JellyfinClient.AtHome(uri)) return null;
            var name = new string((Text(root, "Name") ?? "").Where(c => !char.IsControl(c)).ToArray()).Trim();
            if (name.Length == 0) name = uri.Host;
            return new Found(id, name.Length > 60 ? name[..60] : name, address);
        }
        catch (JsonException) { return null; }
    }

    private static string? Text(JsonElement root, string name) =>
        root.TryGetProperty(name, out var value) && value.ValueKind == JsonValueKind.String ? value.GetString() : null;

    public static async Task<IReadOnlyList<Found>> FindAsync(TimeSpan window, CancellationToken ct = default)
    {
        var found = new Dictionary<string, Found>(StringComparer.OrdinalIgnoreCase);
        try
        {
            using var udp = new UdpClient(new IPEndPoint(IPAddress.Any, 0)) { EnableBroadcast = true };
            foreach (var to in Destinations())
                try { await udp.SendAsync(Question, to, ct); } catch (SocketException) { }
            using var until = CancellationTokenSource.CreateLinkedTokenSource(ct);
            until.CancelAfter(window);
            while (found.Count < MostServers)
            {
                UdpReceiveResult reply;
                try { reply = await udp.ReceiveAsync(until.Token); }
                catch (SocketException e) when (e.SocketErrorCode == SocketError.ConnectionReset) { continue; }
                if (Read(reply.Buffer.AsMemory()) is { } server) found.TryAdd(server.Id, server);
            }
        }
        catch (OperationCanceledException) when (!ct.IsCancellationRequested) { }
        catch (SocketException) { }
        return [.. found.Values.OrderBy(f => f.Name, StringComparer.CurrentCultureIgnoreCase)];
    }

    internal static List<IPEndPoint> Destinations()
    {
        var to = new List<IPAddress> { IPAddress.Broadcast };
        try
        {
            foreach (var card in NetworkInterface.GetAllNetworkInterfaces())
            {
                if (card.OperationalStatus != OperationalStatus.Up || card.NetworkInterfaceType == NetworkInterfaceType.Loopback) continue;
                foreach (var unicast in card.GetIPProperties().UnicastAddresses)
                    if (Broadcast(unicast.Address, unicast.IPv4Mask) is { } b && !to.Contains(b)) to.Add(b);
            }
        }
        catch (NetworkInformationException) { }
        return [.. to.Select(a => new IPEndPoint(a, Port))];
    }

    internal static IPAddress? Broadcast(IPAddress address, IPAddress? mask)
    {
        if (address.AddressFamily != AddressFamily.InterNetwork || mask is null || IPAddress.IsLoopback(address)) return null;
        var a = address.GetAddressBytes();
        var m = mask.GetAddressBytes();
        if (m.Length != 4 || m.All(x => x == 0) || m.All(x => x == 255)) return null;
        var b = new byte[4];
        for (var i = 0; i < 4; i++) b[i] = (byte)(a[i] | ~m[i]);
        return new IPAddress(b);
    }
}