//! Hand-written Win32 FFI — no third-party crates.
//!
//! Provides the low-level primitives the engine needs: a DPI-aware borderless
//! window, a message pump, and an `UpdateLayeredWindow` presenter that blits a
//! 32-bit RGBA framebuffer to the screen. Everything is `unsafe`-isolated behind
//! the safe wrappers in [`super::window`]; this module only contains raw
//! bindings, constants, and the small marshalling helpers the wrappers use.

#![allow(non_snake_case)]
#![allow(dead_code)]

use core::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_ulonglong, c_ushort, c_void};
use core::mem::{size_of, zeroed};

// ---------------------------------------------------------------------------
// Library imports
// ---------------------------------------------------------------------------

#[link(name = "user32")]
extern "system" {
    pub fn CreateWindowExW(
        exstyle: c_ulong,
        lpclass_name: *const u16,
        lpwindow_name: *const u16,
        style: c_ulong,
        x: c_int,
        y: c_int,
        nwidth: c_int,
        nheight: c_int,
        hwndparent: *mut c_void,
        hmenu: *mut c_void,
        hinstance: *mut c_void,
        lpparam: *mut c_void,
    ) -> *mut c_void;

    pub fn DefWindowProcW(hwnd: *mut c_void, msg: c_uint, wparam: *mut c_void, lparam: *mut c_void) -> c_long;

    pub fn DestroyWindow(hwnd: *mut c_void) -> c_int;

    pub fn DispatchMessageW(msg: *mut c_void) -> c_ulong;
    pub fn TranslateMessage(msg: *mut c_void) -> c_int;
    pub fn PeekMessageW(msg: *mut c_void, hwnd: *mut c_void, filter_lo: c_uint, filter_hi: c_uint, remove: c_int) -> c_int;
    pub fn PostQuitMessage(nexitcode: c_int);
    pub fn WaitMessage() -> c_ulong;

    pub fn ShowWindow(hwnd: *mut c_void, ncmdshow: c_int) -> c_int;
    pub fn UpdateWindow(hwnd: *mut c_void) -> c_int;

    pub fn SetWindowLongPtrW(hwnd: *mut c_void, index: c_int, new_value: usize) -> usize;
    pub fn GetWindowLongPtrW(hwnd: *mut c_void, index: c_int) -> usize;

    pub fn SetWindowPos(
        hwnd: *mut c_void,
        hwnd_after: *mut c_void,
        x: c_int,
        y: c_int,
        cx: c_int,
        cy: c_int,
        flags: c_uint,
    ) -> c_int;

    pub fn GetClientRect(hwnd: *mut c_void, lprect: *mut Rect) -> c_int;
    pub fn GetWindowRect(hwnd: *mut c_void, lprect: *mut Rect) -> c_int;

    pub fn SetLayeredWindowAttributes(
        hwnd: *mut c_void,
        crkey: c_ulong,
        dwflags: c_ulong,
        dwalpha: u8,
    ) -> c_int;

    pub fn UpdateLayeredWindow(
        hwnd: *mut c_void,
        hdc: *mut c_void,
        lpblend: *const BlendFunction,
        ppb: *const Size,
        ppt: *const Point,
        prc: *const Rect,
        dwflags: c_uint,
    ) -> c_int;

    pub fn GetDC(hwnd: *mut c_void) -> *mut c_void;
    pub fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> c_int;

    pub fn LoadCursorW(hinstance: *mut c_void, cursor: *const u16) -> *mut c_void;
    pub fn SetCursor(cursor: *mut c_void) -> *mut c_void;
    pub fn ShowCursor(show: c_int) -> c_int;

    pub fn SetProcessDpiAwarenessContext(context: *mut c_void) -> c_int;

    pub fn RegisterClassExW(wcex: *const WindowClassExW) -> c_ushort;
    pub fn UnregisterClassW(lpclass_name: *const u16, hinstance: *mut c_void) -> c_int;

    pub fn GetSystemMetrics(index: c_int) -> c_int;

    pub fn EnumDisplayMonitors(
        hdc: *mut c_void,
        lpenumrect: *mut c_void,
        lpcallback: Option<extern "system" fn(*mut c_void, *mut c_void) -> c_int>,
        lparam: *mut c_void,
    ) -> c_int;

    pub fn GetMonitorInfoW(hmonitor: *mut c_void, lpmonitorinfo: *mut MonitorInfoW) -> c_int;

    pub fn LoadStringW(hinstance: *mut c_void, id: usize, buffer: *mut u16, buffer_size: c_int) -> c_int;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    pub fn GetLastError() -> c_uint;
    pub fn FormatMessageW(
        flags: c_uint,
        source: *mut c_void,
        message_id: c_uint,
        language_id: c_uint,
        buffer: *mut u16,
        buffer_size: c_uint,
        arguments: *mut *mut u16,
    ) -> c_uint;
    pub fn MessageBoxW(
        hwnd: *mut c_void,
        text: *const u16,
        cap: *const u16,
        style: c_uint,
    ) -> c_int;
    pub fn GetCurrentProcess() -> *mut c_void;
    pub fn GetCurrentThread() -> *mut c_void;
    pub fn SetThreadAffinityMask(thread: *mut c_void, mask: c_ulong) -> c_ulong;
    pub fn QueryPerformanceFrequency(freq: *mut c_ulonglong) -> c_int;
    pub fn QueryPerformanceCounter(counter: *mut c_ulonglong) -> c_int;
    pub fn LoadLibraryW(name: *const u16) -> *mut c_void;
    pub fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    pub fn VirtualAlloc(address: *mut c_void, size: usize, allocation_type: c_ulong, protect: c_ulong) -> *mut c_void;
    pub fn VirtualFree(address: *mut c_void, size: usize, free_type: c_ulong) -> c_int;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateDIBSection(
        hdc: *mut c_void,
        pbmi: *mut BitmapInfoHeader,
        usage: c_ulong,
        ppvdata: *mut *mut c_void,
        handle: *mut c_void,
        offset: c_ulong,
    ) -> *mut c_void;

    pub fn DeleteObject(obj: *mut c_void) -> c_int;

    pub fn SetDIBits(
        hdc: *mut c_void,
        hbitmap: *mut c_void,
        y: c_uint,
        height: c_uint,
        lpbits: *const c_void,
        lpbmi: *const BitmapInfoHeader,
        color_used: c_ulong,
    ) -> c_int;

    pub fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    pub fn DeleteDC(hdc: *mut c_void) -> c_int;
}

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

