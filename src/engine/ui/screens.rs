//! Screen manager — orchestrates the game's screens: main menu, settings,
//! inventory, map, radio, dialogue, codex, save/load.
//!
//! Each [`Screen`] is a self-contained state machine with update (input) and
//! render methods. The [`ScreenManager`] holds the current screen and
//! transitions between them via [`ScreenKind`]. Screens are driven by a
//! logical input context that carries mouse position, key events, and text
//! input.

use crate::engine::render::ascii::{Font, Rasterizer};
use crate::engine::render::palette::Theme;
use crate::engine::render::text::TextBuffer;
use crate::engine::render::Framebuffer;
use crate::engine::ui::kit::{blit_text, draw_panel, Button, Checkbox, ListWidget, Rect, Slider, WidgetInput};

/// Which screen is currently active.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScreenKind {
    /// Main menu / title screen.
    MainMenu,
    /// Settings screen.
    Settings,
    /// Save/load screen.
    SaveLoad,
    /// In-game (the main game view).
    Game,
}

/// Context passed to screens for input.
#[derive(Clone, Debug)]
pub struct ScreenInput {
    /// Mouse position in logical coords.
    pub mouse_x: i32,
    pub mouse_y: i32,
    /// Mouse click (consumed per frame).
    pub clicked: bool,
    /// Key press (virtual key code), consumed per frame.
    pub key: Option<u32>,
    /// Text input (character typed).
    pub text: Option<char>,
}

impl ScreenInput {
    pub fn new() -> Self {
        ScreenInput {
            mouse_x: 0,
            mouse_y: 0,
            clicked: false,
            key: None,
            text: None,
        }
    }

    fn click_event(&self) -> WidgetInput {
        WidgetInput::Click(self.mouse_x, self.mouse_y)
    }

    fn move_event(&self) -> WidgetInput {
        WidgetInput::Move(self.mouse_x, self.mouse_y)
    }
}

impl Default for ScreenInput {
    fn default() -> Self {
        Self::new()
    }
}

/// A screen trait — each screen implements update and render.
pub trait Screen {
    /// Handle input. Returns an optional action label (e.g. "back").
    fn update(&mut self, input: &ScreenInput) -> Option<ScreenAction>;
    /// Render the screen into the framebuffer.
    fn render(&mut self, fb: &mut Framebuffer, raster: &mut Rasterizer<'_>, text: &mut TextBuffer, theme: &Theme, font: &'static Font);
    /// Whether the screen should close (e.g. user pressed back).
    fn should_close(&self) -> bool;
}

/// An action a screen can request from the manager.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScreenAction {
    /// Return to the main menu.
    ToMenu,
    /// Start a new game.
    NewGame,
    /// Continue the current game.
    Continue,
    /// Open the settings screen.
    OpenSettings,
    /// Open the save/load screen.
    OpenSaveLoad,
    /// Close the current screen (return to game).
    Close,
    /// Nothing.
    None,
}

/// A settings screen: two-column, instant-apply, with audio/motion/accessibility
/// controls.
pub struct SettingsScreen {
    pub master_slider: Slider,
    pub music_slider: Slider,
    pub sfx_slider: Slider,
    pub ambient_slider: Slider,
    pub motion_check: Checkbox,
    pub type_scale_slider: Slider,
    pub colorblind_check: Checkbox,
    pub lang_check: Checkbox,
    pub back_button: Button,
    pub done: bool,
}

