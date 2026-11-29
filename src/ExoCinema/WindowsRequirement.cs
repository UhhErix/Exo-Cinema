using System.Runtime.InteropServices;

namespace ExoCinema;

internal static class WindowsRequirement
{
    internal const int MinimumBuild = 22000;

    internal static bool Supports(int build) => build >= MinimumBuild;

    internal static void Refuse() => MessageBoxW(IntPtr.Zero, "Exo Cinema needs Windows 11.", "Exo Cinema", 0x10);

    [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "MessageBoxW")]
    private static extern int MessageBoxW(IntPtr owner, string text, string caption, uint type);
}
