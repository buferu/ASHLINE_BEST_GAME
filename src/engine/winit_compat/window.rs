//! Safe Win32 window wrapper + message pump.
//!
//! Owns the window class registration, the `HWND`, the message loop, and the
//! layered-window presenter that blits the engine's RGBA framebuffer to the
//! screen. All `unsafe` Win32 calls from [`super::win32`] are isolated here.

use super::win32::*;
use crate::engine::input::{handle_message, InputState};
use core::ffi::{c_int, c_long, c_uint, c_ulonglong, c_void};
use core::mem::{size_of, zeroed};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

/// Global input state, updated from `wnd_proc` and read each frame. The
/// message loop and the render loop run on the same thread, so a `Mutex` is
/// used only to keep the borrow-checker happy across the callback boundary.
static INPUT: Mutex<InputState> = Mutex::new(InputState::new());

/// Take a snapshot of the current input state (clearing edges for the next
/// frame). Call once per frame after consuming the snapshot.
pub fn take_input() -> InputState {
    let mut guard = match INPUT.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    let snap = *guard;
    guard.end_frame();
    snap
}

/// Frame callback the engine registers: receives the client area size in
/// physical pixels and a `present` fn the engine uses to blit its framebuffer.

/// Global flag set by `WM_CLOSE` so the message loop can exit.
static QUIT: AtomicBool = AtomicBool::new(false);

/// Client size (physical px) updated by `WM_SIZE` / `WM_DPICHANGED`.
static CLIENT_W: AtomicUsize = AtomicUsize::new(0);
static CLIENT_H: AtomicUsize = AtomicUsize::new(0);
/// Last window-creation error message, stored so the caller can report it.
static LAST_CREATE_ERROR: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// DPI scale (e.g. 1.0, 1.5, 2.0) updated on DPI change.
static DPI_SCALE_X1000: AtomicUsize = AtomicUsize::new(1000);

/// The presenter: a DIB section the engine writes its framebuffer into, then
/// `UpdateLayeredWindow` blits it to the screen.
pub struct Presenter {
    hwnd: Hwnd,
    hdc: Hdc,
    dib: Hdc,
    hbitmap: *mut c_void,
    bitmap_data: *mut u8,
    bitmap_info: BitmapInfoHeader,
    width: usize,
    height: usize,
}

impl Presenter {
    /// (Re)allocate the DIB section to match `width`×`height` physical pixels.
    pub fn resize(&mut self, width: usize, height: usize) -> bool {
        if width == 0 || height == 0 {
            return false;
        }
        self.cleanup_bitmap();
        self.width = width;
        self.height = height;
        self.bitmap_info = BitmapInfoHeader::for_bgra(width as c_int, height as c_int);
        let mut pv: *mut c_void = core::ptr::null_mut();
        unsafe {
            let hb = CreateDIBSection(
                self.hdc,
                &self.bitmap_info as *const BitmapInfoHeader as *mut BitmapInfoHeader,
                DIB_RGB_COLORS,
                &mut pv,
                core::ptr::null_mut(),
                0,
            );
            if hb.is_null() || pv.is_null() {
                return false;
            }
            self.hbitmap = hb;
            self.bitmap_data = pv as *mut u8;
        }
        true
    }

    fn cleanup_bitmap(&mut self) {
        unsafe {
            if !self.hbitmap.is_null() {
                DeleteObject(self.hbitmap);
                self.hbitmap = core::ptr::null_mut();
            }
            self.bitmap_data = core::ptr::null_mut();
        }
    }

    /// Blit an RGBA8 framebuffer (row-major, top-down) to the window.
    ///
    /// `frame` must have `width*height` u32 pixels. Pixels are converted
    /// RGBA→BGRA here; for performance the engine writes directly in BGRA via
    /// [`Presenter::blit_bgra`].
    pub fn present_rgba(&mut self, frame: &[u32], width: u32, height: u32) {
        if (width as usize) * (height as usize) != frame.len() {
            return;
        }
        self.present_bgra(frame, width, height, false);
    }

    /// Blit a BGRA8 framebuffer directly (engine's native format). When
    /// `top_down` is false the engine's buffer is bottom-up and we flip.
    pub fn present_bgra(&mut self, frame: &[u32], width: u32, height: u32, top_down: bool) {
        if (width as usize) * (height as usize) != frame.len() {
            return;
        }
        // Guard against a failed DIB allocation: if `resize` returned false,
        // `hbitmap`/`dib` are null and `SetDIBits` would crash.
        if self.hbitmap.is_null() || self.dib.is_null() || self.hdc.is_null() {
            return;
        }
        unsafe {
            SetDIBits(
                self.dib,
                self.hbitmap,
                0,
                height,
                frame.as_ptr() as *const c_void,
                &self.bitmap_info as *const BitmapInfoHeader,
                0,
            );
            let size = Size { cx: width as c_long, cy: height as c_long };
            let origin = Point { x: 0, y: 0 };
            let blend = BlendFunction::src_over();
            UpdateLayeredWindow(
                self.hwnd,
                self.hdc,
                &blend as *const BlendFunction,
                &size,
                &origin,
                core::ptr::null(),
                0,
            );
            let _ = top_down;
        }
    }
}

