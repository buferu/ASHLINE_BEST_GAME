//! UI kit — ASCII-rendered, theme-driven widgets for the game's UI.
//!
//! All widgets are laid out into a [`TextBuffer`] and blitted into the
//! framebuffer via a [`Rasterizer`]. They support both mouse and keyboard
//! operation. Widgets are stateful: each keeps its own focus/hover state and
//! reacts to input events delivered through [`WidgetInput`].

use crate::engine::render::ascii::Rasterizer;
use crate::engine::render::palette::{Color, Theme};
use crate::engine::render::text::{Cell, TextBuffer};
use crate::engine::render::Framebuffer;

/// Input events a widget can receive.
#[derive(Clone, Copy, Debug)]
pub enum WidgetInput {
    /// A click at logical (x, y) coordinates.
    Click(i32, i32),
    /// Keyboard focus gained.
    Focus,
    /// Keyboard focus lost.
    Blur,
    /// A key press (virtual key code).
    Key(u32),
    /// Mouse move to (x, y).
    Move(i32, i32),
}

/// A rectangular region in logical (grid) coordinates.
#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }

    /// Whether a point is inside this rect.
    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    /// The center x coordinate.
    pub fn center_x(&self) -> i32 {
        self.x + self.w / 2
    }

    /// The center y coordinate.
    pub fn center_y(&self) -> i32 {
        self.y + self.h / 2
    }
}

/// Draw a panel (bordered box) into the text buffer.
pub fn draw_panel(text: &mut TextBuffer, rect: Rect, theme: &Theme, title: &str) {
    let (x, y, w, h) = (rect.x, rect.y, rect.w, rect.h);
    // Fill background.
    for dy in 0..h {
        for dx in 0..w {
            text.set(
                (x + dx) as usize,
                (y + dy) as usize,
                Cell::empty(theme.panel),
            );
        }
    }
    // Border. Draw left/right first, then top/bottom so corners render '='.
    let border = theme.panel_border;
    for dy in 0..h {
        text.set(x as usize, (y + dy) as usize, Cell { ch: b'|', fg: border, bg: border, dirty: true });
        text.set(
            (x + w - 1) as usize,
            (y + dy) as usize,
            Cell { ch: b'|', fg: border, bg: border, dirty: true },
        );
    }
    for dx in 0..w {
        text.set((x + dx) as usize, y as usize, Cell { ch: b'=', fg: border, bg: border, dirty: true });
        text.set(
            (x + dx) as usize,
            (y + h - 1) as usize,
            Cell { ch: b'=', fg: border, bg: border, dirty: true },
        );
    }
    // Title in the top border.
    if !title.is_empty() && w > title.len() as i32 + 2 {
        let title_cells: Vec<Cell> = title
            .chars()
            .map(|c| Cell { ch: c as u8, fg: theme.accent, bg: theme.panel, dirty: true })
            .collect();
        let start_x = (x + 1) as usize;
        for (i, cell) in title_cells.iter().enumerate() {
            text.set(start_x + i, y as usize, *cell);
        }
    }
}

/// A button widget.
pub struct Button {
    pub rect: Rect,
    pub label: String,
    pub focused: bool,
    pub hovered: bool,
    pub active: bool,
}

impl Button {
    pub fn new(rect: Rect, label: &str) -> Self {
        Button {
            rect,
            label: label.to_string(),
            focused: false,
            hovered: false,
            active: false,
        }
    }

