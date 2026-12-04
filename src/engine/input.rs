//! Input state — keyboard, mouse, and text input translated from Win32
//! messages into a frame-coalesced, query-friendly state.
//!
//! The engine reads [`InputState`] each frame. "Just pressed" / "just released"
//! edges are computed from the previous frame's state so the game loop never
//! misses a press. No allocation in the hot path: key states live in fixed
//! arrays.

#[cfg(target_os = "windows")]
use core::ffi::c_void;

/// Number of virtual keys we track. We use a fixed dense array indexed by the
/// Win32 virtual-key code, capped to a sane maximum to bound memory.
const MAX_VK: usize = 256;

/// A coalesced input event delivered to the engine each frame.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Event {
    KeyDown(u32),
    KeyUp(u32),
    Char(u32),
    MouseMove { x: i32, y: i32 },
    MouseButton { button: MouseButton, pressed: bool },
    MouseWheel(i32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

impl Default for InputState {
    fn default() -> Self {
        InputState {
            keys: [false; MAX_VK],
            pressed: [false; MAX_VK],
            released: [false; MAX_VK],
            mouse_x: 0,
            mouse_y: 0,
            mouse_left: false,
            mouse_right: false,
            mouse_middle: false,
            wheel: 0,
            event_count: 0,
        }
    }
}

/// The full input state for one frame.
#[derive(Clone, Copy)]
pub struct InputState {
    /// Current key state: `true` = held down.
    pub keys: [bool; MAX_VK],
    /// Keys pressed since the last frame (edge).
    pub pressed: [bool; MAX_VK],
    /// Keys released since the last frame (edge).
    pub released: [bool; MAX_VK],
    /// Mouse position in client physical pixels.
    pub mouse_x: i32,
    pub mouse_y: i32,
    /// Mouse buttons held.
    pub mouse_left: bool,
    pub mouse_right: bool,
    pub mouse_middle: bool,
    /// Mouse wheel delta (positive = up).
    pub wheel: i32,
    /// Count of queued events this frame (for draining).
    pub event_count: usize,
}

impl InputState {
    /// Const constructor for static initialization.
    pub const fn new() -> Self {
        InputState {
            keys: [false; MAX_VK],
            pressed: [false; MAX_VK],
            released: [false; MAX_VK],
            mouse_x: 0,
            mouse_y: 0,
            mouse_left: false,
            mouse_right: false,
            mouse_middle: false,
            wheel: 0,
            event_count: 0,
        }
    }

    pub fn key_down(&self, vk: u32) -> bool {
        (vk as usize) < MAX_VK && self.keys[vk as usize]
    }

    pub fn key_pressed(&self, vk: u32) -> bool {
        (vk as usize) < MAX_VK && self.pressed[vk as usize]
    }

    pub fn key_released(&self, v3: u32) -> bool {
        (v3 as usize) < MAX_VK && self.released[v3 as usize]
    }

    /// Advance edges into "held" and clear the edge sets for the next frame.
    /// Call once per frame, after the game has consumed [`pressed`]/[`released`].
    pub fn end_frame(&mut self) {
        let mut i = 0;
        while i < MAX_VK {
            if self.pressed[i] {
                self.keys[i] = true;
            }
            if self.released[i] {
                self.keys[i] = false;
            }
            self.pressed[i] = false;
            self.released[i] = false;
            i += 1;
        }
        self.wheel = 0;
        self.event_count = 0;
    }
}

/// Push a raw Win32 message into the input state. `wparam`/`lparam` are the
/// raw Win32 values. Returns `true` if the message was consumed as input.
#[cfg(target_os = "windows")]
pub fn handle_message(state: &mut InputState, msg: u32, wparam: usize, lparam: isize) -> bool {
    use super::winit_compat::win32::*;
    match msg {
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = (wparam & 0xFFFF) as u32;
            if (vk as usize) < MAX_VK {
                state.pressed[vk as usize] = true;
            }
            true
        }
        WM_KEYUP | WM_SYSKEYUP => {
            let vk = (wparam & 0xFFFF) as u32;
            if (vk as usize) < MAX_VK {
                state.released[vk as usize] = true;
            }
            true
        }
        WM_CHAR => {
            let ch = (wparam & 0xFFFF) as u32;
            state.event_count += 1;
            let _ = ch;
            true
        }
        WM_MOUSEMOVE => {
            state.mouse_x = (lparam & 0xFFFF) as i32;
            state.mouse_y = ((lparam >> 16) & 0xFFFF) as i32;
            state.event_count += 1;
            true
        }
        WM_LBUTTONDOWN => {
            state.mouse_left = true;
            state.event_count += 1;
            true
        }
        WM_LBUTTONUP => {
            state.mouse_left = false;
            state.event_count += 1;
            true
        }
        WM_RBUTTONDOWN => {
            state.mouse_right = true;
            state.event_count += 1;
            true
        }
        WM_RBUTTONUP => {
            state.mouse_right = false;
            state.event_count += 1;
            true
        }
        WM_MOUSEWHEEL => {
            state.wheel = ((wparam >> 16) as i32) / 120;
            state.event_count += 1;
            true
        }
        _ => false,
    }
}

/// Reserved to keep the `c_void` import meaningful for future message
/// marshalling (e.g. pointer-carrying events).
#[cfg(target_os = "windows")]
#[allow(dead_code)]
type RawPtr = *mut c_void;

/// Win32 virtual-key constants used by the game.
pub mod vk {
    pub const VK_BACK: u32 = 0x08;
    pub const VK_TAB: u32 = 0x09;
    pub const VK_RETURN: u32 = 0x0D;
    pub const VK_SHIFT: u32 = 0x10;
    pub const VK_CONTROL: u32 = 0x11;
    pub const VK_MENU: u32 = 0x12; // Alt
    pub const VK_ESCAPE: u32 = 0x1B;
    pub const VK_SPACE: u32 = 0x20;
    pub const VK_PRIOR: u32 = 0x21;
    pub const VK_NEXT: u32 = 0x22;
    pub const VK_END: u32 = 0x23;
    pub const VK_HOME: u32 = 0x24;
    pub const VK_LEFT: u32 = 0x25;
    pub const VK_UP: u32 = 0x26;
    pub const VK_RIGHT: u32 = 0x27;
    pub const VK_DOWN: u32 = 0x28;
    pub const VK_DELETE: u32 = 0x2E;

    // Letters A-Z are 0x41-0x5A.
    pub const VK_A: u32 = 0x41;
    pub const VK_W: u32 = 0x57;
    pub const VK_S: u32 = 0x53;
    pub const VK_D: u32 = 0x44;
    pub const VK_Q: u32 = 0x51;
    pub const VK_E: u32 = 0x45;
    pub const VK_R: u32 = 0x52;
    pub const VK_M: u32 = 0x4D;
    pub const VK_N: u32 = 0x4E;
    pub const VK_C: u32 = 0x43;

    // Numeric keys 0-9 are 0x30-0x39.
    pub const VK_0: u32 = 0x30;
    pub const VK_9: u32 = 0x39;
}


