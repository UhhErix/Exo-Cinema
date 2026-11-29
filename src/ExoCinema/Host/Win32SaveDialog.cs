using System.Runtime.InteropServices;

namespace ExoCinema.Host;

internal static class Win32SaveDialog
{
    private const int MaxFileChars = 32768;
    private const uint OfnOverwritePrompt = 0x00000002;
    private const uint OfnNoChangeDir = 0x00000008;
    private const uint OfnPathMustExist = 0x00000800;

    internal static Task<string?> PickJsonSavePathAsync(IntPtr ownerHwnd, string suggestedFileName, string? initialDir = null)
    {
        var tcs = new TaskCompletionSource<string?>(TaskCreationOptions.RunContinuationsAsynchronously);
        var thread = new Thread(() =>
        {
            try
            {
                tcs.TrySetResult(PickJsonSavePath(ownerHwnd, suggestedFileName, initialDir));
            }
            catch (Exception ex)
            {
                tcs.TrySetException(ex);
            }
        })
        {
            IsBackground = true,
            Name = "Exo Cinema Save Dialog",
        };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        return tcs.Task;
    }

    internal static string? PickJsonSavePath(IntPtr ownerHwnd, string suggestedFileName, string? initialDir = null)
    {
        var dir = string.IsNullOrWhiteSpace(initialDir)
            ? Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments)
            : initialDir;
        var initialName = suggestedFileName.EndsWith(".json", StringComparison.OrdinalIgnoreCase)
            ? suggestedFileName
            : suggestedFileName + ".json";

        var buffer = Marshal.AllocHGlobal(MaxFileChars * 2);
        try
        {
            var chars = new char[MaxFileChars];
            initialName.CopyTo(0, chars, 0, Math.Min(initialName.Length, MaxFileChars - 1));
            Marshal.Copy(chars, 0, buffer, MaxFileChars);

            var ofn = new OpenFileNameW
            {
                StructSize = Marshal.SizeOf<OpenFileNameW>(),
                HwndOwner = ownerHwnd,
                Filter = "JSON Files (*.json)\0*.json\0All Files (*.*)\0*.*\0\0",
                FilterIndex = 1,
                File = buffer,
                MaxFile = MaxFileChars,
                InitialDir = Directory.Exists(dir) ? dir : null,
                Title = "Export Exo account data",
                Flags = OfnOverwritePrompt | OfnPathMustExist | OfnNoChangeDir,
                DefExt = "json",
            };

            if (!GetSaveFileNameW(ref ofn)) return null;
            var path = Marshal.PtrToStringUni(buffer);
            return string.IsNullOrWhiteSpace(path) ? null : path;
        }
        finally
        {
            Marshal.FreeHGlobal(buffer);
        }
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct OpenFileNameW
    {
        public int StructSize;
        public IntPtr HwndOwner;
        public IntPtr Instance;
        public string? Filter;
        public IntPtr CustomFilter;
        public int MaxCustFilter;
        public int FilterIndex;
        public IntPtr File;
        public int MaxFile;
        public IntPtr FileTitle;
        public int MaxFileTitle;
        public string? InitialDir;
        public string? Title;
        public uint Flags;
        public ushort FileOffset;
        public ushort FileExtension;
        public string? DefExt;
        public IntPtr CustData;
        public IntPtr Hook;
        public string? TemplateName;
        public IntPtr PvReserved;
        public int DwReserved;
        public uint FlagsEx;
    }

    [DllImport("comdlg32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetSaveFileNameW(ref OpenFileNameW ofn);
}
