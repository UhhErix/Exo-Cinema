using System.Runtime.InteropServices;

namespace ExoCinema.Host;

internal readonly record struct ViewportState(
    IntPtr RuneHwnd,
    int X,
    int Y,
    int Width,
    int Height,
    bool Playing,
    bool Visible,
    bool Minimized);

internal interface IVideoUnderlay : IDisposable
{
    IntPtr Hwnd { get; }
    ViewportState LastViewport { get; }
    bool IsShown { get; }
    void SyncViewport(IntPtr runeHwnd, int x, int y, int w, int h, bool playing, bool visible, bool minimized);
    void Hide();
}

internal sealed class VideoUnderlayWindow : IVideoUnderlay
{
    private const string WindowClassName = "ExoCinemaVideoUnderlay";
    private const uint WsPopup = 0x80000000;
    private const uint WsClipSiblings = 0x04000000;
    private const uint WsExToolWindow = 0x00000080;
    private const uint WsExNoActivate = 0x08000000;
    private const uint SwpNoSize = 0x0001;
    private const uint SwpNoMove = 0x0002;
    private const uint SwpNoZOrder = 0x0004;
    private const uint SwpNoActivate = 0x0010;
    private const uint SwpShowWindow = 0x0040;
    private const uint SwpAsyncWindowPos = 0x4000;
    private const int SwHide = 0;
    private const int BlackBrush = 4;

    private static readonly Lock ClassGate = new();
    private static bool _classRegistered;
    private static WndProcDelegate? _wndProc;

    private readonly Action<IntPtr, IntPtr, int, int, int, int, uint> _setWindowPos;
    private readonly Action<IntPtr, int> _showWindow;
    private readonly Action<IntPtr> _destroyWindow;
    private IntPtr _hwnd;
    private ViewportState _lastViewport;
    private volatile bool _isShown;

    public IntPtr Hwnd => Volatile.Read(ref _hwnd);
    public ViewportState LastViewport => _lastViewport;
    public bool IsShown => _isShown;

    private VideoUnderlayWindow(
        IntPtr hwnd,
        Action<IntPtr, IntPtr, int, int, int, int, uint> setWindowPos,
        Action<IntPtr, int> showWindow,
        Action<IntPtr> destroyWindow)
    {
        _hwnd = hwnd;
        _setWindowPos = setWindowPos;
        _showWindow = showWindow;
        _destroyWindow = destroyWindow;
    }

    internal static VideoUnderlayWindow CreateOnCurrentThread()
    {
        EnsureClassRegistered();
        var hInstance = GetModuleHandleW(null);
        var hwnd = CreateWindowExW(
            WsExToolWindow | WsExNoActivate,
            WindowClassName,
            "",
            WsPopup | WsClipSiblings,
            0,
            0,
            1,
            1,
            IntPtr.Zero,
            IntPtr.Zero,
            hInstance,
            IntPtr.Zero);
        if (hwnd == IntPtr.Zero)
            throw new InvalidOperationException($"CreateWindowExW failed for video underlay ({Marshal.GetLastWin32Error()}).");
        return new VideoUnderlayWindow(
            hwnd,
            (h, after, x, y, w, height, flags) => SetWindowPos(h, after, x, y, w, height, flags),
            (h, cmd) => ShowWindow(h, cmd),
            h => DestroyWindow(h));
    }

    internal static VideoUnderlayWindow CreateForTest(
        IntPtr fakeHwnd,
        Action<IntPtr, IntPtr, int, int, int, int, uint> setWindowPos,
        Action<IntPtr, int> showWindow,
        Action<IntPtr>? destroyWindow = null) =>
        new(fakeHwnd, setWindowPos, showWindow, destroyWindow ?? (_ => { }));

    internal static bool ShouldShow(ViewportState state) =>
        state.Playing && state.Visible && !state.Minimized && state.Width > 0 && state.Height > 0;

    internal static bool ShouldShow(int x, int y, int w, int h, bool playing, bool visible, bool minimized)
    {
        _ = x;
        _ = y;
        return playing && visible && !minimized && w > 0 && h > 0;
    }

