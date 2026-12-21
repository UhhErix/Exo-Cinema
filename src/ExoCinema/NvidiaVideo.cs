using System.Runtime.InteropServices;

namespace ExoCinema;

/// <summary>
/// Whether NVIDIA's RTX Video Super Resolution and RTX Video HDR are on, read the way Exo Launcher reads them (its
/// Helpers/NvidiaVideo.cs, from NVIDIA Control Panel's own calls): NvAPI_GetVideoStateEx 0x0B6EF8B9 with a 0x80-byte
/// struct, version 0x10080, the component at 4 (29 Super resolution, 30 HDR); supported is flags@0xC bit 0, on is
/// enable@0x10, the value is lastValueSet@0x58 (Super resolution's quality 1-4, 5 Auto; HDR any value but 0).
/// The settings are global and Exo Launcher's to change (PC › Display): Exo Cinema only reads them, never writes them.
/// </summary>
internal static unsafe class NvidiaVideo
{
    private const int SuperResolution = 29, VideoHdr = 30;
    private static readonly Lock Gate = new();
    private static bool? _available;
    private static delegate* unmanaged[Cdecl]<nint, byte*, int> _getVideoStateEx;
    private static delegate* unmanaged[Cdecl]<uint, nint*, int> _enumDisplay;
    private static delegate* unmanaged[Cdecl]<byte*, nint*, int> _byName;

    [DllImport("nvapi64.dll", EntryPoint = "nvapi_QueryInterface", CallingConvention = CallingConvention.Cdecl)]
    private static extern nint QueryInterface(uint id);

    /// <summary>Super resolution's setting: 0 off, 1-4 quality, 5 Auto; null without an NVIDIA driver that has it.</summary>
    public static int? SuperResolutionSetting() => Setting(SuperResolution);

    /// <summary>
    /// RTX Video HDR's switch: true on, false off, null without an NVIDIA driver that has it (551.23 and later, RTX cards).
    /// The driver's processor turns SDR into HDR even with the switch off when a player asks (seen on an RTX 3070 with
    /// 621.24), so the switch is the user's say, not the driver's limit: off, Exo Cinema doesn't ask.
    /// </summary>
    public static bool? VideoHdrOn() => Setting(VideoHdr) is { } value ? value != 0 : null;

    private static int? Setting(int component)
    {
        lock (Gate)
        {
            try
            {
                if (!Available() || _getVideoStateEx is null || AnyDisplay() is not { } handle) return null;
                var data = stackalloc byte[0x80];
                new Span<byte>(data, 0x80).Clear();
                *(uint*)data = 0x10080;
                *(uint*)(data + 4) = (uint)component;
                if (_getVideoStateEx(handle, data) != 0 || (*(uint*)(data + 0xC) & 1) == 0) return null;
                return *(int*)(data + 0x10) == 0 ? 0 : *(int*)(data + 0x58);
            }
            catch (Exception e) when (e is DllNotFoundException or EntryPointNotFoundException or BadImageFormatException or SEHException) { return null; }
        }
    }

    private static bool Available()
    {
        if (_available is { } known) return known;
        try
        {
            var init = (delegate* unmanaged[Cdecl]<int>)QueryInterface(0x0150E828);
            if (init is not null && init() == 0)
            {
                _getVideoStateEx = (delegate* unmanaged[Cdecl]<nint, byte*, int>)QueryInterface(0x0B6EF8B9);
                _enumDisplay = (delegate* unmanaged[Cdecl]<uint, nint*, int>)QueryInterface(0x9ABDD40D);
                _byName = (delegate* unmanaged[Cdecl]<byte*, nint*, int>)QueryInterface(0x35C29134);
                _available = _getVideoStateEx is not null;
            }
            else
            {
                _available = false;
            }
        }
        catch (Exception e) when (e is DllNotFoundException or EntryPointNotFoundException or BadImageFormatException or SEHException) { _available = false; }
        return _available.Value;
    }

    // The setting is global, so any screen on the NVIDIA card will do.
    private static nint? AnyDisplay()
    {
        nint handle = 0;
        if (_enumDisplay is not null && _enumDisplay(0, &handle) == 0 && handle != 0) return handle;
        if (_byName is null) return null;
        Span<byte> name = stackalloc byte[16];
        "\\\\.\\DISPLAY"u8.CopyTo(name);
        for (var i = 1; i <= 16; i++)
        {
            var pos = 11;
            if (i >= 10)
            {
                name[pos++] = (byte)('0' + (i / 10));
                name[pos++] = (byte)('0' + (i % 10));
            }
            else
            {
                name[pos++] = (byte)('0' + i);
            }
            name[pos] = 0;
            handle = 0;
            fixed (byte* text = name)
                if (_byName(text, &handle) == 0 && handle != 0) return handle;
        }
        return null;
    }
}
