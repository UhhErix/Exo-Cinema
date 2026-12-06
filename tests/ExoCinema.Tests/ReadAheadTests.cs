using ExoCinema.Mpv;

namespace ExoCinema.Tests;

public sealed class ReadAheadTests
{
    private const long Gib = ReadAhead.Gib;

    [Theory]
    [InlineData(8)]
    [InlineData(16)]
    [InlineData(32)]
    [InlineData(64)]
    public void Free_memory_never_asks_more_than_a_gigabyte_ahead_or_a_quarter_behind(int totalGb)
    {
        var total = totalGb * Gib;
        foreach (var free in new[] { 0L, 100 * ReadAhead.Mib, total / 4, total / 2, total })
        {
            var plan = ReadAhead.Size(total, free);
            Assert.True(plan.ForwardBytes <= ReadAhead.MaxForward, $"{totalGb} GiB, {free} free");
            Assert.True(plan.BackBytes <= ReadAhead.MaxBack, $"{totalGb} GiB, {free} free");
        }
    }

    [Fact]
    public void Sixteen_GB_with_nine_free_asks_a_gigabyte_ahead_and_a_quarter_behind()
    {
        var plan = ReadAhead.Size(16 * Gib, (long)(9.6 * Gib));
        Assert.False(plan.Low);
        Assert.Equal(ReadAhead.MaxForward, plan.ForwardBytes);
        Assert.Equal(ReadAhead.MaxBack, plan.BackBytes);
    }

    [Theory]
    [InlineData(8)]
    [InlineData(16)]
    [InlineData(32)]
    [InlineData(64)]
    public void Little_free_memory_drops_to_the_floors(int totalGb)
    {
        var total = totalGb * Gib;
        var plan = ReadAhead.Size(total, (long)(total * 0.10));
        Assert.True(plan.Low);
        Assert.Equal(ReadAhead.Floor, plan.ForwardBytes);
        Assert.Equal(ReadAhead.MinBack, plan.BackBytes);
    }

    [Theory]
    [InlineData(8)]
    [InlineData(16)]
    [InlineData(32)]
    [InlineData(64)]
    public void Exactly_15_percent_free_is_not_short(int totalGb)
    {
        var total = totalGb * Gib;
        var plan = ReadAhead.Size(total, (long)Math.Ceiling(total * ReadAhead.LowShare));
        Assert.False(plan.Low);
        Assert.True(plan.ForwardBytes >= ReadAhead.Floor);
    }

    [Theory]
    [InlineData(8)]
    [InlineData(16)]
    [InlineData(32)]
    [InlineData(64)]
    public void Read_ahead_never_falls_below_the_floor_and_read_behind_never_below_its_least(int totalGb)
    {
        var total = totalGb * Gib;
        foreach (var free in new[] { 0L, 1L, 100 * ReadAhead.Mib, total / 20, total / 4, total })
        {
            var plan = ReadAhead.Size(total, free);
            Assert.True(plan.ForwardBytes >= ReadAhead.Floor, $"{totalGb} GiB, {free} free");
            Assert.True(plan.BackBytes >= ReadAhead.MinBack, $"{totalGb} GiB, {free} free");
        }
    }

    [Fact]
    public void More_free_memory_never_gives_less_read_ahead()
    {
        long previous = 0;
        for (var free = 0L; free <= 64 * Gib; free += Gib / 2)
        {
            var plan = ReadAhead.Size(64 * Gib, free);
            Assert.True(plan.ForwardBytes >= previous);
            previous = plan.ForwardBytes;
        }
    }

    [Fact]
    public void The_cache_mpv_already_holds_is_not_counted_against_it_so_the_plan_does_not_shrink_itself()
    {
        const long total = 16 * Gib;
        var available = (long)(9.6 * Gib);
        const long step = 128 * ReadAhead.Mib;
        var first = ReadAhead.Size(total, available, 0);
        Assert.Equal(ReadAhead.MaxForward, first.ForwardBytes);
        for (var i = 0; i < 32; i++)
        {
            available -= step;
            var plan = ReadAhead.Size(total, available, step * (i + 1));
            Assert.False(plan.Low);
            Assert.Equal(ReadAhead.MaxForward, plan.ForwardBytes);
            Assert.Equal(ReadAhead.MaxBack, plan.BackBytes);
        }
    }

    [Fact]
    public void Unknown_total_sizes_from_what_is_free()
    {
        var plan = ReadAhead.Size(0, 8 * Gib);
        Assert.False(plan.Low);
        Assert.Equal(ReadAhead.MaxForward, plan.ForwardBytes);
    }

    [Fact]
    public void Windows_reports_the_memory_it_has()
    {
        var (total, available) = SystemMemory.Read();
        Assert.True(total > 0);
        Assert.InRange(available, 0, total);
    }
}