    /// Render the button into the text buffer.
    pub fn render(&self, text: &mut TextBuffer, theme: &Theme) {
        let (x, y, w, h) = (self.rect.x, self.rect.y, self.rect.w, self.rect.h);
        let fg = if self.active {
            theme.danger
        } else if self.focused || self.hovered {
            theme.accent
        } else {
            theme.foreground
        };
        let bg = theme.panel;

        // Fill.
        for dy in 0..h {
            for dx in 0..w {
                text.set(
                    (x + dx) as usize,
                    (y + dy) as usize,
                    Cell::empty(bg),
                );
            }
        }
        // Border.
        let border = if self.focused { theme.accent } else { theme.panel_border };
        for dx in 0..w {
            text.set((x + dx) as usize, y as usize, Cell { ch: b'-', fg: border, bg: bg, dirty: true });
            text.set(
                (x + dx) as usize,
                (y + h - 1) as usize,
                Cell { ch: b'-', fg: border, bg: bg, dirty: true },
            );
        }
        for dy in 0..h {
            text.set(x as usize, (y + dy) as usize, Cell { ch: b'|', fg: border, bg: bg, dirty: true });
            text.set(
                (x + w - 1) as usize,
                (y + dy) as usize,
                Cell { ch: b'|', fg: border, bg: bg, dirty: true },
            );
        }
        // Label centered.
        let label = if self.active { "[X] " } else if self.focused { "[ ] " } else { "    " };
        let full = format!("{}{}", label, self.label);
        let start_x = x + ((w - full.chars().count() as i32) / 2).max(1);
        for (i, c) in full.chars().enumerate() {
            if (start_x + i as i32) >= (x + 1) && (start_x + i as i32) < (x + w - 1) {
                text.set(
                    (start_x + i as i32) as usize,
                    y as usize,
                    Cell { ch: c as u8, fg: fg, bg: bg, dirty: true },
                );
            }
        }
    }

    /// Handle input. Returns true if the button was activated.
    pub fn handle_input(&mut self, event: WidgetInput) -> bool {
        match event {
            WidgetInput::Move(mx, my) => {
                self.hovered = self.rect.contains(mx, my);
            }
            WidgetInput::Click(cx, cy) => {
                if self.rect.contains(cx, cy) {
                    self.active = true;
                    return true;
                }
            }
            WidgetInput::Focus => self.focused = true,
            WidgetInput::Blur => {
                self.focused = false;
            }
            WidgetInput::Key(_) => {}
        }
        false
    }

    /// Reset transient state (called after the click is consumed).
    pub fn reset(&mut self) {
        self.active = false;
    }
}

/// A text input widget.
pub struct TextInput {
    pub rect: Rect,
    pub value: String,
    pub focused: bool,
    pub hovered: bool,
    /// Maximum characters.
    pub max_len: usize,
}

impl TextInput {
    pub fn new(rect: Rect, max_len: usize) -> Self {
        TextInput {
            rect,
            value: String::new(),
            focused: false,
            hovered: false,
            max_len,
        }
    }

    pub fn render(&self, text: &mut TextBuffer, theme: &Theme) {
        let (x, y, w, h) = (self.rect.x, self.rect.y, self.rect.w, self.rect.h);
        let fg = if self.focused { theme.accent } else { theme.foreground };
        let bg = theme.panel;

        for dy in 0..h {
            for dx in 0..w {
                text.set((x + dx) as usize, (y + dy) as usize, Cell::empty(bg));
            }
        }
        // Border.
        let border = if self.focused { theme.accent } else { theme.panel_border };
        for dx in 0..w {
            text.set((x + dx) as usize, y as usize, Cell { ch: b'-', fg: border, bg: bg, dirty: true });
            text.set(
                (x + dx) as usize,
                (y + h - 1) as usize,
                Cell { ch: b'-', fg: border, bg: bg, dirty: true },
            );
        }
        for dy in 0..h {
            text.set(x as usize, (y + dy) as usize, Cell { ch: b'|', fg: border, bg: bg, dirty: true });
            text.set(
                (x + w - 1) as usize,
                (y + dy) as usize,
                Cell { ch: b'|', fg: border, bg: bg, dirty: true },
            );
        }
        // Value text (with cursor if focused).
        let display = if self.value.is_empty() && self.focused {
            "_".to_string()
        } else {
            self.value.clone()
        };
        for (i, c) in display.chars().enumerate() {
            if i < w as usize - 1 {
                text.set(
                    (x + 1 + i as i32) as usize,
                    y as usize,
                    Cell { ch: c as u8, fg: fg, bg: bg, dirty: true },
                );
            }
        }
    }

