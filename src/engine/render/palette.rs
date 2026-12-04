//! Color palettes and theme tokens.
//!
//! A [`Theme`] is a set of named [`Color`] tokens the whole UI and world
//! renderer reference by semantic name (background, foreground, accent, etc.)
//! rather than by raw RGB. Switching themes is a pure data swap — no
//! re-layout. The named presets follow the design brief: Obsidian Slate,
//! Architectural Paper, Nordic Mist, Warm Sepia, Monochrome Ink, High Contrast.

/// A packed RGB color (8 bits per channel).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Color(pub u8, pub u8, pub u8);

impl Color {
    #[inline]
    pub const fn new(r: u8, g: u8, b: u8) -> Self { Color(r, g, b) }
    #[inline]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self { Color(r, g, b) }

    /// Pack into the RGBA8 u32 the framebuffer uses (alpha = 255).
    #[inline]
    pub fn to_rgba32(self) -> u32 {
        ((self.0 as u32) | ((self.1 as u32) << 8) | ((self.2 as u32) << 16)) | 0xFF_0000_00
    }

    /// Linear blend toward another color by `t` in [0,1].
    #[inline]
    pub fn blend(self, other: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| -> u8 {
            (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8
        };
        Color(mix(self.0, other.0), mix(self.1, other.1), mix(self.2, other.2))
    }

    /// Darken by a factor in [0,1] (1.0 = unchanged).
    #[inline]
    pub fn darken(self, f: f32) -> Color {
        Color((self.0 as f32 * f) as u8, (self.1 as f32 * f) as u8, (self.2 as f32 * f) as u8)
    }

    /// Lighten by a factor in [0,1] (1.0 = unchanged).
    #[inline]
    pub fn lighten(self, f: f32) -> Color {
        let g = 255.0 - (255.0 - self.0 as f32) * f;
        let b = 255.0 - (255.0 - self.1 as f32) * f;
        let a = 255.0 - (255.0 - self.2 as f32) * f;
        Color(g as u8, b as u8, a as u8)
    }
}

/// Semantic color tokens. Every UI element and world shader references these
/// by name, so a theme swap restyles the whole game at once.
#[derive(Clone, Copy)]
pub struct Theme {
    pub name: &'static str,
    pub background: Color,
    pub foreground: Color,
    pub foreground_dim: Color,
    pub accent: Color,
    pub accent_dim: Color,
    pub warning: Color,
    pub danger: Color,
    pub good: Color,
    pub panel: Color,
    pub panel_border: Color,
    pub shadow: Color,
    pub sky_day: Color,
    pub sky_night: Color,
    pub water: Color,
    pub terrain_low: Color,
    pub terrain_high: Color,
}

impl Theme {
    /// The default theme: Obsidian Slate — a deep, calm, low-saturation palette
    /// suited to the game's somber post-shift atmosphere.
    pub const OBSIDIAN_SLATE: Theme = Theme {
        name: "Obsidian Slate",
        background: Color::rgb(12, 14, 18),
        foreground: Color::rgb(224, 228, 235),
        foreground_dim: Color::rgb(150, 158, 170),
        accent: Color::rgb(196, 180, 128),
        accent_dim: Color::rgb(120, 110, 78),
        warning: Color::rgb(214, 178, 92),
        danger: Color::rgb(196, 96, 84),
        good: Color::rgb(120, 176, 138),
        panel: Color::rgb(22, 26, 33),
        panel_border: Color::rgb(60, 68, 80),
        shadow: Color::rgb(4, 5, 7),
        sky_day: Color::rgb(70, 86, 104),
        sky_night: Color::rgb(8, 12, 22),
        water: Color::rgb(44, 70, 92),
        terrain_low: Color::rgb(60, 70, 56),
        terrain_high: Color::rgb(150, 150, 160),
    };

    /// Architectural Paper — a warm, high-legibility paper-and-ink theme.
    pub const ARCHITECTURAL_PAPER: Theme = Theme {
        name: "Architectural Paper",
        background: Color::rgb(238, 232, 220),
        foreground: Color::rgb(38, 42, 48),
        foreground_dim: Color::rgb(96, 100, 108),
        accent: Color::rgb(150, 96, 56),
        accent_dim: Color::rgb(140, 110, 80),
        warning: Color::rgb(168, 120, 40),
        danger: Color::rgb(170, 60, 50),
        good: Color::rgb(56, 120, 72),
        panel: Color::rgb(248, 244, 234),
        panel_border: Color::rgb(170, 158, 130),
        shadow: Color::rgb(200, 192, 176),
        sky_day: Color::rgb(150, 168, 184),
        sky_night: Color::rgb(36, 40, 52),
        water: Color::rgb(90, 120, 140),
        terrain_low: Color::rgb(120, 130, 100),
        terrain_high: Color::rgb(70, 72, 78),
    };

