//! Rendering core — the ASCII framebuffer and color system.
//!
//! The engine renders to a dense RGBA8 framebuffer (`Framebuffer`). The
//! [`ascii`] submodule rasterizes glyphs into it; the [`palette`] submodule
//! defines the named color tokens. The window's [`Presenter`] blits the
//! framebuffer to the screen. No per-frame allocations.

pub mod ascii;
pub mod glyph;
pub mod palette;
pub mod text;
pub mod world_renderer;

pub use text::{Align, Cell, TextBuffer};
pub use world_renderer::WorldRenderer;

/// A dense RGBA8 framebuffer of `width × height` physical pixels.
///
/// Pixels are stored row-major, top-down, in RGBA order. The presenter
/// converts to BGRA at blit time. The buffer is preallocated and resized in
/// place; the hot render loop never allocates.
pub struct Framebuffer {
    width: usize,
    height: usize,
    /// RGBA8 pixels, length = width*height.
    pixels: Vec<u32>,
}

impl Framebuffer {
    pub fn new(width: usize, height: usize) -> Self {
        let pixels = vec![0u32; width.saturating_mul(height)];
        Framebuffer { width, height, pixels }
    }

    pub fn resize(&mut self, width: usize, height: usize) {
        if width == self.width && height == self.height {
            return;
        }
        self.width = width;
        self.height = height;
        self.pixels.resize(width.saturating_mul(height), 0);
    }

    pub fn width(&self) -> usize { self.width }
    pub fn height(&self) -> usize { self.height }
    pub fn as_slice(&self) -> &[u32] { &self.pixels }
    pub fn as_mut_slice(&mut self) -> &mut [u32] { &mut self.pixels }

    /// Set a single pixel (RGBA8). Clamps out-of-bounds.
    #[inline]
    pub fn set_pixel(&mut self, x: usize, y: usize, rgba: u32) {
        if x < self.width && y < self.height {
            self.pixels[y * self.width + x] = rgba;
        }
    }

    /// Fill the whole buffer with one color.
    pub fn clear(&mut self, rgba: u32) {
        self.pixels.fill(rgba);
    }

    /// Convert the internal RGBA buffer to BGRA in-place for the presenter.
    pub fn to_bgra(&mut self) {
        for p in self.pixels.iter_mut() {
            let r = (*p & 0xFF) as u32;
            let g = ((*p >> 8) & 0xFF) as u32;
            let b = ((*p >> 16) & 0xFF) as u32;
            let a = (*p >> 24) & 0xFF;
            *p = (a << 24) | (b << 16) | (g << 8) | r;
        }
    }
}