    /// Append a character to the input.
    pub fn push_char(&mut self, c: char) {
        if self.value.len() < self.max_len {
            self.value.push(c);
        }
    }

    /// Remove the last character.
    pub fn pop_char(&mut self) {
        self.value.pop();
    }

    pub fn handle_input(&mut self, event: WidgetInput) -> bool {
        match event {
            WidgetInput::Move(mx, my) => {
                self.hovered = self.rect.contains(mx, my);
            }
            WidgetInput::Focus => self.focused = true,
            WidgetInput::Blur => self.focused = false,
            WidgetInput::Click(cx, cy) => {
                if self.rect.contains(cx, cy) {
                    self.focused = true;
                    return true;
                }
            }
            WidgetInput::Key(_) => {}
        }
        false
    }
}

/// A checkbox widget.
pub struct Checkbox {
    pub rect: Rect,
    pub label: String,
    pub checked: bool,
    pub focused: bool,
    pub hovered: bool,
}

impl Checkbox {
    pub fn new(rect: Rect, label: &str, checked: bool) -> Self {
        Checkbox {
            rect,
            label: label.to_string(),
            checked,
            focused: false,
            hovered: false,
        }
    }

    pub fn render(&self, text: &mut TextBuffer, theme: &Theme) {
        let (x, y, w, h) = (self.rect.x, self.rect.y, self.rect.w, self.rect.h);
        let fg = if self.focused || self.hovered {
            theme.accent
        } else {
            theme.foreground
        };
        let bg = theme.panel;

        for dy in 0..h {
            for dx in 0..w {
                text.set((x + dx) as usize, (y + dy) as usize, Cell::empty(bg));
            }
        }
        // The check box.
        let box_char = if self.checked { b'X' } else { b' ' };
        text.set(
            x as usize,
            y as usize,
            Cell { ch: box_char, fg: if self.checked { theme.good } else { fg }, bg: bg, dirty: true },
        );
        // Label to the right.
        let lx = x + 2;
        for (i, c) in self.label.chars().enumerate() {
            if (lx + i as i32) < x + w {
                text.set((lx + i as i32) as usize, y as usize, Cell { ch: c as u8, fg: fg, bg: bg, dirty: true });
            }
        }
    }

    /// Toggle the checkbox. Returns true if toggled.
    pub fn handle_input(&mut self, event: WidgetInput) -> bool {
        match event {
            WidgetInput::Move(mx, my) => {
                self.hovered = self.rect.contains(mx, my);
            }
            WidgetInput::Click(cx, cy) => {
                if self.rect.contains(cx, cy) {
                    self.checked = !self.checked;
                    return true;
                }
            }
            WidgetInput::Focus => self.focused = true,
            WidgetInput::Blur => self.focused = false,
            WidgetInput::Key(_) => {}
        }
        false
    }
}

/// A slider widget (horizontal).
pub struct Slider {
    pub rect: Rect,
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub focused: bool,
    pub hovered: bool,
    pub label: String,
}

impl Slider {
    pub fn new(rect: Rect, min: f32, max: f32, value: f32, label: &str) -> Self {
        Slider {
            rect,
            value,
            min,
            max,
            focused: false,
            hovered: false,
            label: label.to_string(),
        }
    }

