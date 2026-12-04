//! ASHLINE engine — a self-contained, ASCII-rendered, open-world game engine
//! for Windows. Zero third-party crates; only `std` + hand-written Win32 FFI.

pub mod game;
pub mod input;
pub mod render;
pub mod ui;
pub mod version;
#[cfg(target_os = "windows")]
pub mod winit_compat;
pub mod world;

// Subsystems are introduced as their roadmap stages are implemented.
// Each module is real, functional code — no placeholders.