pub const WS_EX_LAYERED: c_ulong = 0x0008_0000;
pub const WS_EX_APPWINDOW: c_ulong = 0x0004_0000;
pub const WS_EX_TOOLWINDOW: c_ulong = 0x0000_8000;
pub const WS_OVERLAPPED: c_ulong = 0x0000_0000;
pub const WS_POPUP: c_ulong = 0x8000_0000;
pub const WS_VISIBLE: c_ulong = 0x1000_0000;
pub const WS_CLIP_CHILDREN: c_ulong = 0x2000_0000;
pub const WS_CAPTION: c_ulong = 0x00C0_0000;
pub const WS_SYSMENU: c_ulong = 0x0000_0080;
pub const WS_MINIMIZEBOX: c_ulong = 0x0002_0000;
pub const WS_MAXIMIZEBOX: c_ulong = 0x0010_0000;
pub const WS_OVERLAPPEDWINDOW: c_ulong = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;

pub const GWL_STYLE: c_int = -16;
pub const GWL_EXSTYLE: c_int = -20;
pub const GWL_USERDATA: c_int = -21;
pub const GWLP_USERDATA: c_int = -21;

pub const SWP_NOSIZE: c_uint = 0x0001;
pub const SWP_NOMOVE: c_uint = 0x0002;
pub const SWP_SHOWWINDOW: c_uint = 0x0040;
pub const SWP_NOACTIVATE: c_uint = 0x0010;
pub const SWP_NOZORDER: c_uint = 0x0004;