    /// Nordic Mist — cool, desaturated, fog-and-stone.
    pub const NORDIC_MIST: Theme = Theme {
        name: "Nordic Mist",
        background: Color::rgb(28, 34, 42),
        foreground: Color::rgb(214, 222, 232),
        foreground_dim: Color::rgb(138, 150, 164),
        accent: Color::rgb(120, 168, 188),
        accent_dim: Color::rgb(78, 110, 128),
        warning: Color::rgb(200, 176, 120),
        danger: Color::rgb(188, 96, 88),
        good: Color::rgb(110, 168, 138),
        panel: Color::rgb(36, 44, 54),
        panel_border: Color::rgb(74, 88, 104),
        shadow: Color::rgb(6, 8, 12),
        sky_day: Color::rgb(120, 140, 160),
        sky_night: Color::rgb(12, 18, 30),
        water: Color::rgb(60, 92, 116),
        terrain_low: Color::rgb(78, 92, 84),
        terrain_high: Color::rgb(170, 178, 190),
    };

    /// Warm Sepia — amber-toned, old-map feel.
    pub const WARM_SEPIA: Theme = Theme {
        name: "Warm Sepia",
        background: Color::rgb(26, 22, 18),
        foreground: Color::rgb(232, 216, 188),
        foreground_dim: Color::rgb(160, 142, 110),
        accent: Color::rgb(214, 168, 96),
        accent_dim: Color::rgb(140, 110, 68),
        warning: Color::rgb(228, 180, 92),
        danger: Color::rgb(204, 96, 78),
        good: Color::rgb(150, 170, 110),
        panel: Color::rgb(38, 32, 26),
        panel_border: Color::rgb(88, 72, 54),
        shadow: Color::rgb(8, 6, 4),
        sky_day: Color::rgb(150, 130, 100),
        sky_night: Color::rgb(16, 14, 18),
        water: Color::rgb(72, 88, 96),
        terrain_low: Color::rgb(110, 96, 70),
        terrain_high: Color::rgb(190, 176, 148),
    };

    /// Monochrome Ink — pure grayscale for maximum focus.
    pub const MONO_INK: Theme = Theme {
        name: "Monochrome Ink",
        background: Color::rgb(10, 10, 10),
        foreground: Color::rgb(230, 230, 230),
        foreground_dim: Color::rgb(130, 130, 130),
        accent: Color::rgb(210, 210, 210),
        accent_dim: Color::rgb(120, 120, 120),
        warning: Color::rgb(190, 190, 190),
        danger: Color::rgb(220, 220, 220),
        good: Color::rgb(160, 160, 160),
        panel: Color::rgb(22, 22, 22),
        panel_border: Color::rgb(70, 70, 70),
        shadow: Color::rgb(2, 2, 2),
        sky_day: Color::rgb(90, 90, 90),
        sky_night: Color::rgb(6, 6, 8),
        water: Color::rgb(48, 48, 52),
        terrain_low: Color::rgb(60, 60, 60),
        terrain_high: Color::rgb(170, 170, 170),
    };

    /// High Contrast — accessibility-oriented, maximal legibility.
    pub const HIGH_CONTRAST: Theme = Theme {
        name: "High Contrast",
        background: Color::rgb(0, 0, 0),
        foreground: Color::rgb(255, 255, 255),
        foreground_dim: Color::rgb(220, 220, 220),
        accent: Color::rgb(255, 240, 160),
        accent_dim: Color::rgb(200, 180, 110),
        warning: Color::rgb(255, 220, 120),
        danger: Color::rgb(255, 120, 100),
        good: Color::rgb(180, 255, 200),
        panel: Color::rgb(20, 20, 20),
        panel_border: Color::rgb(255, 255, 255),
        shadow: Color::rgb(0, 0, 0),
        sky_day: Color::rgb(90, 120, 150),
        sky_night: Color::rgb(0, 0, 0),
        water: Color::rgb(60, 100, 140),
        terrain_low: Color::rgb(90, 90, 90),
        terrain_high: Color::rgb(220, 220, 220),
    };

    /// All built-in presets, in display order.
    pub const PRESETS: &'static [Theme] = &[
        Theme::OBSIDIAN_SLATE,
        Theme::ARCHITECTURAL_PAPER,
        Theme::NORDIC_MIST,
        Theme::WARM_SEPIA,
        Theme::MONO_INK,
        Theme::HIGH_CONTRAST,
    ];

    pub fn by_name(name: &str) -> Option<&'static Theme> {
        Self::PRESETS.iter().find(|t| t.name.eq_ignore_ascii_case(name))
    }
}
