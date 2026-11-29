using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using ExoCinema.Host;

namespace ExoCinema;

public static class Program
{
    public const string AppUserModelId = AppInfo.AppUserModelId;

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern int SetCurrentProcessExplicitAppUserModelID(string appID);

    [DllImport("kernel32.dll")]
    private static extern uint SetErrorMode(uint uMode);

    private const uint ErrorModeNoDialogs = 0x0001 | 0x0002 | 0x8000;

    [STAThread]
    public static void Main(string[] args)
    {
        SetErrorMode(ErrorModeNoDialogs);
        UiGuard.Sink = AppCrash.Write;
        AppDomain.CurrentDomain.UnhandledException += (_, e) => AppCrash.Write("domain", e.ExceptionObject as Exception);
        TaskScheduler.UnobservedTaskException += (_, e) =>
        {
            AppCrash.Write("task", e.Exception.GetBaseException());
            e.SetObserved();
        };

        if (!WindowsRequirement.Supports(Environment.OSVersion.Version.Build))
        {
            WindowsRequirement.Refuse();
            return;
        }

        try
        {
            NativeProcessSecurity.HardenDllSearch();
            ThreadPool.GetMinThreads(out var workers, out var io);
            ThreadPool.SetMinThreads(Math.Max(workers, 32), Math.Max(io, 16));
            AppDomain.CurrentDomain.SetData("REGEX_DEFAULT_MATCH_TIMEOUT", TimeSpan.FromSeconds(5));

            try { SetCurrentProcessExplicitAppUserModelID(AppUserModelId); } catch { }

            Directory.CreateDirectory(AppInfo.Data);
            Environment.CurrentDirectory = AppInfo.Data;

            var options = RuneHostSession.TryParse(args, onWarning: msg => AppLog.Shared.Write(msg));
            if (options is { SpawnUi: false })
            {
                Environment.ExitCode = RuneHostSession.Run(options);
                return;
            }

            var instanceKey = AppInfo.OwnData
                ? "ExoCinema.Main." + Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(AppInfo.Data.ToLowerInvariant())))[..12]
                : "ExoCinema.Main";

            using var instance = Win32SingleInstance.Acquire(instanceKey);
            if (!instance.IsPrimary)
            {
                instance.TryForwardActivation(args);
                return;
            }

            options ??= new RuneHostSession.Options($"exo-cinema-rpc-{Environment.ProcessId}", SpawnUi: true, UiExecutableOverride: null, Launch: LaunchArgs.Parse(args));
            Environment.ExitCode = RuneHostSession.Run(options, instance);
        }
        catch (Exception ex)
        {
            AppCrash.Write("main", ex);
            throw;
        }
    }
}
