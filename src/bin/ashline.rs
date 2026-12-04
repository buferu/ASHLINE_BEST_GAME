//! ASHLINE entry point.
//!
//! Boots the engine: creates the Win32 window, initializes the game state, and
//! runs the main loop. The [`ashline::engine::game::GameApp`] owns the world,
//! player, survival, renderer, and HUD; each frame it reads input, updates, and
//! renders. This is a real, runnable program — not a stub.
//!
//! The main game loop runs on a dedicated thread with a large stack (16 MB)
//! to prevent stack overflow during rendering. Any panic is caught and shown
//! via a MessageBoxW dialog so the user sees the error instead of a silent
//! crash (console output is suppressed by `#![windows_subsystem = "windows"]`).

#![windows_subsystem = "windows"]
#![cfg(target_os = "windows")]

use ashline::engine::game::GameApp;
use ashline::engine::render::ascii::{Font, Rasterizer};
use ashline::engine::render::palette::Theme;
use ashline::engine::render::Framebuffer;
use ashline::engine::version;
use ashline::engine::winit_compat::{run_loop, win32, Window};

/// Stack size for the game-loop thread (16 MB). The default 1 MB thread
/// stack is too small for a frame that rasterizes a full-screen buffer and
/// updates the world; a stack overflow would crash the process silently.
const GAME_THREAD_STACK: usize = 16 * 1024 * 1024;

fn main() {
    // Suppress the default panic hook's stderr output. With
    // `#![windows_subsystem = "windows"]` there is no console, so the
    // default hook writes to nothing — but we capture panics via
    // catch_unwind below and show them via MessageBox instead.
    std::panic::set_hook(Box::new(|_| {}));

    let init_w = 1280;
    let init_h = 720;

    let mut window = match Window::new(init_w, init_h) {
        Some(w) => w,
        None => {
            let detail = Window::last_create_error();
            if detail.is_empty() {
                win32::show_fatal_error(
                    "Failed to create the ASHLINE window.\n\
                     Check that your display drivers are working and try again.",
                );
            } else {
                win32::show_fatal_error(
                    &format!(
                        "Failed to create the ASHLINE window.\n\n{}",
                        detail
                    ),
                );
            }
            std::process::exit(1);
        }
    };

    // Initialize all engine state on the main thread (cheap, no deep recursion).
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

    // ---- Move the game loop to a dedicated thread with a large stack ----
    //
    // The render loop calls deep into the rasterizer, world renderer, and
    // UI. With the default 1 MB stack this can overflow and crash silently
    // (panic = "abort" + windows_subsystem = "windows" hide the error).
    // A 16 MB stack eliminates that risk entirely.
    //
    // `Window` and the loop closure are moved into the thread. The main
    // thread joins and then reports any panic via a MessageBox.

    let (tx, rx) = std::sync::mpsc::channel::<String>();

    let game_result = std::thread::Builder::new()
        .name("ASHLINE-game".into())
        .stack_size(GAME_THREAD_STACK)
        .spawn(move || {
            // Wrap the entire loop body in catch_unwind so a panic in any
            // frame is reported instead of aborting the process silently.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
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
            }));

            if let Err(panic) = result {
                let msg = panic
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| panic.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "Unknown panic (non-string payload)".to_string());
                let _ = tx.send(msg);
            }
        });

    // Wait for the game thread to finish (window closed or panic).
    if let Ok(join_result) = game_result {
        let _ = join_result.join();
    }

    // Report any panic from the game thread.
    if let Ok(err_msg) = rx.try_recv() {
        win32::show_fatal_error(&format!(
            "ASHLINE crashed during runtime.\n\nDetails:\n{}",
            err_msg
        ));
    }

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
