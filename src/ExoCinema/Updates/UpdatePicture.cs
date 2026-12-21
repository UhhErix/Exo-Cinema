using System.Diagnostics;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;

namespace ExoCinema.Updates;

internal static partial class UpdatePicture
{
    public const string ReadyVariable = "EXO_HANDOVER_READY";
    public const string HolderName = "ExoSetup-picture.exe";
    public static readonly TimeSpan HeldMost = TimeSpan.FromSeconds(2);
    private static string? _ready;

    [GeneratedRegex(@"^Local\\ExoCinema\.HandoverReady\.[0-9]{1,10}$")]
    private static partial Regex ReadyName();

    public static string HeldEventName(nint window) => @"Local\ExoCinema.Handover." + ((long)window).ToString(CultureInfo.InvariantCulture);

    public static string ReadyEventName(int number) => @"Local\ExoCinema.HandoverReady." + number.ToString(CultureInfo.InvariantCulture);

    public static void Capture(Func<string, string?>? read = null)
    {
        var value = (read ?? Environment.GetEnvironmentVariable)(ReadyVariable);
        Environment.SetEnvironmentVariable(ReadyVariable, null);
        Volatile.Write(ref _ready, value is not null && ReadyName().IsMatch(value) ? value : null);
    }

    public static string? TakeReady() => Interlocked.Exchange(ref _ready, null);

    public static nint Window(nint window, Func<nint, bool> visible, Func<nint, bool> minimized) =>
        window != 0 && visible(window) && !minimized(window) ? window : 0;

    public static nint Window(nint window) => Window(window, IsWindowVisible, IsIconic);

    public static EventWaitHandle? HeldEvent(nint window)
    {
        if (window == 0) return null;
        try { return new EventWaitHandle(false, EventResetMode.ManualReset, HeldEventName(window)); }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or WaitHandleCannotBeOpenedException or ArgumentException) { return null; }
    }

    public static string[] SetupArguments(nint pictureOf) =>
        pictureOf == 0 ? ["/S"] : ["/S", "/UPDATE", "/HANDOVER=" + ((long)pictureOf).ToString(CultureInfo.InvariantCulture)];

    public static string[] HolderArguments(nint window, int ready) =>
        ["/HOLD=" + ((long)window).ToString(CultureInfo.InvariantCulture), "/READY=" + ready.ToString(CultureInfo.InvariantCulture)];

    public static string? StageHolder(string appFolder, string updates)
    {
        try
        {
            var setup = Path.Combine(appFolder, "ExoSetup.exe");
            if (!File.Exists(setup)) return null;
            Directory.CreateDirectory(updates);
            var holder = Path.Combine(updates, HolderName);
            File.Copy(setup, holder, overwrite: true);
            return holder;
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or ArgumentException or NotSupportedException) { return null; }
    }

    public static bool HoldForSwap(nint window, string appFolder, string updates, int ready)
    {
        using var held = HeldEvent(window);
        if (held is null || StageHolder(appFolder, updates) is not { } holder) return false;
        held.Reset();
        var start = new ProcessStartInfo(holder) { UseShellExecute = false, CreateNoWindow = true, WorkingDirectory = updates };
        foreach (var a in HolderArguments(window, ready)) start.ArgumentList.Add(a);
        try
        {
            using var process = Process.Start(start);
            return process is not null && held.WaitOne(HeldMost);
        }
        catch (Exception e) when (e is System.ComponentModel.Win32Exception or InvalidOperationException) { return false; }
    }

    public static void ResetForTests() => Volatile.Write(ref _ready, null);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool IsWindowVisible(nint hwnd);

    [LibraryImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static partial bool IsIconic(nint hwnd);
}