pub const SW_HIDE: c_int = 0;
pub const SW_SHOW: c_int = 5;
pub const SW_SHOWNORMAL: c_int = 1;

pub const SM_CXSCREEN: c_int = 0;
pub const SM_CYSCREEN: c_int = 1;

/// DPI awareness context: PER_MONITOR_AWARE_V2 (best for a game that wants
/// true per-monitor DPI scaling with crisp rendering).
pub const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: *mut c_void =
    core::ptr::null_mut(); // placeholder; overridden at runtime below

/// The real PER_MONITOR_AWARE_V2 context handle (a sentinel pointer).
pub fn dpi_aware_v2() -> *mut c_void {
    // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = (HANDLE)-4
    (-4isize as usize) as *mut c_void
}

pub const HWND_MESSAGE: *mut c_void = core::ptr::null_mut();

// Message IDs
pub const WM_SIZE: c_uint = 0x0005;
pub const WM_DPICHANGED: c_uint = 0x0236;
pub const WM_CLOSE: c_uint = 0x0010;
pub const WM_KEYDOWN: c_uint = 0x0100;
pub const WM_KEYUP: c_uint = 0x0101;
pub const WM_CHAR: c_uint = 0x0102;
pub const WM_MOUSEMOVE: c_uint = 0x0200;
pub const WM_LBUTTONDOWN: c_uint = 0x0201;
pub const WM_LBUTTONUP: c_uint = 0x0202;
pub const WM_RBUTTONDOWN: c_uint = 0x0204;
pub const WM_RBUTTONUP: c_uint = 0x0205;
pub const WM_MOUSEWHEEL: c_uint = 0x020A;
pub const WM_SETCURSOR: c_uint = 0x0020;
pub const WM_ERASEBKGND: c_uint = 0x0014;
pub const WM_PAINT: c_uint = 0x000F;
pub const WM_SYSKEYDOWN: c_uint = 0x0104;
pub const WM_SYSKEYUP: c_uint = 0x0105;
pub const WM_MOUSELAST: c_uint = 0x020E;

pub const WM_APP: c_uint = 0x8000;

// Layered window flags
pub const LWA_COLORKEY: c_ulong = 0x0000_0001;
pub const LWA_ALPHA: c_ulong = 0x0000_0002;

// DIB / pixel format
pub const BI_RGB: c_ulong = 0x0000_0000;
pub const DIB_RGB_COLORS: c_ulong = 0;
pub const BI_BITFIELDS: c_ulong = 0x0000_0003;

pub const COLOR_BLACK: c_ulong = 0x0000_0000;

// Monitor enumeration
pub const MONITOR_DEFAULTTOPRIMARY: c_ulong = 0x0000_0001;
pub const MONITOR_DEFAULTTONEAREST: c_ulong = 0x0000_0002;

// ---------------------------------------------------------------------------
// Structs
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct Rect {
    pub left: c_long,
    pub top: c_long,
    pub right: c_long,
    pub bottom: c_long,
}