    pub fn render(&self, text: &mut TextBuffer, theme: &Theme) {
        let (x, y, w, h) = (self.rect.x, self.rect.y, self.rect.w, self.rect.h);
        let fg = if self.focused || self.hovered {
            theme.accent
        } else {
            theme.foreground
        };
        let bg = theme.panel;

        for dy in 0..h {
            for dx in 0..w {
                text.set((x + dx) as usize, (y + dy) as usize, Cell::empty(bg));
            }
        }
        // Label.
        let label = format!("{}: ", self.label);
        for (i, c) in label.chars().enumerate() {
            text.set((x + i as i32) as usize, y as usize, Cell { ch: c as u8, fg: fg, bg: bg, dirty: true });
        }
        let slider_x = x + label.chars().count() as i32;
        let slider_w = (w - label.chars().count() as i32).max(1);
        // Track.
        for dx in 0..slider_w {
            text.set(
                (slider_x + dx) as usize,
                y as usize,
                Cell { ch: b'-', fg: theme.panel_border, bg: bg, dirty: true },
            );
        }
        // Fill + handle.
        let t = ((self.value - self.min) / (self.max - self.min).max(0.001)).clamp(0.0, 1.0);
        let fill = (t * (slider_w - 1) as f32) as i32;
        for dx in 0..=fill.min(slider_w - 1) {
            text.set(
                (slider_x + dx) as usize,
                y as usize,
                Cell { ch: b'=', fg: theme.accent, bg: bg, dirty: true },
            );
        }
        // Handle.
        let handle = slider_x + fill.min(slider_w - 1);
        text.set(handle as usize, y as usize, Cell { ch: b'>', fg: theme.accent, bg: bg, dirty: true });
    }

    /// Set the value from a click position (clamped to [min, max]).
    pub fn handle_input(&mut self, event: WidgetInput) -> bool {
        match event {
            WidgetInput::Move(mx, my) => {
                self.hovered = self.rect.contains(mx, my);
            }
            WidgetInput::Click(cx, cy) => {
                if self.rect.contains(cx, cy) {
                    self.focused = true;
                    let label_len = self.label.chars().count() as i32 + 2;
                    let slider_x = self.rect.x + label_len;
                    let slider_w = (self.rect.w - label_len).max(1);
                    let t = ((cx - slider_x) as f32 / slider_w as f32).clamp(0.0, 1.0);
                    self.value = self.min + t * (self.max - self.min);
                    return true;
                }
            }
            WidgetInput::Focus => self.focused = true,
            WidgetInput::Blur => self.focused = false,
            WidgetInput::Key(_) => {}
        }
        false
    }
}

/// A list widget with selectable items.
pub struct ListWidget {
    pub rect: Rect,
    pub items: Vec<String>,
    pub selected: usize,
    pub focused: bool,
    pub hovered: bool,
    pub visible: usize,
}

impl ListWidget {
    pub fn new(rect: Rect, items: Vec<String>, visible: usize) -> Self {
        ListWidget {
            rect,
            items,
            selected: 0,
            focused: false,
            hovered: false,
            visible: visible.max(1),
        }
    }

    pub fn render(&self, text: &mut TextBuffer, theme: &Theme) {
        let (x, y, w, h) = (self.rect.x, self.rect.y, self.rect.w, self.rect.h);
        let bg = theme.panel;

        for dy in 0..h {
            for dx in 0..w {
                text.set((x + dx) as usize, (y + dy) as usize, Cell::empty(bg));
            }
        }
        // Border.
        let border = if self.focused { theme.accent } else { theme.panel_border };
        for dy in 0..h {
            text.set(x as usize, (y + dy) as usize, Cell { ch: b'|', fg: border, bg: bg, dirty: true });
            text.set(
                (x + w - 1) as usize,
                (y + dy) as usize,
                Cell { ch: b'|', fg: border, bg: bg, dirty: true },
            );
        }
        for dx in 0..w {
            text.set((x + dx) as usize, y as usize, Cell { ch: b'-', fg: border, bg: bg, dirty: true });
            text.set(
                (x + dx) as usize,
                (y + h - 1) as usize,
                Cell { ch: b'-', fg: border, bg: bg, dirty: true },
            );
        }
        // Items.
        let start = self.selected.saturating_sub(self.visible / 2);
        let end = (start + self.visible).min(self.items.len());
        for (i, item) in self.items.iter().enumerate().skip(start).take(end - start) {
            let row = i - start;
            if row < h as usize - 1 {
                let marker = if i == self.selected { '>' } else { ' ' };
                let fg = if i == self.selected { theme.accent } else { theme.foreground };
                text.set(
                    (x + 1) as usize,
                    (y + 1 + row as i32) as usize,
                    Cell { ch: marker as u8, fg: fg, bg: bg, dirty: true },
                );
                for (ci, c) in item.chars().enumerate().take(w as usize - 2) {
                    text.set(
                        (x + 2 + ci as i32) as usize,
                        (y + 1 + row as i32) as usize,
                        Cell { ch: c as u8, fg: fg, bg: bg, dirty: true },
                    );
                }
            }
        }
    }

