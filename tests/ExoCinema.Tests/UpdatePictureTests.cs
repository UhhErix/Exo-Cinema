using ExoCinema.Host;
using ExoCinema.Updates;

namespace ExoCinema.Tests;

[Collection("Shared log")]
public sealed class UpdatePictureTests : IDisposable
{
    private readonly string _root = Path.Combine(Path.GetTempPath(), "exo-cinema-picture-" + Guid.NewGuid().ToString("N")[..12]);

    public void Dispose()
    {
        UpdatePicture.ResetForTests();
        try { Directory.Delete(_root, recursive: true); } catch (DirectoryNotFoundException) { }
    }

    [Fact]
    public void Only_a_ready_name_of_Exo_Cinema_is_taken_and_only_by_the_first_interface()
    {
        UpdatePicture.Capture(_ => @"Local\ExoCinema.HandoverReady.4242");
        Assert.Equal(@"Local\ExoCinema.HandoverReady.4242", UpdatePicture.TakeReady());
        Assert.Null(UpdatePicture.TakeReady());

        foreach (var wrong in (string?[])[null, "", @"Local\ExoLauncher.HandoverReady.4242", @"Global\ExoCinema.HandoverReady.1", @"Local\ExoCinema.HandoverReady.", @"Local\ExoCinema.HandoverReady.12345678901", @"Local\ExoCinema.HandoverReady.1 "])
        {
            UpdatePicture.Capture(_ => wrong);
            Assert.Null(UpdatePicture.TakeReady());
        }
    }

    [Fact]
    public void The_ready_name_does_not_pass_on_to_what_Exo_Cinema_starts()
    {
        Environment.SetEnvironmentVariable(UpdatePicture.ReadyVariable, UpdatePicture.ReadyEventName(7));
        UpdatePicture.Capture();
        Assert.Null(Environment.GetEnvironmentVariable(UpdatePicture.ReadyVariable));
        Assert.Equal(@"Local\ExoCinema.HandoverReady.7", UpdatePicture.TakeReady());
    }

    [Fact]
    public void Only_a_window_on_screen_is_pictured()
    {
        Assert.Equal(55, UpdatePicture.Window(55, _ => true, _ => false));
        Assert.Equal(0, UpdatePicture.Window(55, _ => false, _ => false));
        Assert.Equal(0, UpdatePicture.Window(55, _ => true, _ => true));
        Assert.Equal(0, UpdatePicture.Window(0, _ => true, _ => false));
        Assert.Null(UpdatePicture.HeldEvent(0));
    }

    [Fact]
    public void Setup_runs_silent_as_before_and_under_the_picture_when_there_is_one()
    {
        Assert.Equal(["/S"], UpdatePicture.SetupArguments(0));
        Assert.Equal(["/S", "/UPDATE", "/HANDOVER=263442"], UpdatePicture.SetupArguments(263442));
        Assert.Equal(["/HOLD=263442", "/READY=4242"], UpdatePicture.HolderArguments(263442, 4242));
        Assert.Equal(@"Local\ExoCinema.Handover.263442", UpdatePicture.HeldEventName(263442));
    }

    [Fact]
    public void The_holder_is_a_copy_of_Setup_outside_the_app_folder_and_none_without_Setup()
    {
        var app = Path.Combine(_root, "app");
        var updates = Path.Combine(_root, "updates");
        Directory.CreateDirectory(app);
        Assert.Null(UpdatePicture.StageHolder(app, updates));

        File.WriteAllText(Path.Combine(app, "ExoSetup.exe"), "setup v2");
        var holder = UpdatePicture.StageHolder(app, updates);
        Assert.Equal(Path.Combine(updates, UpdatePicture.HolderName), holder);
        Assert.Equal("setup v2", File.ReadAllText(holder!));

        File.WriteAllText(Path.Combine(app, "ExoSetup.exe"), "setup v3");
        Assert.Equal("setup v3", File.ReadAllText(UpdatePicture.StageHolder(app, updates)!));
        Assert.False(UpdatePicture.HoldForSwap(0, app, updates, 4242));
    }

    [Fact]
    public void The_name_goes_to_the_first_interface_only_when_this_start_is_an_update()
    {
        var plain = RuneHostSession.BuildUiStartInfo(@"C:\app\exo-cinema-ui.exe", "pipe-42");
        Assert.False(plain.Environment.ContainsKey(UpdatePicture.ReadyVariable) && plain.Environment[UpdatePicture.ReadyVariable] is not null);

        var update = RuneHostSession.BuildUiStartInfo(@"C:\app\exo-cinema-ui.exe", "pipe-42", @"Local\ExoCinema.HandoverReady.4242");
        Assert.Equal(@"Local\ExoCinema.HandoverReady.4242", update.Environment[UpdatePicture.ReadyVariable]);
        Assert.Equal(["--pipe", "pipe-42"], update.ArgumentList);
    }

    [Fact]
    public void The_version_a_file_level_swap_opens_is_told_whose_picture_to_end()
    {
        var swap = UpdateSwap.StartInfo(@"C:\x\app.update.ps1", @"C:\x", "ExoCinema.exe", [], appPid: 4242);
        Assert.Equal(@"Local\ExoCinema.HandoverReady.4242", swap.Environment[UpdatePicture.ReadyVariable]);

        var recover = UpdateSwap.StartInfo(@"C:\x\app.update.ps1", @"C:\x", "ExoCinema.exe", ["-Recover"]);
        Assert.False(recover.Environment.ContainsKey(UpdatePicture.ReadyVariable) && recover.Environment[UpdatePicture.ReadyVariable] is not null);
    }
}