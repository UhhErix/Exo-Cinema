using System.Text.Json.Nodes;

namespace ExoCinema.Tests;

public sealed class AppUpdaterLineTests
{
    [Fact]
    public void Offers_from_the_line_before_the_beta_reset_are_never_taken_as_newer()
    {
        Assert.Null(AppUpdater.ReadLatest(JsonNode.Parse("""{"app":"cinema","tag":"v1.6.0","version":"1.6.0","source":"mirror"}""")));
        Assert.Null(AppUpdater.ReadLatest(JsonNode.Parse("""{"app":"cinema","tag":"v1.6.0","epoch":1}""")));
        Assert.Null(AppUpdater.ReadLatest(JsonNode.Parse("""{"app":"cinema","tag":"v1.6.0","epoch":"2"}""")));
        Assert.Null(AppUpdater.ReadLatest(JsonNode.Parse("""{"app":"launcher","tag":"v0.1.1","epoch":2}""")));
        Assert.Null(AppUpdater.ReadLatest(JsonNode.Parse("""{"app":"cinema","tag":"0.1.1","epoch":2}""")));
        Assert.Equal(new System.Version(0, 1, 1), AppUpdater.ReadLatest(JsonNode.Parse("""{"app":"cinema","tag":"v0.1.1","epoch":2}""")));
        Assert.Equal(new System.Version(1, 0, 0), AppUpdater.ReadLatest(JsonNode.Parse("""{"app":"cinema","tag":"v1.0.0","epoch":3}""")));
    }
}
