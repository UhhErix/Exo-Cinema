#![allow(dead_code)]

use cinema_rpc::{CinemaRpcClient, ViewportRect};
use std::sync::{Arc, Condvar, Mutex};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowSample {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f64,
    pub visible: bool,
    pub minimized: bool,
}

impl WindowSample {
    pub fn into_viewport(self, playing: bool) -> ViewportRect {
        ViewportRect {
            x: self.x,
            y: self.y,
            w: self.w.max(0),
            h: self.h.max(0),
            scale: if self.scale.is_finite() && self.scale > 0.0 {
                self.scale
            } else {
                1.0
            },
            playing,
            visible: self.visible,
            minimized: self.minimized,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ViewportTracker {
    last: Option<ViewportRect>,
}

impl ViewportTracker {
    pub fn reset(&mut self) {
        self.last = None;
    }

    pub fn diff(&mut self, next: ViewportRect) -> Option<ViewportRect> {
        if self.last == Some(next) {
            None
        } else {
            self.last = Some(next);
            Some(next)
        }
    }

    pub fn last(&self) -> Option<ViewportRect> {
        self.last
    }
}

struct BridgeState {
    rpc: Option<CinemaRpcClient>,
    tracker: ViewportTracker,
    playing: bool,
    pending: Option<ViewportRect>,
    last_sample: Option<WindowSample>,
    closed: bool,
}

pub struct ViewportBridge {
    state: Mutex<BridgeState>,
    wake: Condvar,
}

impl ViewportBridge {
    pub fn new() -> Arc<Self> {
        let bridge = Arc::new(Self {
            state: Mutex::new(BridgeState {
                rpc: None,
                tracker: ViewportTracker::default(),
                playing: false,
                pending: None,
                last_sample: None,
                closed: false,
            }),
            wake: Condvar::new(),
        });
        let worker = Arc::clone(&bridge);
        let _ = std::thread::Builder::new()
            .name("cinema-viewport-sync".into())
            .spawn(move || worker.run_sender());
        bridge
    }

    pub fn set_rpc(&self, rpc: Option<CinemaRpcClient>) {
        if let Ok(mut st) = self.state.lock() {
            st.rpc = rpc;
            st.tracker.reset();
            self.wake.notify_one();
        }
    }

    pub fn set_playing(&self, playing: bool) {
        if let Ok(mut st) = self.state.lock() {
            if st.playing == playing {
                return;
            }
            st.playing = playing;
            if let Some(sample) = st.last_sample
                && let Some(vp) = st.tracker.diff(sample.into_viewport(playing))
            {
                st.pending = Some(vp);
                self.wake.notify_one();
            }
        }
    }

    pub fn reset(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.tracker.reset();
        }
    }

    pub fn publish_sample(&self, sample: WindowSample) {
        let Ok(mut st) = self.state.lock() else {
            return;
        };
        st.last_sample = Some(sample);
        let next = sample.into_viewport(st.playing);
        if let Some(vp) = st.tracker.diff(next) {
            st.pending = Some(vp);
            self.wake.notify_one();
        }
    }

    pub fn shutdown(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.closed = true;
            st.pending = None;
            st.rpc = None;
            self.wake.notify_all();
        }
    }

    fn run_sender(self: Arc<Self>) {
        loop {
            let (vp, rpc) = {
                let Ok(mut st) = self.state.lock() else {
                    return;
                };
                while (st.pending.is_none() || st.rpc.is_none()) && !st.closed {
                    let Ok(guard) = self.wake.wait(st) else {
                        return;
                    };
                    st = guard;
                }
                if st.closed {
                    return;
                }
                (st.pending.take(), st.rpc.clone())
            };
            if let (Some(vp), Some(client)) = (vp, rpc) {
                let _ = client.send_viewport(vp);
            }
        }
    }
}

#[cfg(windows)]
const VIEWPORT_SUBCLASS_ID: usize = 0x4558_4356;

#[cfg(windows)]
pub fn install_window_hook(hwnd: u64, bridge: Arc<ViewportBridge>) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::Shell::SetWindowSubclass;

    if hwnd == 0 {
        return;
    }
    let raw = hwnd as HWND;
    let data = Arc::into_raw(bridge);
    unsafe {
        if SetWindowSubclass(
            raw,
            Some(viewport_subclass),
            VIEWPORT_SUBCLASS_ID,
            data as usize,
        ) == 0
        {
            drop(Arc::from_raw(data));
        }
    }
}

