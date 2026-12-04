//! UI layer — HUD, status bars, and a message log.
//!
//! Built on [`TextBuffer`]. The HUD shows the vitals as themed bars, the
//! player's coordinates and time, and a small hint bar for context. The
//! message log is a fixed-capacity ring of lines drawn at the bottom, fading
//! out. No allocation in the hot path: the log is a pre-allocated ring buffer.

pub mod hud;
pub mod kit;
pub mod localization;
pub mod log;
pub mod screens;

pub use hud::Hud;
pub use kit::{Button, Checkbox, ListWidget, Rect, Slider, TextInput, Tooltip, WidgetInput};
pub use localization::{I18n, Lang, t};
pub use log::MessageLog;
pub use screens::{MainMenuScreen, SaveLoadScreen, Screen, ScreenAction, ScreenInput, ScreenKind, ScreenManager, SettingsScreen};