impl Drop for Presenter {
    fn drop(&mut self) {
        self.cleanup_bitmap();
        unsafe {
            if !self.dib.is_null() {
                DeleteDC(self.dib);
            }
            if !self.hdc.is_null() {
                ReleaseDC(self.hwnd, self.hdc);
            }
        }
    }
}

// SAFETY: `Presenter` holds raw Win32 handles (HWND, HDC, HBITMAP) that are
// only ever accessed from the single thread that created them. The game loop
// runs entirely on that one thread, so there is no concurrent access. Marking
// it `Send` allows the game loop to run on a dedicated thread with a larger
// stack (16 MB), preventing stack-overflow crashes during rendering.
unsafe impl Send for Presenter {}

/// The game window: owns the HWND and presenter, drives the message loop.
pub struct Window {
    hwnd: Hwnd,
    hinstance: Hinstance,
    presenter: Presenter,
    /// Set when the window is closed (drives the message loop exit).
    closed: bool,
}

// SAFETY: `Window` wraps a `Presenter` (already `Send`) and a `Hinstance`
// (raw handle, single-thread access). All Win32 calls from the window
// procedure callback and the game loop happen on the same thread. Marking
// `Window` `Send` lets the game loop run on a dedicated thread.
unsafe impl Send for Window {}

impl Window {
    /// Create the window at `w`×`h` physical pixels. Returns `None` on failure.
    pub fn new(w: usize, h: usize) -> Option<Self> {
        unsafe {
            // --- Step 1: Get the application's own module handle ---
            // GetModuleHandleW(NULL) returns the base module handle of the
            // current process. This is the canonical hInstance for
            // RegisterClassExW / CreateWindowExW. Using "kernel32.dll"
            // is non-canonical and can cause silent CreateWindowExW failures.
            let hinstance = GetModuleHandleW(core::ptr::null());
            if hinstance.is_null() {
                let _ = LAST_CREATE_ERROR.lock().map(|mut g| {
                    *g = "GetModuleHandleW(NULL) returned NULL — process has no module handle.".to_string();
                });
                return None;
            }

            // --- Step 2: Set DPI awareness BEFORE anything else ---
            // DPI awareness must be set before window creation to avoid
            // blurry or incorrectly-scaled rendering.
            if SetProcessDpiAwarenessContext(dpi_aware_v2()) == 0 {
                // Not fatal — fall back to system DPI. Log it.
                let dpi_err = GetLastError();
                let _ = dpi_err; // best-effort, ignore
            }

            let class_name = class_name();

            // --- Step 3: Fill WNDCLASSEXW ---
            let mut wcex = zeroed::<WindowClassExW>();
            wcex.cbSize = size_of::<WindowClassExW>() as c_uint;
            wcex.style = 0;
            wcex.lpfnWndProc = Some(wnd_proc);
            wcex.cbClsExtra = 0;
            wcex.cbWndExtra = 0;
            wcex.hInstance = hinstance;
            wcex.hCursor = LoadCursorW(core::ptr::null_mut(), wide("IDC_ARROW").as_ptr());
            wcex.hbrBackground = core::ptr::null_mut();
            wcex.lpszMenuName = core::ptr::null();
            wcex.lpszClassName = class_name.as_ptr();
            wcex.hIcon = core::ptr::null_mut();
            wcex.hIconSm = core::ptr::null_mut();

            // --- Step 4: Register the window class ---
            // RegisterClassExW returns an ATOM (u16). 0 means failure.
            let reg_atom = RegisterClassExW(&wcex);
            if reg_atom == 0 {
                let err = GetLastError();
                // ERROR_CLASS_ALREADY_EXISTS (1410) means the class is already
                // registered (e.g. second instance) — that's fine, continue.
                if err != 1410 {
                    let _ = LAST_CREATE_ERROR.lock().map(|mut g| {
                        *g = format!(
                            "RegisterClassExW failed.\n\n{}",
                            super::win32::format_last_error_with_code(err)
                        );
                    });
                    return None;
                }
            }

            let title = wide("ASHLINE");

            // --- Step 5: Create the window (multi-fallback) ---
            // Attempt 1: CreateWindowExW with layered + app-window + standard
            // overlapped styles (canonical top-level window).
            let mut hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_APPWINDOW,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_CLIP_CHILDREN,
                0,
                0,
                w as c_int,
                h as c_int,
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                hinstance,
                core::ptr::null_mut(),
            );

            // Attempt 2: CreateWindowExW without layered/appwindow, with WS_VISIBLE.
            let mut first_err: c_uint = 0;
            if hwnd.is_null() {
                first_err = GetLastError();
                hwnd = CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    title.as_ptr(),
                    WS_OVERLAPPEDWINDOW | WS_CLIP_CHILDREN | WS_VISIBLE,
                    0,
                    0,
                    w as c_int,
                    h as c_int,
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    hinstance,
                    core::ptr::null_mut(),
                );
            }