#[cfg(not(windows))]
pub fn install_window_hook(_hwnd: u64, _bridge: Arc<ViewportBridge>) {}

#[cfg(windows)]
unsafe extern "system" fn viewport_subclass(
    hwnd: windows_sys::Win32::Foundation::HWND,
    message: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
    subclass_id: usize,
    data: usize,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        WM_DPICHANGED, WM_MOVE, WM_NCDESTROY, WM_SHOWWINDOW, WM_SIZE, WM_WINDOWPOSCHANGED,
    };

    let ptr = data as *const ViewportBridge;
    if message == WM_NCDESTROY {
        unsafe {
            if RemoveWindowSubclass(hwnd, Some(viewport_subclass), subclass_id) != 0 {
                drop(Arc::from_raw(ptr));
            }
            return DefSubclassProc(hwnd, message, wparam, lparam);
        }
    }
    let result = unsafe { DefSubclassProc(hwnd, message, wparam, lparam) };
    if matches!(
        message,
        WM_WINDOWPOSCHANGED | WM_SIZE | WM_MOVE | WM_SHOWWINDOW | WM_DPICHANGED
    ) && let Some(sample) = sample_window(hwnd as u64)
    {
        unsafe {
            Arc::increment_strong_count(ptr);
            let bridge = Arc::from_raw(ptr);
            bridge.publish_sample(sample);
        }
    }
    result
}

#[cfg(windows)]
pub fn sample_window(hwnd: u64) -> Option<WindowSample> {
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClientRect, IsIconic, IsWindow, IsWindowVisible,
    };

    if hwnd == 0 {
        return None;
    }
    let raw = hwnd as HWND;
    unsafe {
        if IsWindow(raw) == 0 {
            return None;
        }
        let visible = IsWindowVisible(raw) != 0;
        let minimized = IsIconic(raw) != 0;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetClientRect(raw, &mut rect) == 0 {
            return None;
        }
        let mut origin = POINT {
            x: rect.left,
            y: rect.top,
        };
        if ClientToScreen(raw, &mut origin) == 0 {
            return None;
        }
        let dpi = GetDpiForWindow(raw);
        let scale = if dpi > 0 { dpi as f64 / 96.0 } else { 1.0 };
        Some(WindowSample {
            x: origin.x,
            y: origin.y,
            w: (rect.right - rect.left).max(0),
            h: (rect.bottom - rect.top).max(0),
            scale,
            visible,
            minimized,
        })
    }
}

#[cfg(not(windows))]
pub fn sample_window(_hwnd: u64) -> Option<WindowSample> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_tracker_emits_only_on_change() {
        let mut tracker = ViewportTracker::default();
        let sample = WindowSample {
            x: 120,
            y: 80,
            w: 1920,
            h: 1080,
            scale: 1.5,
            visible: true,
            minimized: false,
        };
        let first = sample.into_viewport(true);
        assert_eq!(tracker.diff(first), Some(first));
        assert_eq!(tracker.diff(first), None);

        let moved = WindowSample { x: 200, ..sample }.into_viewport(true);
        assert_eq!(tracker.diff(moved), Some(moved));

        let stopped = WindowSample { x: 200, ..sample }.into_viewport(false);
        assert_eq!(tracker.diff(stopped), Some(stopped));
    }

    #[test]
    fn invalid_scale_and_negative_dims_are_clamped() {
        let sample = WindowSample {
            x: 0,
            y: 0,
            w: -10,
            h: -5,
            scale: f64::NAN,
            visible: true,
            minimized: false,
        };
        let vp = sample.into_viewport(false);
        assert_eq!(vp.w, 0);
        assert_eq!(vp.h, 0);
        assert_eq!(vp.scale, 1.0);
    }

    #[test]
    fn viewport_bridge_coalesces_without_rpc() {
        let bridge = ViewportBridge::new();
        bridge.set_playing(true);
        bridge.publish_sample(WindowSample {
            x: 10,
            y: 20,
            w: 1280,
            h: 720,
            scale: 1.0,
            visible: true,
            minimized: false,
        });
        bridge.publish_sample(WindowSample {
            x: 10,
            y: 20,
            w: 1280,
            h: 720,
            scale: 1.0,
            visible: true,
            minimized: false,
        });
        bridge.shutdown();
    }

    #[test]
    fn zero_hwnd_returns_none() {
        assert_eq!(sample_window(0), None);
    }
}
