using System.Diagnostics;
using System.Runtime.InteropServices;

namespace ExoCinema.Host;

internal sealed partial class CinemaHost
{
    private static readonly string[] StreamingApps = ["obs64", "obs32", "streamlabs*", "xsplit.core", "prismlivestudio", "meldstudio", "twitchstudio", "vmix", "vmix64"];
    private static readonly string[] NotAGame = ["explorer", "msedge", "chrome", "firefox", "brave", "opera", "vivaldi", "exobrowser", "exolauncher", "exocinema", "exo-cinema-ui"];
    private const long TrimAfterMs = 15_000, RegrowBytes = 32L << 20;

    private Timer? _leanWatch;
    private readonly Lock _leanGate = new();
    private volatile bool _lean, _leanOn, _playingNow;
    private bool _streaming;
    private long _behindSince, _ownLookAt;
    private (bool Lean, bool Streaming) _ownLook;
    private long _trimmedHost = -1, _trimmedUi = -1;
    private int _uiProcessId;
    private bool _ecoQoSNoted;

    internal void SetUiProcessId(int pid) => Volatile.Write(ref _uiProcessId, pid);

    private void StartLeanWatch() => _leanWatch = new Timer(_ => LeanTick(), null, 0, 5000);

    private void LeanNow() => ThreadPool.QueueUserWorkItem(_ => LeanTick());

    private void LeanTick()
    {
        if (_closingWindow) return;
        lock (_leanGate)
        {
            var (lean, streaming) = LeanSignals();
            if (streaming != _streaming)
            {
                _streaming = streaming;
                _log.Write(streaming ? "lean: streaming software open, Streamer Mode on" : "lean: streaming software gone, Streamer Mode off");
                OnUi(() => Post(new { type = "streaming", on = streaming }));
            }
            _lean = lean;
            var fg = GetForegroundWindow();
            var rune = Volatile.Read(ref _runeHwnd);
            var behind = fg != rune && fg != _video.Hwnd;
            var go = lean && behind && !_playingNow;
            if (go != _leanOn)
            {
                _leanOn = go;
                _behindSince = Environment.TickCount64;
                SetLean(go);
                _log.Write(go ? "lean: a game or streaming runs and Cinema is behind; stepped back" : "lean: back to normal");
            }
            if (go && Environment.TickCount64 - _behindSince >= TrimAfterMs) Trim();
        }
    }

    private (bool Lean, bool Streaming) LeanSignals()
    {
        if (Signal(@"Local\ExoLauncher.Lean") is { } lean) return (lean, Signal(@"Local\ExoLauncher.Streaming") == true);
        if (Environment.TickCount64 - _ownLookAt < 10_000) return _ownLook;
        _ownLookAt = Environment.TickCount64;
        var streaming = AnyStreamingAppRunning();
        return _ownLook = (streaming || FullScreenGameInFront(), streaming);
    }

    private static unsafe bool AnyStreamingAppRunning()
    {
        var snap = CreateToolhelp32Snapshot(2u, 0u);
        if (snap == IntPtr.Zero || snap == new IntPtr(-1)) return false;
        try
        {
            var entry = new ProcessEntry32W { Size = (uint)sizeof(ProcessEntry32W) };
            if (!Process32FirstW(snap, ref entry)) return false;
            do
            {
                var span = MemoryMarshal.CreateReadOnlySpanFromNullTerminated(entry.ExeFile);
                if (span.EndsWith(".exe", StringComparison.OrdinalIgnoreCase)) span = span[..^4];
                foreach (var s in StreamingApps)
                {
                    var match = s.EndsWith('*')
                        ? span.StartsWith(s.AsSpan(0, s.Length - 1), StringComparison.OrdinalIgnoreCase)
                        : span.Equals(s.AsSpan(), StringComparison.OrdinalIgnoreCase);
                    if (match) return true;
                }
            }
            while (Process32NextW(snap, ref entry));
            return false;
        }
        finally
        {
            CloseHandle(snap);
        }
    }

    private static bool? Signal(string name)
    {
        var handle = OpenEventW(0x00100000, false, name);
        if (handle == IntPtr.Zero) return null;
        try { return WaitForSingleObject(handle, 0) == 0; }
        finally { CloseHandle(handle); }
    }