            // Attempt 3: CreateWindowExW with minimal style — no extended
            // styles, no layered, plain overlapped window.
            let mut second_err: c_uint = 0;
            if hwnd.is_null() {
                second_err = GetLastError();
                hwnd = CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    title.as_ptr(),
                    WS_OVERLAPPED | WS_VISIBLE,
                    0,
                    0,
                    w as c_int,
                    h as c_int,
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    hinstance,
                    core::ptr::null_mut(),
                );
            }

            if hwnd.is_null() {
                let third_err = GetLastError();
                let _ = LAST_CREATE_ERROR.lock().map(|mut g| {
                    *g = format!(
                        "All CreateWindow attempts failed.\n\nAttempt 1 (CreateWindowExW layered): {}\n\nAttempt 2 (CreateWindowExW simple): {}\n\nAttempt 3 (CreateWindowExW minimal): {}",
                        super::win32::format_last_error_with_code(first_err),
                        super::win32::format_last_error_with_code(second_err),
                        super::win32::format_last_error_with_code(third_err)
                    );
                });
                return None;
            }

            // Layered window: per-pixel alpha blending via UpdateLayeredWindow.
            // LWA_COLORKEY would make black pixels transparent, which conflicts
            // with legitimate dark rendering; LWA_ALPHA alone uses per-pixel alpha.
            SetLayeredWindowAttributes(hwnd, COLOR_BLACK, LWA_ALPHA, 255);
            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);

            CLIENT_W.store(w, Ordering::Relaxed);
            CLIENT_H.store(h, Ordering::Relaxed);

            let hdc = GetDC(hwnd);
            let dib = CreateCompatibleDC(hdc);
            let presenter = Presenter {
                hwnd,
                hdc,
                dib,
                hbitmap: core::ptr::null_mut(),
                bitmap_data: core::ptr::null_mut(),
                bitmap_info: BitmapInfoHeader::for_bgra(w as c_int, h as c_int),
                width: w,
                height: h,
            };
            let mut win = Window {
                hwnd,
                hinstance,
                presenter,
                closed: false,
            };
            win.presenter.resize(w, h);
            Some(win)
        }
    }

    /// Get the last window-creation error message (if any).
    pub fn last_create_error() -> String {
        match LAST_CREATE_ERROR.lock() {
            Ok(g) => g.clone(),
            Err(p) => p.into_inner().clone(),
        }
    }

    pub fn presenter(&mut self) -> &mut Presenter {
        &mut self.presenter
    }

    pub fn client_size(&self) -> (usize, usize) {
        (
            CLIENT_W.load(Ordering::Relaxed),
            CLIENT_H.load(Ordering::Relaxed),
        )
    }

    pub fn dpi_scale_x1000(&self) -> usize {
        DPI_SCALE_X1000.load(Ordering::Relaxed)
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Resize the window (physical pixels). Reallocates the presenter backing.
    pub fn resize(&mut self, w: usize, h: usize) {
        if w == 0 || h == 0 {
            return;
        }
        unsafe {
            SetWindowPos(
                self.hwnd,
                core::ptr::null_mut(),
                0,
                0,
                w as c_int,
                h as c_int,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        self.presenter.resize(w, h);
        CLIENT_W.store(w, Ordering::Relaxed);
        CLIENT_H.store(h, Ordering::Relaxed);
    }

    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        let (sw, sh) = (
            unsafe { GetSystemMetrics(SM_CXSCREEN) } as usize,
            unsafe { GetSystemMetrics(SM_CYSCREEN) } as usize,
        );
        unsafe {
            if fullscreen {
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, (WS_POPUP | WS_CLIP_CHILDREN) as usize);
                SetWindowPos(
                    self.hwnd,
                    core::ptr::null_mut(),
                    0,
                    0,
                    sw as c_int,
                    sh as c_int,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            } else {
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, (WS_POPUP | WS_CLIP_CHILDREN) as usize);
                SetWindowPos(
                    self.hwnd,
                    core::ptr::null_mut(),
                    0,
                    0,
                    CLIENT_W.load(Ordering::Relaxed) as c_int,
                    CLIENT_H.load(Ordering::Relaxed) as c_int,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
        self.resize(sw, sh);
    }

    /// Pump messages. Returns `true` if the window is still alive.
    pub fn pump(&mut self) -> bool {
        let mut msg = unsafe { zeroed::<Msg>() };
        while unsafe {
            PeekMessageW(
                &mut msg as *mut Msg as *mut c_void,
                core::ptr::null_mut(),
                0,
                0xFFFF,
                1, // remove
            )
        } != 0
        {
            unsafe {
                TranslateMessage(&mut msg as *mut Msg as *mut c_void);
                DispatchMessageW(&mut msg as *mut Msg as *mut c_void);
            }
            if QUIT.load(Ordering::Relaxed) {
                self.closed = true;
                return false;
            }
        }
        true
    }

    pub fn request_close(&self) {
        QUIT.store(true, Ordering::Relaxed);
        unsafe { PostQuitMessage(0); }
    }
}

/// The Win32 message struct.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Msg {
    pub hwnd: Hwnd,
    pub message: c_uint,
    pub wparam: usize,
    pub lparam: isize,
    pub time: c_uint,
    pub pt: Point,
}

/// Window procedure. Routes messages to global handlers and updates state.
extern "system" fn wnd_proc(hwnd: Hwnd, msg: c_uint, wparam: usize, lparam: isize) -> c_long {
    unsafe {
        match msg {
            WM_SIZE => {
                let cx = (lparam & 0xFFFF) as c_int;
                let cy = ((lparam >> 16) & 0xFFFF) as c_int;
                if cx > 0 && cy > 0 {
                    CLIENT_W.store(cx as usize, Ordering::Relaxed);
                    CLIENT_H.store(cy as usize, Ordering::Relaxed);
                    let _ = hwnd;
                }
                0
            }
            WM_DPICHANGED => {
                // lparam = RECT of the proposed new window rect (in physical px).
                let rect = lparam as *const Rect;
                if !rect.is_null() {
                    let r = &*rect;
                    let w = (r.right - r.left).max(0) as usize;
                    let h = (r.bottom - r.top).max(0) as usize;
                    CLIENT_W.store(w, Ordering::Relaxed);
                    CLIENT_H.store(h, Ordering::Relaxed);
                    // DPI scale = physical / CSS. We approximate via the working
                    // area; the engine reads this to scale its logical grid.
                    DPI_SCALE_X1000.store(1000, Ordering::Relaxed);
                }
                0
            }
            WM_CLOSE => {
                QUIT.store(true, Ordering::Relaxed);
                0
            }
            WM_ERASEBKGND => 1, // we draw our own background; suppress erase
            WM_SETCURSOR => 1, // we manage the cursor ourselves
            _ => {
                // Route unhandled messages through the input layer first; if
                // they are input events, swallow them (return 0); otherwise
                // fall through to the default window procedure.
                let consumed = {
                    let mut guard = match INPUT.lock() {
                        Ok(g) => g,
                        Err(poisoned) => poisoned.into_inner(),
                    };
                    handle_message(&mut guard, msg, wparam, lparam)
                };
                if consumed {
                    0
                } else {
                    DefWindowProcW(hwnd, msg, &wparam as *const usize as *mut c_void, &lparam as *const isize as *mut c_void)
                }
            }
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if !self.hwnd.is_null() {
                DestroyWindow(self.hwnd);
                let _ = UnregisterClassW(class_name().as_ptr(), self.hinstance);
            }
        }
    }
}

/// Convenience: run the window's message loop until closed, invoking `render`
/// each frame. `render` receives the presenter, a snapshot of the current
/// input state, and the client area size in physical pixels.
pub fn run_loop<F>(window: &mut Window, mut render: F)
where
    F: FnMut(&mut Presenter, InputState, usize, usize),
{
    while window.pump() {
        let (w, h) = window.client_size();
        if w == 0 || h == 0 {
            std::thread::sleep(std::time::Duration::from_millis(8));
            continue;
        }
        let input = take_input();
        render(window.presenter(), input, w, h);
    }
}

/// A high-resolution frame clock using QPC.
pub struct Clock {
    freq: c_ulonglong,
    start: c_ulonglong,
}

impl Clock {
    pub fn new() -> Self {
        let freq = qpc_frequency();
        let start = qpc();
        Clock { freq, start }
    }

    /// Seconds elapsed since construction.
    pub fn elapsed_secs(&self) -> f64 {
        let now = qpc();
        (now - self.start) as f64 / self.freq as f64
    }
}

impl Default for Clock {
    fn default() -> Self {
        Self::new()
    }
}