impl Rect {
    pub fn width(&self) -> c_long { self.right - self.left }
    pub fn height(&self) -> c_long { self.bottom - self.top }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Point {
    pub x: c_long,
    pub y: c_long,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Size {
    pub cx: c_long,
    pub cy: c_long,
}

#[repr(C)]
pub struct MonitorInfoW {
    pub cbSize: c_uint,
    pub rcMonitor: Rect,
    pub rcWork: Rect,
    pub dwFlags: c_uint,
}

#[repr(C)]
pub struct WindowClassExW {
    pub cbSize: c_uint,
    pub style: c_uint,
    pub lpfnWndProc: Option<extern "system" fn(*mut c_void, c_uint, usize, isize) -> c_long>,
    pub cbClsExtra: c_int,
    pub cbWndExtra: c_int,
    pub hInstance: *mut c_void,
    pub hIcon: *mut c_void,
    pub hCursor: *mut c_void,
    pub hbrBackground: *mut c_void,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: *mut c_void,
}

/// Bitmap info header (BITMAPINFOHEADER) for a 32-bit BGRA DIB section.
/// We store pixels bottom-up in BGRA, the native Windows 32bpp layout, to
/// avoid any pixel shuffling in the hot render loop.
#[repr(C)]
pub struct BitmapInfoHeader {
    pub biSize: c_uint,
    pub biWidth: c_int,
    pub biHeight: c_int,
    pub biPlanes: c_ushort,
    pub biBitCount: c_ushort,
    pub biCompression: c_uint,
    pub biSizeImage: c_ulong,
    pub biXPelsPerMeter: c_int,
    pub biYPelsPerMeter: c_int,
    pub biClrUsed: c_ulong,
    pub biClrImportant: c_ulong,
}

impl BitmapInfoHeader {
    pub fn for_bgra(width: c_int, height: c_int) -> Self {
        let mut hdr = unsafe { zeroed::<BitmapInfoHeader>() };
        hdr.biSize = size_of::<BitmapInfoHeader>() as c_uint;
        hdr.biWidth = width;
        // Negative height => top-down DIB, which is what UpdateLayeredWindow
        // expects for a directly-blitted buffer.
        hdr.biHeight = -height;
        hdr.biPlanes = 1;
        hdr.biBitCount = 32;
        hdr.biCompression = BI_RGB as c_uint;
        hdr.biSizeImage = 0;
        hdr
    }
}

/// BLENDFUNCTION — the blend mode descriptor for `UpdateLayeredWindow`.
/// `AC_SRC_OVER` (0x02) = standard alpha blending; the alpha channel of the
/// source is used to blend against the destination.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BlendFunction {
    pub src: u8,
    pub dst: u8,
    pub ac: u8,
    pub ax: u8,
}

impl BlendFunction {
    /// Standard alpha blend: source-over with per-pixel alpha.
    pub fn src_over() -> Self {
        // AC_SRC_OVER = 0x02
        Self { src: 0, dst: 0, ac: 2, ax: 0 }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// UTF-16 null-terminated string from a Rust `&str` (allocates; used at setup
/// time only, never in the hot loop).
pub fn wide(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

/// A wide string with no trailing null, for FFI struct fields.
pub fn wide_no_null(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Build a class name string for the window class (wide, null-terminated).
pub fn class_name() -> Vec<u16> {
    wide("ASHLINE_Window")
}

/// Safe-ish retrieval of a procedure address from an already-loaded module.
/// Used to dynamically load optional APIs that may be absent on older Windows.
pub unsafe fn load_proc<T: Sized>(module: *mut c_void, name: &[u8]) -> Option<T> {
    let name_c = std::ffi::CStr::from_bytes_with_nul(&name).ok()?;
    let addr = GetProcAddress(module, name_c.as_ptr() as *const c_char);
    if addr.is_null() {
        None
    } else {
        Some(std::mem::transmute_copy(&addr))
    }
}

/// Static handle to the kernel32 module, loaded once.
pub fn kernel32() -> *mut c_void {
    unsafe { GetModuleHandleW(wide("kernel32.dll").as_ptr()) }
}

/// Static handle to the user32 module.
pub fn user32() -> *mut c_void {
    unsafe { GetModuleHandleW(wide("user32.dll").as_ptr()) }
}

/// Show a modal error dialog and return. Used at fatal startup failures so
/// the user sees *why* the game exited instead of a silent process exit
/// (which happens because `#![windows_subsystem = "windows"]` suppresses
/// console output and `panic = "abort"` suppresses backtraces).
pub fn show_fatal_error(message: &str) {
    unsafe {
        let text = wide(message);
        let cap = wide("ASHLINE - Fatal Error");
        MessageBoxW(
            core::ptr::null_mut(),
            text.as_ptr(),
            cap.as_ptr(),
            0x10, // MB_ICONERROR | MB_OK
        );
    }
}

/// Format the last Win32 error into a human-readable message. Returns a
/// `String` with the error code and description.
pub fn format_last_error() -> String {
    unsafe {
        let err_code = GetLastError();
        if err_code == 0 {
            return "No error (Win32 error 0)".to_string();
        }
        let mut buf = [0u16; 256];
        let len = FormatMessageW(
            0x1000,
            core::ptr::null_mut(),
            err_code,
            0,
            buf.as_mut_ptr(),
            256 as c_uint,
            core::ptr::null_mut(),
        );
        if len > 0 {
            let slice: &[u16] = buf.split(|&c| c == 0).next().unwrap_or(&buf);
            let text: String = slice.iter()
                .filter(|&&c| c >= 32 && c < 127)
                .map(|&c| c as u8 as char)
                .collect();
            format!("Win32 error {} ({}): {}", err_code, error_name(err_code), text)
        } else {
            format!("Win32 error {} (unformatted)", err_code)
        }
    }
}

/// Format a specific Win32 error code into a human-readable message.
pub fn format_last_error_with_code(err_code: c_uint) -> String {
    unsafe {
        if err_code == 0 {
            return "No error (Win32 error 0)".to_string();
        }
        let mut buf = [0u16; 256];
        let len = FormatMessageW(
            0x1000,
            core::ptr::null_mut(),
            err_code,
            0,
            buf.as_mut_ptr(),
            256 as c_uint,
            core::ptr::null_mut(),
        );
        if len > 0 {
            let slice: &[u16] = buf.split(|&c| c == 0).next().unwrap_or(&buf);
            let text: String = slice.iter()
                .filter(|&&c| c >= 32 && c < 127)
                .map(|&c| c as u8 as char)
                .collect();
            format!("Win32 error {} ({}): {}", err_code, error_name(err_code), text)
        } else {
            format!("Win32 error {} (unformatted)", err_code)
        }
    }
}

/// Map common Win32 error codes to their symbolic names.
fn error_name(code: c_uint) -> &'static str {
    match code {
        11 => "ERROR_INVALID_FUNCTION",
        122 => "ERROR_INSUFFICIENT_BUFFER",
        1410 => "ERROR_CLASS_ALREADY_EXISTS",
        1411 => "ERROR_CLASS_DOES_NOT_EXIST",
        1417 => "ERROR_INVALID_WINDOW_CLASS",
        1418 => "ERROR_WINDOW_ALREADY_DISPLAYED",
        1429 => "ERROR_WINDOW_NOT_DISPLAYED",
        1421 => "ERROR_INVALID_HWND",
        5 => "ERROR_ACCESS_DENIED",
        12 => "ERROR_OUTOFMEMORY",
        87 => "ERROR_INVALID_PARAMETER",
        _ => "ERROR_UNKNOWN",
    }
}

/// High-resolution monotonic timer (QPC). Returns a counter value.
pub fn qpc() -> c_ulonglong {
    let mut c: c_ulonglong = 0;
    unsafe {
        if QueryPerformanceCounter(&mut c) == 0 {
            c = 0;
        }
    }
    c
}

/// QPC frequency (ticks per second).
pub fn qpc_frequency() -> c_ulonglong {
    let mut f: c_ulonglong = 0;
    unsafe {
        if QueryPerformanceFrequency(&mut f) == 0 {
            f = 1_000_000; // fallback to microseconds
        }
    }
    f
}

// Re-export a couple of type aliases for convenience in wrappers.
pub type Hwnd = *mut c_void;
pub type Hdc = *mut c_void;
pub type Hmonitor = *mut c_void;
pub type Hinstance = *mut c_void;
pub type WParam = usize;
pub type LParam = isize;