    private static bool FullScreenGameInFront()
    {
        if (SHQueryUserNotificationState(out var state) != 0 || state is not (2 or 3)) return false;
        GetWindowThreadProcessId(GetForegroundWindow(), out var pid);
        try
        {
            using var front = Process.GetProcessById((int)pid);
            return !NotAGame.Contains(front.ProcessName.ToLowerInvariant());
        }
        catch (ArgumentException) { return false; }
    }

    private void SetLean(bool on)
    {
        _trimmedHost = _trimmedUi = -1;
        using var host = Process.GetCurrentProcess();
        Step(host, on);
        if (!SetEcoQoS(host.Handle, on) && !_ecoQoSNoted)
        {
            _ecoQoSNoted = true;
            _log.Write($"lean: EcoQoS unavailable on this PC (error {Marshal.GetLastWin32Error()}); the rest of Lean applies");
        }
        using var ui = UiProcess();
        if (ui is not null) Step(ui, on);
    }

    private static void Step(Process p, bool on)
    {
        try
        {
            p.PriorityClass = on ? ProcessPriorityClass.BelowNormal : ProcessPriorityClass.Normal;
            var priority = new MemoryPriority { Value = on ? 2u : 5u };
            SetProcessInformation(p.Handle, 0, ref priority, (uint)Marshal.SizeOf<MemoryPriority>());
            var io = on ? 1 : 2;
            NtSetInformationProcess(p.Handle, 33, ref io, sizeof(int));
        }
        catch (Exception e) when (e is InvalidOperationException or System.ComponentModel.Win32Exception) { }
    }

    private static bool SetEcoQoS(IntPtr process, bool on)
    {
        var state = new PowerThrottling { Version = 1, ControlMask = 1, StateMask = on ? 1u : 0u };
        return SetProcessInformation(process, 4, ref state, (uint)Marshal.SizeOf<PowerThrottling>());
    }

    private void Trim()
    {
        using (var host = Process.GetCurrentProcess()) _trimmedHost = TrimOne(host, _trimmedHost);
        using var ui = UiProcess();
        if (ui is not null) _trimmedUi = TrimOne(ui, _trimmedUi);
    }

    private static long TrimOne(Process p, long last)
    {
        try
        {
            p.Refresh();
            if (last >= 0 && p.WorkingSet64 - last < RegrowBytes) return last;
            EmptyWorkingSet(p.Handle);
            p.Refresh();
            return p.WorkingSet64;
        }
        catch (Exception e) when (e is InvalidOperationException or System.ComponentModel.Win32Exception) { return last; }
    }

    private Process? UiProcess()
    {
        var pid = Volatile.Read(ref _uiProcessId);
        if (pid <= 0) return null;
        try { return Process.GetProcessById(pid); }
        catch (Exception e) when (e is ArgumentException or InvalidOperationException) { return null; }
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MemoryPriority { public uint Value; }

    [StructLayout(LayoutKind.Sequential)]
    private struct PowerThrottling { public uint Version, ControlMask, StateMask; }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private unsafe struct ProcessEntry32W
    {
        public uint Size;
        public uint Usage;
        public uint ProcessId;
        public nuint DefaultHeapId;
        public uint ModuleId;
        public uint Threads;
        public uint ParentProcessId;
        public int PriClassBase;
        public uint Flags;
        public fixed char ExeFile[260];
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint pid);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    private static extern bool Process32FirstW(IntPtr snapshot, ref ProcessEntry32W entry);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    private static extern bool Process32NextW(IntPtr snapshot, ref ProcessEntry32W entry);

    [DllImport("kernel32.dll")]
    private static extern bool SetProcessInformation(IntPtr process, int infoClass, ref MemoryPriority info, uint size);

    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool SetProcessInformation(IntPtr process, int infoClass, ref PowerThrottling info, uint size);

    [DllImport("ntdll.dll")]
    private static extern int NtSetInformationProcess(IntPtr process, int infoClass, ref int info, int size);

    [DllImport("psapi.dll")]
    private static extern bool EmptyWorkingSet(IntPtr process);

    [DllImport("user32.dll")]
    private static extern IntPtr GetForegroundWindow();

    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);

    [DllImport("shell32.dll")]
    private static extern int SHQueryUserNotificationState(out int state);
}