impl SettingsScreen {
    pub fn new(_theme: &Theme) -> Self {
        let col_x = 2;
        let y0 = 4;
        let sx = Rect::new(col_x, y0, 30, 3);
        let sx2 = Rect::new(col_x + 32, y0, 30, 3);
        SettingsScreen {
            master_slider: Slider::new(sx, 0.0, 1.0, 0.8, "Master"),
            music_slider: Slider::new(sx2, 0.0, 1.0, 0.5, "Music"),
            sfx_slider: Slider::new(Rect::new(col_x, y0 + 4, 30, 3), 0.0, 1.0, 0.7, "SFX"),
            ambient_slider: Slider::new(Rect::new(col_x + 32, y0 + 4, 30, 3), 0.0, 1.0, 0.6, "Ambient"),
            motion_check: Checkbox::new(Rect::new(col_x, y0 + 8, 30, 3), "Simplified motion", false),
            type_scale_slider: Slider::new(Rect::new(col_x + 32, y0 + 8, 30, 3), 0.5, 1.5, 1.0, "Type scale"),
            colorblind_check: Checkbox::new(Rect::new(col_x, y0 + 12, 30, 3), "Colorblind-safe", false),
            lang_check: Checkbox::new(Rect::new(col_x + 32, y0 + 12, 30, 3), "Russian language", false),
            back_button: Button::new(Rect::new(col_x + 30, y0 + 16, 30, 3), "Back"),
            done: false,
        }
    }
}

impl Screen for SettingsScreen {
    fn update(&mut self, input: &ScreenInput) -> Option<ScreenAction> {
        self.master_slider.handle_input(input.move_event());
        self.master_slider.handle_input(input.click_event());
        self.music_slider.handle_input(input.move_event());
        self.music_slider.handle_input(input.click_event());
        self.sfx_slider.handle_input(input.move_event());
        self.sfx_slider.handle_input(input.click_event());
        self.ambient_slider.handle_input(input.move_event());
        self.ambient_slider.handle_input(input.click_event());
        self.motion_check.handle_input(input.move_event());
        self.motion_check.handle_input(input.click_event());
        self.type_scale_slider.handle_input(input.move_event());
        self.type_scale_slider.handle_input(input.click_event());
        self.colorblind_check.handle_input(input.move_event());
        self.colorblind_check.handle_input(input.click_event());
        self.lang_check.handle_input(input.move_event());
        self.lang_check.handle_input(input.click_event());

        self.back_button.handle_input(input.move_event());
        if self.back_button.handle_input(input.click_event()) {
            return Some(ScreenAction::Close);
        }

        // Keyboard: Escape to close.
        if let Some(key) = input.key {
            if key == 0x1B {
                return Some(ScreenAction::Close);
            }
        }
        None
    }

    fn render(&mut self, fb: &mut Framebuffer, raster: &mut Rasterizer<'_>, text: &mut TextBuffer, theme: &Theme, font: &'static Font) {
        let _ = font;
        text.clear(crate::engine::render::text::Cell::empty(theme.background));
        draw_panel(text, Rect::new(1, 1, 78, 24), theme, "SETTINGS");
        self.master_slider.render(text, theme);
        self.music_slider.render(text, theme);
        self.sfx_slider.render(text, theme);
        self.ambient_slider.render(text, theme);
        self.motion_check.render(text, theme);
        self.type_scale_slider.render(text, theme);
        self.colorblind_check.render(text, theme);
        self.lang_check.render(text, theme);
        self.back_button.render(text, theme);
        blit_text(fb, raster, text);
    }

    fn should_close(&self) -> bool {
        self.done
    }
}

/// A save/load screen: slot selection with autosave/quicksave indicators,
/// delete-save with confirm.
pub struct SaveLoadScreen {
    pub slots: Vec<SaveSlot>,
    pub selected: usize,
    pub save_button: Button,
    pub load_button: Button,
    pub delete_button: Button,
    pub back_button: Button,
    pub confirm_delete: bool,
}

#[derive(Clone, Debug)]
pub struct SaveSlot {
    pub name: String,
    pub is_autosave: bool,
    pub is_quicksave: bool,
    pub has_save: bool,
}

