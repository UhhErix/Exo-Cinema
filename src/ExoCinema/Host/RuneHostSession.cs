using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using Microsoft.UI.Dispatching;

namespace ExoCinema.Host;

internal sealed partial class RuneHostSession
{
    private const int SwRestore = 9;
    private static readonly Lock ActiveGate = new();
    private static Process? _activeUiProcess;
    private static CinemaHost? _activeHost;

    internal sealed record Options(string PipeName, bool SpawnUi, string? UiExecutableOverride, LaunchArgs Launch);

    [GeneratedRegex("^[A-Za-z0-9._-]{1,120}$")]
    private static partial Regex ValidPipeName();

    internal static bool IsSafePipeName(string? pipeName) =>
        !string.IsNullOrWhiteSpace(pipeName) && ValidPipeName().IsMatch(pipeName);

    internal static Options? TryParse(
        string[]? args,
        Func<string, string?>? readEnv = null,
        Action<string>? onWarning = null)
    {
        readEnv ??= Environment.GetEnvironmentVariable;
        string? explicitPipe = null;
        var hasExplicitPipe = false;
        string? uiExe = null;

        if (args is not null)
        {
            for (var i = 0; i < args.Length; i++)
            {
                var arg = args[i];
                if (string.IsNullOrEmpty(arg)) continue;

                if (arg.Equals("--host-pipe", StringComparison.OrdinalIgnoreCase))
                {
                    hasExplicitPipe = true;
                    explicitPipe = i + 1 < args.Length ? args[++i] : string.Empty;
                }
                else if (arg.StartsWith("--host-pipe=", StringComparison.OrdinalIgnoreCase))
                {
                    hasExplicitPipe = true;
                    explicitPipe = arg["--host-pipe=".Length..];
                }
                else if (arg.Equals("--rune-ui-path", StringComparison.OrdinalIgnoreCase) && i + 1 < args.Length)
                {
                    uiExe = args[++i];
                }
                else if (arg.StartsWith("--rune-ui-path=", StringComparison.OrdinalIgnoreCase))
                {
                    uiExe = arg["--rune-ui-path=".Length..];
                }
            }
        }

        var launch = LaunchArgs.Parse(args ?? []);

        if (hasExplicitPipe)
        {
            if (!IsSafePipeName(explicitPipe))
            {
                try { onWarning?.Invoke("RuneHostSession: ignoring invalid --host-pipe argument."); } catch { }
                return null;
            }
            return new Options(explicitPipe!, SpawnUi: false, UiExecutableOverride: null, Launch: launch);
        }

        uiExe ??= SafeReadEnv(readEnv, "EXO_CINEMA_RUNE_UI_PATH") ?? SafeReadEnv(readEnv, "EXO_RUNE_UI_PATH");
        return new Options($"exo-cinema-rpc-{Environment.ProcessId}", SpawnUi: true, UiExecutableOverride: uiExe, Launch: launch);
    }

    internal static string? ResolveUiExecutable(string? overridePath, string baseDir, Func<string, bool>? fileExists = null)
    {
        fileExists ??= File.Exists;
        if (!string.IsNullOrWhiteSpace(overridePath))
        {
            var full = Path.GetFullPath(overridePath);
            return fileExists(full) ? full : null;
        }
        var beside = Path.Combine(baseDir, "exo-cinema-ui.exe");
        return fileExists(beside) ? beside : null;
    }

    internal static ProcessStartInfo BuildUiStartInfo(string exe, string pipeName, string? updateReady = null)
    {
        var psi = new ProcessStartInfo(exe)
        {
            UseShellExecute = false,
            CreateNoWindow = true,
            WorkingDirectory = AppInfo.Data,
            RedirectStandardError = true,
            StandardErrorEncoding = Encoding.UTF8,
#pragma warning disable RS0030
            KillOnParentExit = true,
#pragma warning restore RS0030
        };
        psi.ArgumentList.Add("--pipe");
        psi.ArgumentList.Add(pipeName);
        if (updateReady is not null) psi.Environment[Updates.UpdatePicture.ReadyVariable] = updateReady;
        return psi;
    }

    internal static void RequestActivate(string[]? forwardedArgs = null)
    {
        Process? ui;
        CinemaHost? host;
        lock (ActiveGate)
        {
            ui = _activeUiProcess;
            host = _activeHost;
        }
        if (host is not null)
        {
            var forwarded = forwardedArgs is { Length: > 0 } ? LaunchArgs.Parse(forwardedArgs) : null;
            host.RequestActivate(forwarded?.Media);
            var runeHwnd = host.RuneHwnd;
            if (runeHwnd != IntPtr.Zero)
            {
                TryBringForward(runeHwnd);
                return;
            }
        }
        if (ui is null) return;
        try
        {
            if (ui.HasExited) return;
            ui.Refresh();
            var hwnd = ui.MainWindowHandle;
            if (hwnd != IntPtr.Zero) TryBringForward(hwnd);
        }
        catch { }
    }

    private static void TryBringForward(IntPtr hwnd)
    {
        try
        {
            if (IsIconic(hwnd)) ShowWindow(hwnd, SwRestore);
            SetForegroundWindow(hwnd);
        }
        catch { }
    }

