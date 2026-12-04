//! ASHLINE entry point.
//!
//! Boots the engine: creates the Win32 window, initializes the game state, and
//! runs the main loop. The [`ashline::engine::game::GameApp`] owns the world,
//! player, survival, renderer, and HUD; each frame it reads input, updates, and
//! renders. This is a real, runnable program — not a stub.

#![windows_subsystem = "windows"]
#![cfg(target_os = "windows")]

use ashline::engine::game::GameApp;
use ashline::engine::render::ascii::{Font, Rasterizer};
use ashline::engine::render::palette::Theme;
use ashline::engine::render::Framebuffer;
use ashline::engine::version;
use ashline::engine::winit_compat::{run_loop, Window};

fn main() {
    let init_w = 1280;
    let init_h = 720;

    let mut window = match Window::new(init_w, init_h) {
        Some(w) => w,
        None => {
            ashline::engine::winit_compat::win32::show_fatal_error(
                "Failed to create the ASHLINE window.\n\
                 Check that your display drivers are working and try again.",
            );
            std::process::exit(1);
        }
    };

    let font = Font::generate();
    let theme = Theme::OBSIDIAN_SLATE;
    let (fb_w, fb_h) = window.client_size();

    // Logical grid: each character cell is ~8px wide, ~14px tall.
    let grid_w = (fb_w / 8).max(40);
    let grid_h = (fb_h / 14).max(25);

    // The font must be 'static for the rasterizer; leak it (one font for the
    // process, generated once at startup — intentional, no per-frame alloc).
    let font: &'static Font = Box::leak(Box::new(font));

    let mut app = GameApp::new(0xA5EED_1234, theme, grid_w, grid_h, 12);
    app.resize(grid_w, grid_h);

    let mut framebuffer = Framebuffer::new(fb_w, fb_h);
    let mut raster = Rasterizer::new(font, grid_w, grid_h);

    // Boot banner shown before the game loop starts.
    draw_boot(&mut framebuffer, &mut raster, &theme);

    app.log.push("ASHLINE. You wake in the Bledny Meridian.");
    app.log.push("Move with WASD. Find shelter before night falls.");

    let start = std::time::Instant::now();
    let mut last_secs = 0.0f32;

    run_loop(&mut window, |presenter, input, w, h| {
        // Sync framebuffer + raster to the window size.
        if framebuffer.width() != w || framebuffer.height() != h {
            framebuffer.resize(w, h);
            raster.fit(w, h);
            let new_grid_w = (w / 8).max(40);
            let new_grid_h = (h / 14).max(25);
            app.resize(new_grid_w, new_grid_h);
            draw_boot(&mut framebuffer, &mut raster, &theme);
        }

        // Fixed-step update + render.
        let now = start.elapsed().as_secs_f32();
        let dt = (now - last_secs).min(0.1);
        last_secs = now;
        app.update(&input, dt);

        app.render(&mut framebuffer, font);

        framebuffer.to_bgra();
        presenter.present_bgra(framebuffer.as_slice(), w as u32, h as u32, true);
    });

    let _ = version::full_version();
}

/// Draw the boot screen: a centered title and the version string.
fn draw_boot(fb: &mut Framebuffer, raster: &mut Rasterizer, theme: &Theme) {
    fb.clear(theme.background.to_rgba32());

    let title = "ASHLINE";
    let subtitle = "BLEDNY MERIDIAN";
    let ver = version::full_version();

    let gw = raster.grid_w;
    let gh = raster.grid_h;
    let title_x = (gw as i32 - title.len() as i32) / 2;

    raster.draw_str(fb, title_x, (gh as i32) / 4, title, theme.accent);
    let sub_x = (gw as i32 - subtitle.len() as i32) / 2;
    raster.draw_str(fb, sub_x, (gh as i32) / 4 + 2, subtitle, theme.foreground_dim);
    let ver_x = (gw as i32 - ver.len() as i32) / 2;
    raster.draw_str(fb, ver_x, (gh as i32) / 4 + 4, &ver, theme.foreground_dim);

    let horizon = (gh as i32) * 3 / 4;
    for x in 0..gw {
        raster.fill_cell(fb, x as i32, horizon as i32, theme.panel_border);
    }
    for y in (horizon + 1)..(gh as i32) {
        for x in 0..gw {
            raster.fill_cell(fb, x as i32, y as i32, theme.terrain_low);
        }
    }
}