    public void SyncViewport(IntPtr runeHwnd, int x, int y, int w, int h, bool playing, bool visible, bool minimized)
    {
        var hwnd = Volatile.Read(ref _hwnd);
        var prev = _lastViewport;
        var wasShown = _isShown;
        var state = new ViewportState(runeHwnd, x, y, w, h, playing, visible, minimized);
        _lastViewport = state;
        if (hwnd == IntPtr.Zero) return;

        if (ShouldShow(state))
        {
            if (wasShown && prev.RuneHwnd == runeHwnd && prev.X == x && prev.Y == y && prev.Width == w && prev.Height == h)
                return;
            var flags = SwpNoActivate | SwpAsyncWindowPos;
            if (!wasShown) flags |= SwpShowWindow;
            if (wasShown && prev.X == x && prev.Y == y) flags |= SwpNoMove;
            if (wasShown && prev.Width == w && prev.Height == h) flags |= SwpNoSize;
            var insertAfter = runeHwnd;
            if (insertAfter == IntPtr.Zero) flags |= SwpNoZOrder;
            _setWindowPos(hwnd, insertAfter, x, y, w, h, flags);
            _isShown = true;
        }
        else if (wasShown)
        {
            _showWindow(hwnd, SwHide);
            _isShown = false;
        }
    }

    public void Hide()
    {
        var hwnd = Volatile.Read(ref _hwnd);
        _isShown = false;
        if (hwnd != IntPtr.Zero) _showWindow(hwnd, SwHide);
    }

    public void Dispose()
    {
        var hwnd = Interlocked.Exchange(ref _hwnd, IntPtr.Zero);
        _isShown = false;
        if (hwnd != IntPtr.Zero) _destroyWindow(hwnd);
    }

    private static void EnsureClassRegistered()
    {
        lock (ClassGate)
        {
            if (_classRegistered) return;
            _wndProc = ClassProc;
            var wc = new WndClassExW
            {
                Size = (uint)Marshal.SizeOf<WndClassExW>(),
                WndProc = Marshal.GetFunctionPointerForDelegate(_wndProc),
                Instance = GetModuleHandleW(null),
                Background = GetStockObject(BlackBrush),
                ClassName = WindowClassName,
            };
            if (RegisterClassExW(ref wc) == 0 && Marshal.GetLastWin32Error() != 1410)
                throw new InvalidOperationException($"RegisterClassExW failed for the video underlay ({Marshal.GetLastWin32Error()}).");
            _classRegistered = true;
        }
    }

    private delegate IntPtr WndProcDelegate(IntPtr hwnd, uint msg, IntPtr wParam, IntPtr lParam);

    private const uint WmNcHitTest = 0x0084;

    private static IntPtr ClassProc(IntPtr hwnd, uint msg, IntPtr wParam, IntPtr lParam)
    {
        if (msg == WmNcHitTest) return new IntPtr(-1);
        return DefWindowProcW(hwnd, msg, wParam, lParam);
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct WndClassExW
    {
        public uint Size;
        public uint Style;
        public IntPtr WndProc;
        public int ClassExtra;
        public int WindowExtra;
        public IntPtr Instance;
        public IntPtr Icon;
        public IntPtr Cursor;
        public IntPtr Background;
        public string? MenuName;
        public string ClassName;
        public IntPtr IconSm;
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr GetModuleHandleW(string? moduleName);

    [DllImport("gdi32.dll")]
    private static extern IntPtr GetStockObject(int fnObject);

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern ushort RegisterClassExW(ref WndClassExW lpwcx);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr DefWindowProcW(IntPtr hwnd, uint msg, IntPtr wParam, IntPtr lParam);

    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern IntPtr CreateWindowExW(
        uint exStyle,
        string className,
        string windowName,
        uint style,
        int x,
        int y,
        int width,
        int height,
        IntPtr parent,
        IntPtr menu,
        IntPtr instance,
        IntPtr param);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int cx, int cy, uint flags);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool ShowWindow(IntPtr hwnd, int cmd);

    [DllImport("user32.dll")]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool DestroyWindow(IntPtr hwnd);
}
