using System.Runtime.InteropServices;

namespace ExoCinema;

public static class NativeProcessSecurity
{
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetDllDirectory(string? pathName);

    public static bool HardenDllSearch()
    {
        try
        {
            return SetDllDirectory(string.Empty);
        }
        catch
        {
            return false;
        }
    }
}