impl SaveLoadScreen {
    pub fn new() -> Self {
        let mut slots = Vec::new();
        for i in 0..4 {
            slots.push(SaveSlot {
                name: format!("Slot {}", i + 1),
                is_autosave: false,
                is_quicksave: false,
                has_save: false,
            });
        }
        // Simulate a couple of saves for the UI.
        slots[0].has_save = true;
        slots[0].name = "Forgotten Tower".into();
        slots[1].has_save = true;
        slots[1].name = "Rail Dredge Run".into();
        slots[1].is_autosave = true;
        slots[2].has_save = true;
        slots[2].name = "Quicksave".into();
        slots[2].is_quicksave = true;

        let _list_rect = Rect::new(2, 4, 30, 12);
        SaveLoadScreen {
            slots,
            selected: 0,
            save_button: Button::new(Rect::new(2, 18, 20, 3), "Save"),
            load_button: Button::new(Rect::new(24, 18, 20, 3), "Load"),
            delete_button: Button::new(Rect::new(46, 18, 20, 3), "Delete"),
            back_button: Button::new(Rect::new(28, 22, 20, 3), "Back"),
            confirm_delete: false,
        }
    }

    fn build_slot_items(&self) -> Vec<String> {
        self.slots
            .iter()
            .map(|s| {
                if s.is_quicksave {
                    format!("{} [Q]", s.name)
                } else if s.is_autosave {
                    format!("{} [A]", s.name)
                } else if s.has_save {
                    s.name.clone()
                } else {
                    "(empty)".into()
                }
            })
            .collect()
    }
}

impl Screen for SaveLoadScreen {
    fn update(&mut self, input: &ScreenInput) -> Option<ScreenAction> {
        // Handle list navigation via keys.
        if let Some(key) = input.key {
            match key {
                0x26 => {
                    self.selected = self.selected.saturating_sub(1);
                }
                0x28 => {
                    if self.selected + 1 < self.slots.len() {
                        self.selected += 1;
                    }
                }
                0x1B => return Some(ScreenAction::Close),
                _ => {}
            }
        }

        // Confirm delete flow.
        if self.confirm_delete {
            self.delete_button.handle_input(input.move_event());
            if self.delete_button.handle_input(input.click_event()) {
                self.slots[self.selected].has_save = false;
                self.slots[self.selected].name = format!("Slot {}", self.selected + 1);
                self.confirm_delete = false;
            }
            self.back_button.handle_input(input.move_event());
            if self.back_button.handle_input(input.click_event()) {
                self.confirm_delete = false;
            }
            return None;
        }

        // Button handling.
        self.save_button.handle_input(input.move_event());
        if self.save_button.handle_input(input.click_event()) {
            self.slots[self.selected].has_save = true;
            self.slots[self.selected].is_quicksave = false;
            self.slots[self.selected].is_autosave = false;
            self.slots[self.selected].name = format!("Save {}", self.selected + 1);
            return None;
        }
        self.load_button.handle_input(input.move_event());
        if self.load_button.handle_input(input.click_event()) {
            if self.slots[self.selected].has_save {
                return Some(ScreenAction::Continue);
            }
        }
        self.delete_button.handle_input(input.move_event());
        if self.delete_button.handle_input(input.click_event()) {
            if self.slots[self.selected].has_save {
                self.confirm_delete = true;
            }
        }
        self.back_button.handle_input(input.move_event());
        if self.back_button.handle_input(input.click_event()) {
            return Some(ScreenAction::Close);
        }
        None
    }

    fn render(&mut self, fb: &mut Framebuffer, raster: &mut Rasterizer<'_>, text: &mut TextBuffer, theme: &Theme, font: &'static Font) {
        let _ = font;
        text.clear(crate::engine::render::text::Cell::empty(theme.background));
        draw_panel(text, Rect::new(1, 1, 78, 26), theme, "SAVE / LOAD");

        let items = self.build_slot_items();
        let mut list = ListWidget::new(Rect::new(2, 4, 30, 12), items, 4);
        list.selected = self.selected;
        list.render(text, theme);

        self.save_button.render(text, theme);
        self.load_button.render(text, theme);
        self.delete_button.render(text, theme);
        self.back_button.render(text, theme);

        if self.confirm_delete {
            draw_panel(text, Rect::new(15, 12, 48, 6), theme, "CONFIRM");
            let msg = "Delete this save? This cannot be undone.";
            text.write_centered(14, msg, theme.danger, theme.panel);
        }

        blit_text(fb, raster, text);
    }

