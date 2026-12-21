using System.Net;
using System.Text;
using ExoCinema.Jellyfin;

namespace ExoCinema.Tests;

public sealed class JellyfinDiscoveryTests
{
    private static JellyfinDiscovery.Found? Read(string json) => JellyfinDiscovery.Read(Encoding.UTF8.GetBytes(json));

    [Fact]
    public void A_server_on_this_network_is_read_with_its_name_and_address()
    {
        var found = Read("""{"Address":"http://192.168.1.20:8096","Id":"abc","Name":"Living room","EndpointAddress":null}""");
        Assert.Equal(new JellyfinDiscovery.Found("abc", "Living room", "http://192.168.1.20:8096"), found);
        Assert.Equal("https://media.example.com", Read("""{"Address":"https://media.example.com/","Id":"x","Name":"Media"}""")?.Address);
        Assert.Equal("10.0.0.5", Read("""{"Address":"http://10.0.0.5:8096","Id":"y","Name":" \u0007 "}""")?.Name);
    }

    [Fact]
    public void An_answer_that_would_send_a_password_in_the_clear_or_isnt_a_server_is_dropped()
    {
        foreach (var json in (string[])[
            """{"Address":"http://media.example.com:8096","Id":"x","Name":"Far"}""",
            """{"Address":"192.168.1.20:8096","Id":"x"}""",
            """{"Address":"ftp://192.168.1.20","Id":"x"}""",
            """{"Address":"http://192.168.1.20:8096","Name":"No id"}""",
            """{"Address":"http://user:pw@192.168.1.20:8096","Id":"x"}""",
            """["http://192.168.1.20:8096"]""",
            "who is JellyfinServer?",
            ""])
            Assert.Null(Read(json));
    }

    [Fact]
    public void A_long_name_is_cut()
    {
        var name = new string('n', 200);
        Assert.Equal(60, Read($$"""{"Address":"http://192.168.1.20:8096","Id":"x","Name":"{{name}}"}""")?.Name.Length);
    }

    [Fact]
    public void The_question_goes_to_every_network_this_PC_is_on()
    {
        Assert.Equal(IPAddress.Parse("192.168.1.255"), JellyfinDiscovery.Broadcast(IPAddress.Parse("192.168.1.20"), IPAddress.Parse("255.255.255.0")));
        Assert.Equal(IPAddress.Parse("10.0.255.255"), JellyfinDiscovery.Broadcast(IPAddress.Parse("10.0.3.7"), IPAddress.Parse("255.255.0.0")));
        Assert.Null(JellyfinDiscovery.Broadcast(IPAddress.Parse("10.0.3.7"), IPAddress.Parse("0.0.0.0")));
        Assert.Null(JellyfinDiscovery.Broadcast(IPAddress.Loopback, IPAddress.Parse("255.0.0.0")));
        Assert.Null(JellyfinDiscovery.Broadcast(IPAddress.IPv6Loopback, null));
        var to = JellyfinDiscovery.Destinations();
        Assert.Equal(new IPEndPoint(IPAddress.Broadcast, JellyfinDiscovery.Port), to[0]);
        Assert.Equal(to.Count, to.Distinct().Count());
    }
}