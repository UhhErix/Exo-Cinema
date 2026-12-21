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
        Updates.UpdatePicture.Capture();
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

            var normalizedArgs = new string[args.Length];
            for (var i = 0; i < args.Length; i++)
            {
                var a = args[i];
                if (a.Length > 0 && a[0] != '-' && !a.Contains("://", StringComparison.Ordinal) && !Path.IsPathRooted(a) && File.Exists(a))
                    normalizedArgs[i] = Path.GetFullPath(a);
                else
                    normalizedArgs[i] = a;
            }

            Directory.CreateDirectory(AppInfo.Data);
            Environment.CurrentDirectory = AppInfo.Data;

            var options = RuneHostSession.TryParse(normalizedArgs, onWarning: msg => AppLog.Shared.Write(msg));
            if (options is { SpawnUi: false })
            {
                Environment.ExitCode = RuneHostSession.Run(options);
                return;
            }

            var dataKey = Path.TrimEndingDirectorySeparator(Path.GetFullPath(AppInfo.Data)).ToLowerInvariant();
            var instanceKey = AppInfo.OwnData
                ? "ExoCinema.Main." + Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(dataKey)))[..12]
                : "ExoCinema.Main";

            using var instance = Win32SingleInstance.Acquire(instanceKey);
            if (!instance.IsPrimary)
            {
                instance.TryForwardActivation(normalizedArgs);
                return;
            }

            options ??= new RuneHostSession.Options($"exo-cinema-rpc-{Environment.ProcessId}", SpawnUi: true, UiExecutableOverride: null, Launch: LaunchArgs.Parse(normalizedArgs));
            Environment.ExitCode = RuneHostSession.Run(options, instance);
        }
        catch (Exception ex)
        {
            AppCrash.Write("main", ex);
            throw;
        }
    }
}