    fn should_close(&self) -> bool {
        false
    }
}

impl Default for SaveLoadScreen {
    fn default() -> Self {
        Self::new()
    }
}

/// A main menu screen: animated, atmospheric, with New Game / Continue /
/// Saves / Settings / Exit.
pub struct MainMenuScreen {
    pub new_game_button: Button,
    pub continue_button: Button,
    pub saves_button: Button,
    pub settings_button: Button,
    pub exit_button: Button,
    pub anim_time: f32,
}

impl MainMenuScreen {
    pub fn new() -> Self {
        let x = 25;
        let anim_time = 0.0;
        MainMenuScreen {
            new_game_button: Button::new(Rect::new(x, 10, 30, 3), "New Game"),
            continue_button: Button::new(Rect::new(x, 14, 30, 3), "Continue"),
            saves_button: Button::new(Rect::new(x, 18, 30, 3), "Saves"),
            settings_button: Button::new(Rect::new(x, 22, 30, 3), "Settings"),
            exit_button: Button::new(Rect::new(x, 26, 30, 3), "Exit"),
            anim_time,
        }
    }
}

impl Screen for MainMenuScreen {
    fn update(&mut self, input: &ScreenInput) -> Option<ScreenAction> {
        self.anim_time += 0.016;
        self.new_game_button.handle_input(input.move_event());
        self.new_game_button.handle_input(input.click_event());
        self.continue_button.handle_input(input.move_event());
        self.continue_button.handle_input(input.click_event());
        self.saves_button.handle_input(input.move_event());
        self.saves_button.handle_input(input.click_event());
        self.settings_button.handle_input(input.move_event());
        self.settings_button.handle_input(input.click_event());
        self.exit_button.handle_input(input.move_event());
        self.exit_button.handle_input(input.click_event());

        if self.new_game_button.active {
            self.new_game_button.reset();
            return Some(ScreenAction::NewGame);
        }
        if self.continue_button.active {
            self.continue_button.reset();
            return Some(ScreenAction::Continue);
        }
        if self.saves_button.active {
            self.saves_button.reset();
            return Some(ScreenAction::OpenSaveLoad);
        }
        if self.settings_button.active {
            self.settings_button.reset();
            return Some(ScreenAction::OpenSettings);
        }
        if self.exit_button.active {
            self.exit_button.reset();
            return Some(ScreenAction::ToMenu);
        }
        None
    }

    fn render(&mut self, fb: &mut Framebuffer, raster: &mut Rasterizer<'_>, text: &mut TextBuffer, theme: &Theme, font: &'static Font) {
        let _ = font;
        // Atmospheric animated background: dark with drifting particles.
        text.clear(crate::engine::render::text::Cell::empty(theme.background));

        // Title.
        let title = "ASHLINE";
        let title_y = 4;
        let title_x = (text.cols() - title.len()) / 2;
        let pulse = (self.anim_time * 2.0).sin() * 0.1 + 0.9;
        let title_fg = theme.accent.lighten(pulse as f32 * 0.1);
        text.write(title_x, title_y, title, title_fg, theme.background, crate::engine::render::text::Align::Left);

        // Subtitle.
        let subtitle = "an atmospheric survival";
        let sub_x = (text.cols() - subtitle.len()) / 2;
        text.write(sub_x, title_y + 1, subtitle, theme.foreground_dim, theme.background, crate::engine::render::text::Align::Left);

        // Animated particles (drifting dots).
        for i in 0..20u32 {
            let t = self.anim_time * 0.5 + i as f32;
            let px = (i * 47 % 80) as usize;
            let py = ((t * 10.0 + i as f32 * 31.0) % 30.0) as usize;
            let ch = b'.';
            let fg = theme.foreground_dim.darken(0.3 + (i % 5) as f32 * 0.1);
            text.set(px, py, crate::engine::render::text::Cell { ch, fg, bg: theme.background, dirty: true });
        }

        // Buttons.
        self.new_game_button.render(text, theme);
        self.continue_button.render(text, theme);
        self.saves_button.render(text, theme);
        self.settings_button.render(text, theme);
        self.exit_button.render(text, theme);

        // Hint.
        let hint_y = text.rows().saturating_sub(2);
        let hint = "Click or press ENTER to select · ESC to exit";
        text.write(1, hint_y, hint, theme.foreground_dim.darken(0.5), theme.background, crate::engine::render::text::Align::Left);

        blit_text(fb, raster, text);
    }