    internal static int Run(Options options, Win32SingleInstance? singleInstance = null)
    {
        string? uiExe = null;
        if (options.SpawnUi)
        {
            uiExe = ResolveUiExecutable(options.UiExecutableOverride, AppContext.BaseDirectory);
            if (uiExe is null)
            {
                AppLog.Shared.Write("RuneHostSession: exo-cinema-ui.exe not found beside ExoCinema.exe");
                return 2;
            }
        }

        using var stop = new ManualResetEventSlim(false);
        string? shutdownReason = null;
        void TriggerStop(string reason)
        {
            Interlocked.CompareExchange(ref shutdownReason, reason, null);
            try { stop.Set(); } catch (ObjectDisposedException) { }
        }

        var dispatcherController = DispatcherQueueController.CreateOnDedicatedThread();
        var queue = dispatcherController.DispatcherQueue;
        VideoUnderlayWindow? underlay = null;
        using (var created = new ManualResetEventSlim(false))
        {
            Exception? createError = null;
            queue.Post(() =>
            {
                try { underlay = VideoUnderlayWindow.CreateOnCurrentThread(); }
                catch (Exception ex) { createError = ex; }
                finally { created.Set(); }
            });
            created.Wait();
            if (createError is not null)
            {
                try { dispatcherController.ShutdownQueueAsync().AsTask().Wait(TimeSpan.FromSeconds(2)); } catch { }
                throw new InvalidOperationException("Failed to create video underlay window.", createError);
            }
        }

        using var transport = new NamedPipeHostTransport(options.PipeName);
        using var host = new CinemaHost(options.Launch, queue, underlay!, transport, () => TriggerStop("host requested close"));
        lock (ActiveGate) _activeHost = host;

        Action<string[]>? onActivated = null;
        if (singleInstance is not null)
        {
            onActivated = forwarded => RequestActivate(forwarded);
            singleInstance.Activated += onActivated;
        }

        transport.Start();
        AppLog.Shared.Write($"RuneHostSession: listening on {transport.FullPipePath} (spawnUi={options.SpawnUi})");

        ConsoleCancelEventHandler onCancel = (_, e) =>
        {
            e.Cancel = true;
            TriggerStop("console cancel");
        };
        Console.CancelKeyPress += onCancel;

        Process? uiProcess = null;
        var stderrLines = new Queue<string>(40);
        var stderrGate = new Lock();
        try
        {
            if (uiExe is not null)
            {
                var psi = BuildUiStartInfo(uiExe, options.PipeName, Updates.UpdatePicture.TakeReady());
                uiProcess = Process.Start(psi);
                if (uiProcess is null)
                {
                    AppLog.Shared.Write("RuneHostSession: failed to start exo-cinema-ui.exe");
                    return 3;
                }
                host.SetUiProcessId(uiProcess.Id);
                uiProcess.ErrorDataReceived += (_, e) =>
                {
                    if (string.IsNullOrWhiteSpace(e.Data)) return;
                    lock (stderrGate)
                    {
                        if (stderrLines.Count >= 40) stderrLines.Dequeue();
                        stderrLines.Enqueue(e.Data);
                    }
                };
                uiProcess.BeginErrorReadLine();
                lock (ActiveGate) _activeUiProcess = uiProcess;
                uiProcess.EnableRaisingEvents = true;
                uiProcess.Exited += (_, _) => TriggerStop("ui process exited");
                if (uiProcess.HasExited) TriggerStop("ui already exited");
            }

            host.Start();
            stop.Wait();
            return 0;
        }
        finally
        {
            if (singleInstance is not null && onActivated is not null)
                singleInstance.Activated -= onActivated;
            Console.CancelKeyPress -= onCancel;
            lock (ActiveGate)
            {
                if (ReferenceEquals(_activeUiProcess, uiProcess)) _activeUiProcess = null;
                if (ReferenceEquals(_activeHost, host)) _activeHost = null;
            }
            try { host.Shutdown(); } catch { }
            try { transport.Detach(); } catch { }
            if (uiProcess is not null)
            {
                try
                {
                    if (!uiProcess.HasExited) uiProcess.WaitForExit(1500);
                    if (uiProcess.HasExited) uiProcess.WaitForExit();
                }
                catch { }
            }
            string[] capturedStderr;
            lock (stderrGate) capturedStderr = [.. stderrLines];
            var reason = Volatile.Read(ref shutdownReason) ?? "stop";
            int? uiExitCode = null;
            if (uiProcess is not null)
            {
                try { if (uiProcess.HasExited) uiExitCode = uiProcess.ExitCode; } catch { }
                uiProcess.Dispose();
            }
            var stderrSummary = capturedStderr.Length > 0 ? $" stderr=[{string.Join(" | ", capturedStderr)}]" : string.Empty;
            AppLog.Shared.Write($"RuneHostSession: stopping ({reason}){(uiExitCode is int c ? $"; uiExitCode={c}" : string.Empty)}{stderrSummary}");

            if (underlay is not null)
            {
                using var destroyed = new ManualResetEventSlim(false);
                if (queue.Post(() =>
                {
                    try { underlay.Dispose(); }
                    finally { destroyed.Set(); }
                }))
                {
                    destroyed.Wait(TimeSpan.FromSeconds(1));
                }
            }
            try { dispatcherController.ShutdownQueueAsync().AsTask().Wait(TimeSpan.FromSeconds(2)); } catch { }
            AppLog.Shared.Flush();
        }
    }

    private static string? SafeReadEnv(Func<string, string?> readEnv, string name)
    {
        try
        {
            var value = readEnv(name);
            return string.IsNullOrWhiteSpace(value) ? null : value.Trim();
        }
        catch
        {
            return null;
        }
    }

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool IsIconic(IntPtr hWnd);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetForegroundWindow(IntPtr hWnd);
}