    /// Move selection up/down. Returns true if the selection changed.
    pub fn move_selection(&mut self, delta: i32) -> bool {
        let old = self.selected;
        if delta < 0 && self.selected > 0 {
            self.selected -= 1;
        } else if delta > 0 && self.selected + 1 < self.items.len() {
            self.selected += 1;
        }
        self.selected != old
    }

    pub fn handle_input(&mut self, event: WidgetInput) -> bool {
        match event {
            WidgetInput::Move(mx, my) => {
                self.hovered = self.rect.contains(mx, my);
            }
            WidgetInput::Click(cx, cy) => {
                if self.rect.contains(cx, cy) {
                    self.focused = true;
                    let row = cy - self.rect.y - 1;
                    if row >= 0 {
                        let start = self.selected.saturating_sub(self.visible / 2);
                        let idx = start + row as usize;
                        if idx < self.items.len() {
                            self.selected = idx;
                            return true;
                        }
                    }
                }
            }
            WidgetInput::Focus => self.focused = true,
            WidgetInput::Blur => self.focused = false,
            WidgetInput::Key(_) => {}
        }
        false
    }
}

/// A tooltip widget.
pub struct Tooltip {
    pub rect: Rect,
    pub text: String,
    pub visible: bool,
}

impl Tooltip {
    pub fn new() -> Self {
        Tooltip {
            rect: Rect::new(0, 0, 0, 1),
            text: String::new(),
            visible: false,
        }
    }

    pub fn show(&mut self, x: i32, y: i32, text: &str, w: i32) {
        self.text = text.to_string();
        self.rect = Rect::new(x, y + 1, w, 1);
        self.visible = true;
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }

    pub fn render(&self, text: &mut TextBuffer, theme: &Theme) {
        if !self.visible {
            return;
        }
        let (x, y, w, _h) = (self.rect.x, self.rect.y, self.rect.w, self.rect.h);
        let bg = theme.panel.lighten(0.1);
        for dx in 0..w {
            text.set((x + dx) as usize, y as usize, Cell::empty(bg));
        }
        let fg = theme.foreground_dim;
        for (i, c) in self.text.chars().enumerate().take(w as usize) {
            text.set((x + i as i32) as usize, y as usize, Cell { ch: c as u8, fg: fg, bg: bg, dirty: true });
        }
    }
}

impl Default for Tooltip {
    fn default() -> Self {
        Self::new()
    }
}

/// Blit the entire text buffer into the framebuffer.
pub fn blit_text(fb: &mut Framebuffer, raster: &mut Rasterizer<'_>, text: &TextBuffer) {
    let w = text.cols();
    let h = text.rows();
    for yy in 0..h {
        for xx in 0..w {
            if let Some(cell) = text.get(xx, yy) {
                raster.fill_cell(fb, xx as i32, yy as i32, cell.bg);
                if cell.ch != b' ' {
                    raster.draw_char(fb, xx as i32, yy as i32, cell.ch, cell.fg);
                }
            }
        }
    }
}

/// Fill a rect region in the text buffer with a cell.
pub fn fill_rect(text: &mut TextBuffer, rect: Rect, cell: Cell) {
    for dy in 0..rect.h {
        for dx in 0..rect.w {
            let px = rect.x + dx;
            let py = rect.y + dy;
            if px >= 0 && py >= 0 {
                text.set(px as usize, py as usize, cell);
            }
        }
    }
}

