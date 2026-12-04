# ASHLINE v1.0.0 — Release Notes

## Overview
ASHLINE is an atmospheric open-world ASCII survival game in Rust, targeting
Windows (x86_64-pc-windows-gnu) with **zero external dependencies**.

## Features
- **Procedural world**: value-noise terrain, 6 biomes (Coast, Fog Taiga,
  Industrial Valley, Alpine Highlands, Bog/Quarry, Deep Water), 16×16 chunk
  LRU cache.
- **Survival system**: 5 vitals (warmth, stamina, provisions, battery,
  health), dynamic weather (clear, fog, drizzle, rain, blizzard,
  thunderstorm), day/night cycle, per-cell atmospheric lighting, campfires.
- **Radio system**: analog tuner across 7600–10800 kHz, signal decoding
  (towers, NPCs, SOS, storyline), battery-gated.
- **Map & cartography**: full-screen topographic map, fog-of-war reveal,
  contour lines, waypoints, expedition notes, distance measurement, tower
  relay coverage.
- **Procedural audio**: WASAPI-free synthesis (wind, rain, thunder,
  footsteps, machinery, radio static/tones, ambient), procedural ambient
  music reacting to biome and danger.
- **Progression**: 5 towers with unique puzzles (align relay, decode signal,
  route power, calibrate, handshake), 3 storylines, gate system, win
  condition.
- **Traversal**: rowboat, rail dredge, tower-to-tower fast travel.
- **Encounters**: entity spawning, AI, stealth detection, trader economy
  with quests.
- **Save system**: atomic A/B writes with CRC32, autosave/quicksave,
  base64 export/import, registry-backed on Windows.
- **UI**: full screen manager (main menu, settings, save/load), RU+EN
  localization, codex for in-world mechanics documentation.
- **Animation**: procedural glyph animation (water, wind, fire, light),
  hitstop, micro-shake.

## Build
Requires only the Rust toolchain (no MSVC needed). The project builds via
the `x86_64-pc-windows-gnu` target using Rust's bundled `rust-lld` with
self-contained MinGW runtime. Run `build.bat release` for a release build.

A pre-built `ASHLINE.exe` (408 KB, x86_64, self-contained) is included in
the `dist/` folder and uploaded to Google Drive — run it directly on
Windows 10/11 with no installation required.

## Crash Fixes (v1.0.0 hotfix)
Fixed multiple Win32 FFI bugs that caused the exe to crash silently on launch:
- **`wide_no_null()` misuse**: `GetModuleHandleW("kernel32.dll")` and
  `LoadCursorW(IDC_ARROW)` were called with non-null-terminated strings.
  Windows read past the buffer, returning NULL → `CreateWindowExW` failed
  → silent `exit(1)`. Now uses `wide()` (null-terminated).
- **`UpdateLayeredWindow` wrong signature**: was passing a `LayeredBitmap`
  struct and a `Size` where Win32 expects a `BLENDFUNCTION` struct for the
  blend-info pointer. Added `BlendFunction { src, dst, ac, ax }` with
  `src_over()` (AC_SRC_OVER = 0x02).
- **`SetLayeredWindowAttributes` with `LWA_COLORKEY`**: made black pixels
  transparent, conflicting with per-pixel alpha blending. Removed
  `LWA_COLORKEY`, kept `LWA_ALPHA` only.
- **`present_bgra` null-pointer guards**: if DIB allocation failed,
  `hbitmap`/`dib` were null → `SetDIBits` would crash. Added guards.
- **`show_fatal_error()` via `MessageBoxW`**: startup failures now show a
  visible error dialog instead of silently exiting (console output is
  suppressed by `#![windows_subsystem = "windows"]` + `panic = "abort"`).
- Removed unused `LayeredBitmap` struct.

## Build Target Change
The project now builds via `x86_64-pc-windows-gnu` (GNU/MinGW) instead of
`x86_64-pc-windows-msvc`. This eliminates the MSVC dependency entirely —
the Rust toolchain's bundled `rust-lld` linker with self-contained MinGW
runtime produces a fully self-contained exe with no external DLLs. The
`shcore` library dependency was removed (DPI awareness is handled via
`SetProcessDpiAwarenessContext` from user32.dll).

## Verification
- `cargo build --target x86_64-pc-windows-gnu`: **success**, 0 errors
- `cargo build --release --target x86_64-pc-windows-gnu`: **success**
- Output: `dist/ASHLINE.exe` — 408 KB, valid PE32+ x86_64 GUI executable
- PE signature verified: Machine=0x8664 (64-bit), Subsystem=2 (GUI)
- `cargo test --lib`: 211 passed, 0 failed