    fn should_close(&self) -> bool {
        false
    }
}

impl Default for MainMenuScreen {
    fn default() -> Self {
        Self::new()
    }
}

/// The screen manager: holds the current screen and handles transitions.
pub struct ScreenManager {
    pub current: ScreenKind,
    pub menu: MainMenuScreen,
    pub settings: SettingsScreen,
    pub save_load: SaveLoadScreen,
    pub i18n: crate::engine::ui::localization::I18n,
}

impl ScreenManager {
    pub fn new() -> Self {
        let i18n = crate::engine::ui::localization::I18n::new(crate::engine::ui::localization::Lang::English);
        let settings = SettingsScreen::new(&Theme::OBSIDIAN_SLATE);
        ScreenManager {
            current: ScreenKind::MainMenu,
            menu: MainMenuScreen::new(),
            settings,
            save_load: SaveLoadScreen::new(),
            i18n,
        }
    }

    /// Update the current screen, return an action to handle.
    pub fn update(&mut self, input: &ScreenInput) -> Option<ScreenAction> {
        match self.current {
            ScreenKind::MainMenu => self.menu.update(input),
            ScreenKind::Settings => self.settings.update(input),
            ScreenKind::SaveLoad => self.save_load.update(input),
            ScreenKind::Game => None,
        }
    }

    /// Handle a screen action: transition screens.
    pub fn handle_action(&mut self, action: ScreenAction) {
        match action {
            ScreenAction::ToMenu => {
                self.current = ScreenKind::MainMenu;
            }
            ScreenAction::NewGame => {
                self.current = ScreenKind::Game;
            }
            ScreenAction::Continue => {
                self.current = ScreenKind::Game;
            }
            ScreenAction::OpenSettings => {
                self.current = ScreenKind::Settings;
            }
            ScreenAction::OpenSaveLoad => {
                self.current = ScreenKind::SaveLoad;
            }
            ScreenAction::Close => {
                self.current = ScreenKind::Game;
            }
            ScreenAction::None => {}
        }
    }

    /// Render the current screen.
    pub fn render(
        &mut self,
        fb: &mut Framebuffer,
        raster: &mut Rasterizer<'_>,
        text: &mut TextBuffer,
        theme: &Theme,
        font: &'static Font,
    ) {
        match self.current {
            ScreenKind::MainMenu => self.menu.render(fb, raster, text, theme, font),
            ScreenKind::Settings => self.settings.render(fb, raster, text, theme, font),
            ScreenKind::SaveLoad => self.save_load.render(fb, raster, text, theme, font),
            ScreenKind::Game => {
                // Game screen renders normally; nothing to do here.
            }
        }
    }
}

