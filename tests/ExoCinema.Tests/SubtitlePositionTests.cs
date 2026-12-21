using ExoCinema.Host;

namespace ExoCinema.Tests;

public sealed class SubtitlePositionTests
{
    [Theory]
    [InlineData(720, 0, 100)]
    [InlineData(720, 22, 100)]
    [InlineData(720, 94, 90)]
    [InlineData(1080, 141, 90)]
    [InlineData(2160, 282, 90)]
    [InlineData(480, 420, 50)]
    [InlineData(0, 94, 100)]
    [InlineData(double.NaN, 94, 100)]
    [InlineData(720, double.PositiveInfinity, 100)]
    [InlineData(720, -1, 100)]
    public void Controls_clear_subtitles_at_each_scale_and_restore_the_normal_position_when_hidden(double height, double lift, double expected)
    {
        Assert.Equal(expected, CinemaHost.SubtitlePosition(height, lift), 5);
    }
}