/// Get the current theme's text color (for convenience).
pub fn theme_text(theme: &Theme) -> Color {
    theme.foreground
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_contains_point() {
        let r = Rect::new(10, 10, 20, 10);
        assert!(r.contains(10, 10));
        assert!(r.contains(29, 19));
        assert!(!r.contains(30, 19));
        assert!(!r.contains(5, 10));
        assert!(!r.contains(10, 20));
    }

    #[test]
    fn rect_center() {
        let r = Rect::new(0, 0, 11, 5);
        assert_eq!(r.center_x(), 5);
        assert_eq!(r.center_y(), 2);
    }

    #[test]
    fn button_activates_on_click() {
        let mut btn = Button::new(Rect::new(0, 0, 10, 3), "OK");
        // A click inside the rect activates and returns true.
        let r = btn.handle_input(WidgetInput::Click(5, 1));
        assert!(r);
        assert!(btn.active);
    }

    #[test]
    fn button_click_outside_does_not_activate() {
        let mut btn = Button::new(Rect::new(0, 0, 10, 3), "OK");
        assert!(!btn.handle_input(WidgetInput::Click(20, 20)));
        assert!(!btn.active);
    }

    #[test]
    fn text_input_append_and_pop() {
        let mut input = TextInput::new(Rect::new(0, 0, 20, 3), 10);
        input.push_char('A');
        input.push_char('B');
        input.push_char('C');
        assert_eq!(input.value, "ABC");
        input.pop_char();
        assert_eq!(input.value, "AB");
    }

    #[test]
    fn text_input_respects_max_len() {
        let mut input = TextInput::new(Rect::new(0, 0, 20, 3), 2);
        input.push_char('A');
        input.push_char('B');
        input.push_char('C');
        assert_eq!(input.value, "AB");
    }

    #[test]
    fn checkbox_toggles() {
        let mut cb = Checkbox::new(Rect::new(0, 0, 20, 3), "Option", false);
        assert!(!cb.checked);
        assert!(cb.handle_input(WidgetInput::Click(0, 0)));
        assert!(cb.checked);
        assert!(cb.handle_input(WidgetInput::Click(0, 0)));
        assert!(!cb.checked);
    }

    #[test]
    fn slider_sets_value_on_click() {
        let mut slider = Slider::new(Rect::new(0, 0, 30, 3), 0.0, 1.0, 0.5, "Vol");
        let r = slider.handle_input(WidgetInput::Click(25, 1));
        assert!(r);
        assert!(slider.value > 0.5);
    }

    #[test]
    fn list_moves_selection() {
        let mut list = ListWidget::new(
            Rect::new(0, 0, 20, 10),
            vec!["A".into(), "B".into(), "C".into()],
            5,
        );
        assert_eq!(list.selected, 0);
        list.move_selection(1);
        assert_eq!(list.selected, 1);
        list.move_selection(1);
        assert_eq!(list.selected, 2);
        // Can't move past the end.
        list.move_selection(1);
        assert_eq!(list.selected, 2);
        // Move back.
        list.move_selection(-1);
        assert_eq!(list.selected, 1);
    }

    #[test]
    fn tooltip_visibility() {
        let mut tip = Tooltip::new();
        assert!(!tip.visible);
        tip.show(5, 5, "Hello", 10);
        assert!(tip.visible);
        assert_eq!(tip.text, "Hello");
        tip.hide();
        assert!(!tip.visible);
    }

    #[test]
    fn draw_panel_sets_border() {
        let mut text = TextBuffer::new(20, 10);
        let theme = Theme::OBSIDIAN_SLATE;
        draw_panel(&mut text, Rect::new(2, 2, 10, 4), &theme, "Test");
        // Border should be '=' on top and bottom rows.
        assert_eq!(text.get(2, 2).unwrap().ch, b'=');
        assert_eq!(text.get(11, 2).unwrap().ch, b'=');
        // Title char.
        assert_eq!(text.get(3, 2).unwrap().ch, b'T');
    }
}