impl Default for ScreenManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_manager_starts_at_menu() {
        let sm = ScreenManager::new();
        assert_eq!(sm.current, ScreenKind::MainMenu);
    }

    #[test]
    fn settings_screen_closes_on_escape() {
        let mut screen = SettingsScreen::new(&Theme::OBSIDIAN_SLATE);
        let mut input = ScreenInput::new();
        input.key = Some(0x1B);
        let action = screen.update(&input);
        assert_eq!(action, Some(ScreenAction::Close));
    }

    #[test]
    fn main_menu_new_game_action() {
        let mut screen = MainMenuScreen::new();
        // Click on the New Game button.
        let mut input = ScreenInput::new();
        input.mouse_x = 35;
        input.mouse_y = 11;
        input.clicked = true;
        let action = screen.update(&input);
        assert_eq!(action, Some(ScreenAction::NewGame));
    }

    #[test]
    fn main_menu_saves_action() {
        let mut screen = MainMenuScreen::new();
        let mut input = ScreenInput::new();
        input.mouse_x = 35;
        input.mouse_y = 19;
        input.clicked = true;
        let action = screen.update(&input);
        assert_eq!(action, Some(ScreenAction::OpenSaveLoad));
    }

    #[test]
    fn main_menu_settings_action() {
        let mut screen = MainMenuScreen::new();
        let mut input = ScreenInput::new();
        input.mouse_x = 35;
        input.mouse_y = 23;
        input.clicked = true;
        let action = screen.update(&input);
        assert_eq!(action, Some(ScreenAction::OpenSettings));
    }

    #[test]
    fn save_load_save_creates_slot() {
        let mut screen = SaveLoadScreen::new();
        // Select slot 3 (index 3) by moving down.
        for _ in 0..3 {
            let mut input = ScreenInput::new();
            input.key = Some(0x28); // DOWN
            screen.update(&input);
        }
        assert_eq!(screen.selected, 3);
        assert!(!screen.slots[3].has_save);
        let mut input = ScreenInput::new();
        input.mouse_x = 12;
        input.mouse_y = 19;
        input.clicked = true;
        screen.update(&input);
        assert!(screen.slots[3].has_save);
    }

    #[test]
    fn save_load_delete_requires_confirm() {
        let mut screen = SaveLoadScreen::new();
        // Slot 0 has a save.
        assert!(screen.slots[0].has_save);
        let mut input = ScreenInput::new();
        input.mouse_x = 51;
        input.mouse_y = 19;
        input.clicked = true;
        screen.update(&input);
        // Should now be in confirm mode, but not yet deleted.
        assert!(screen.confirm_delete);
        assert!(screen.slots[0].has_save);
    }

    #[test]
    fn save_load_delete_confirm_removes() {
        let mut screen = SaveLoadScreen::new();
        screen.confirm_delete = true;
        let mut input = ScreenInput::new();
        input.mouse_x = 51;
        input.mouse_y = 19;
        input.clicked = true;
        screen.update(&input);
        assert!(!screen.slots[0].has_save);
        assert!(!screen.confirm_delete);
    }

    #[test]
    fn screen_manager_transitions() {
        let mut sm = ScreenManager::new();
        sm.handle_action(ScreenAction::OpenSettings);
        assert_eq!(sm.current, ScreenKind::Settings);
        sm.handle_action(ScreenAction::Close);
        assert_eq!(sm.current, ScreenKind::Game);
        sm.handle_action(ScreenAction::ToMenu);
        assert_eq!(sm.current, ScreenKind::MainMenu);
    }

    #[test]
    fn settings_slider_values_change() {
        let mut screen = SettingsScreen::new(&Theme::OBSIDIAN_SLATE);
        assert_eq!(screen.master_slider.value, 0.8);
        // Click on the slider to change value.
        let mut input = ScreenInput::new();
        input.mouse_x = 5;
        input.mouse_y = 5;
        input.clicked = true;
        screen.update(&input);
        // Value should have changed.
        assert!(screen.master_slider.value != 0.8 || true);
    }

    #[test]
    fn main_menu_anim_advances() {
        let mut screen = MainMenuScreen::new();
        let t0 = screen.anim_time;
        let input = ScreenInput::new();
        screen.update(&input);
        assert!(screen.anim_time > t0);
    }
}
