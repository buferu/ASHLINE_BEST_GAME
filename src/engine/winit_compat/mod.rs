//! Windowing & platform layer (Win32).
//!
//! [`win32`] holds the raw FFI bindings; [`window`] wraps them in safe,
//! owned types ([`window::Window`], [`window::Presenter`], the message pump).

pub mod window;
pub mod win32;

pub use window::{run_loop, take_input, Clock, Presenter, Window};
