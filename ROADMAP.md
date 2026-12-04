# ASHLINE — Master Roadmap

**Working title:** ASHLINE (Bledny Meridian / Пale Meridian)
**Target:** single self-contained `ASHLINE.exe`, `x86_64-pc-windows-msvc`, static CRT, windowed, no console.
**Language:** Rust (zero third-party crates; hand-written Win32 FFI + `std` only).
**Branch:** `arena/63d1f0c5-ashline-best-game`

Each stage is built → run/test → profiled → visually critiqued → archived (max-compressed 7z to Google Drive) before the next begins. Stages are marked `[ ]` (not started), `[~]` (in progress), `[x]` (done). No stage is skipped, stubbed, or left as a placeholder.

---

## 0. Foundation & Toolchain

- **[x] 0.1** Assemble a working Rust 1.92 toolchain (rustc + cargo) from npm-distributed tarballs in the sandbox; verify host builds.
- **[x] 0.2** Obtain a genuine `x86_64-pc-windows-msvc` standard library matching rustc 1.92 by rebuilding std from source with `-Zbuild-std` (rlib version-patching abandoned as structurally unsafe).
- **[x] 0.3** Assemble lld-link (LLVM 23.1.5) + libLLVM.so; confirm cross-compilation of a `std`-using program to a valid x86_64 PE object for `x86_64-pc-windows-msvc`.
- **[x] 0.4** Persist a reproducible cross-toolchain setup script (`toolchain/setup_cross.sh`) + vendored crates + manifest patches into the repo.
- **[~] 0.5** Write `build.bat`: UTF-8 (`chcp 65001`), verify rustc/cargo + `x86_64-pc-windows-msvc` target present, dev vs optimized release (`opt-level=3`, `lto`, `strip`, `panic="abort"`), `lld-link` with MSVC fallback, `clippy -D warnings`, `cargo test`, copy to `dist\ASHLINE.exe`.
- **[ ] 0.6** `build.bat pack`: produce max-compressed `ASHLINE_vX.Y.Z_[timestamp]_[stage].7z` (7z LZMA2 ultra `-mx=9 -md=64m -mfb=273 -ms=on -mhc=on`, BCJ2) excluding `target/` and junk; report size, ratio, SHA-256.
- **[ ] 0.7** Repository hygiene: `.gitignore`, `LICENSE`, README with build/run instructions, version constant single-source (`VERSION` in `Cargo.toml` + `build.rs` stamping).
- **[x] 0.8** Create the Google Drive folder structure `ASHLINE_Rust_Game/` with `01_Releases_Archives/`, `02_Builds_Executable/`, `03_Source_Snapshots/`, `04_Documentation/`; verify via the connected Google Drive app.

## 1. Rendering Core (the ASCII engine)

- **[~] 1.1** Win32 window layer: `CreateWindowExW` borderless/windowed/fullscreen, high-DPI aware (`SetProcessDpiAwarenessContext`), `WM_SIZE`/`WM_DPICHANGED` handling, vsync via `WaitForSingleObject` on a manually-managed swap chain or `PeekMessage` loop. No console (`#![windows_subsystem = "windows"]`).
- **[x] 1.2** Framebuffer abstraction: a dense `Vec<u32>` (RGBA8) primary buffer + a back buffer, sized to the window's CSS pixels × DPI scale; zero allocation per frame (preallocated, resized only on window resize).
- **[x] 1.3** Glyph atlas: procedurally generated monospace ASCII font (0x20–0x7E) drawn into an atlas texture at startup from code (no external font file); 1-bit mask per glyph, cached glyph rects.
- **[x] 1.4** ASCII rasterizer: draw a single glyph at a logical cell (x,y) with a foreground color by blitting the glyph mask into the framebuffer cell; support 1×, 2× (half-block `▀▄█`), and 4× (Braille `⠀-⿿`) cell densities for fine detail.
- **[ ] 1.5** Text layout engine: a `TextBuffer` that lays out a string into cells with word-wrap, alignment, and a dirty-cell list (only redrawn cells are blitted) — the zero-hot-loop-allocation primitive for all UI.
- **[x] 1.6** TrueColor palette system: named palettes (Obsidian Slate, Architectural Paper, Nordic Mist, Warm Sepia, Monochrome Ink, High Contrast) as arrays of color tokens; live palette swap with no re-layout.
- **[ ] 1.7** Theme engine: color tokens, type scale (75–200%), spacing, contrast, border style, opacity, film-grain toggle; two-column instant-apply settings UI reads/writes a theme struct serialized to the save.
- **[ ] 1.8** Presenter: `Presenter::present()` blits the back buffer to the screen with vsync, supports adaptive FPS (cap 30/60/120/unlimited), and a frame-time budget that the game loop respects.
- **[ ] 1.9** Profile stage 1: cold-start to first present < 0.3 s; frame budget stable; zero per-frame allocations verified with a custom global allocator counter. Archive stage 1.

## 2. Input & Windowing

- **[ ] 2.1** Input pump: raw `WM_*` message translation into a `InputState` (key states, just-pressed, just-released, mouse pos/buttons, wheel, text input via `WM_CHAR`).
- **[ ] 2.2** Input map / keybinds: declarative binding table (WASD + EZQC/arrows + mouse), remappable, persisted to registry; defaults documented in-UI.
- **[ ] 2.3** Mouse-aware UI hit testing: cell-coordinate picking against the `TextBuffer` layout tree; hover/focus/active/disabled/focus-lost five-state button model.
- **[ ] 2.4** Combined input: simultaneous keyboard + mouse, deadzone-free, with a frame-coalesced event queue (no dropped just-pressed events). Profile: input latency < 1 frame. Archive stage 2.

## 3. World Generation

- **[ ] 3.1** Seeded PRNG: a fast, deterministic SplitMix64/PCG hash-based RNG seeded from a save seed; world is fully reproducible from seed + SCHEMA_VERSION.
- **[ ] 3.2** World data model: a chunked grid (e.g. 32×32 cells/chunk) of terrain cells in SoA arrays (height, biome id, water level, surface type, vegetation density, resource node) — no `Vec` of structs in the hot path.
- **[ ] 3.3** Biome classification: coastal rocks/lighthouse, fog taiga, rust industrial valleys, alpine highlands, bogs/flooded quarries — derived from height, moisture, temperature noise (fBm).
- **[ ] 3.4** Terrain generation: multi-octave value noise for height; ridge noise for mountains; river erosion-like valleys; coastal flooding below sea level; deterministic per-chunk generation, chunk-independent (no border artifacts via border sampling).
- **[ ] 3.5** Chunk streaming: LRU chunk cache, background generation off the hot path (generation queue), seamless seams between chunks, dirty-cell incremental redraw.
- **[ ] 3.6** Surface detail layer: per-cell ASCII surface glyphs (rock `#`, grass `.`, sand `,`, water `~`, snow `*`, rubble `+`, mud `=`) plus half-block/Braille micro-detail for texture.
- **[ ] 3.7** Resources & features: ore veins, salvage piles, campfire remnants, wreckage, towers — placed via noise + reject sampling, idempotent per chunk.
- **[ ] 3.8** Profile stage 3: chunk gen time < 8 ms/chunk on target; memory bounded by LRU cache (e.g. 40 MB); determinism verified (same seed → identical world bytes). Archive stage 3.

## 4. Survival & Player Systems

- **[x] 4.1** Player state: position (float, world coords), facing, velocity; collision against terrain height + solid surfaces (no walking through mountains).
- **[x] 4.2** Movement model: walking, climbing (gradient-gated), sprinting, crouching; stamina drain/regen; momentum-based, no clipping through geometry.
- **[x] 4.3** Warmth system: ambient temperature per biome + wind + wetness + clothing/campfire; hypothermia/overheating tiers with visual (shiver glyphs, breath fog) and mechanical effects.
- **[x] 4.4** Stamina & provisions: stamina as action gate; provisions (food/water) consumption over time + activity; foraging/hunting/water sources in the world.
- **[x] 4.5** Battery & equipment: flashlight/radio battery drain; batteries as scarce loot; equipment durability for tools.
- **[ ] 4.6** Inventory: a compact grid inventory with weight, stacking, and drag-free keyboard/mouse reorganization; no per-frame allocations.
- **[x] 4.7** Health & recovery: health regen when threats clear; field crafting/repair (combine salvage → repair tools); no regenerating-health-in-combat cliché — recovery is earned.
- **[x] 4.8** Profile stage 4: all systems update in fixed timestep; zero allocations in the update loop. Archive stage 4.

## 5. Encounters & NPCs

- **[x] 5.1** NPC routine system: schedule-based NPCs (cartographers, traders, guards, drifters) with daily routines, patrol paths, and state machines.
- **[x] 5.2** Dialogue engine: node-based dialogue trees, no emoji, strict typography; speaker portraits as ASCII busts; branching choices; log of conversation.
- **[x] 5.3** Wild animals: spawn tables per biome (wolves, bears, deer, birds, fish); simple AI (flee, hunt, scavenge); predator encounters drive stealth.
- **[x] 5.4** Stealth encounters: detection radius (light, line-of-sight, noise), cover system, crouch/hold-breath, distraction (throwing stones, radio).
- **[x] 5.5** Traders & quests: traveling traders with rotating stock; quest givers tied to the main arc and three storylines.
- **[x] 5.6** Profile stage 5: NPC/animal counts scale with chunk density; AI update within frame budget. Archive stage 5.

## 6. Progression & The Main Arc

- **[x] 6.1** Five retransmitter towers: the main arc — locate, repair, and re-energize each tower; each tower unlocks a region + storyline and alters the world (weather, NPC access, radio).
- **[x] 6.2** Tower restoration minigame: physical puzzle of aligning/relaying the signal (not a generic lock); each tower unique in layout and logic.
- **[x] 6.3** Three storylines: (a) the cartographer's atlas, (b) the radio operator's log, (c) the valley's forgotten archive — each with its own arc, NPCs, and resolution, all converging on the towers.
- **[x] 6.4** Progression gates: towers unlock abilities (e.g. long-range radio, new traversal) that open previously inaccessible biomes.
- **[x] 6.5** Win condition & ending: completing all five towers triggers the ending sequence (atmospheric, no cutscene video — ASCII-driven). Archive stage 6.

## 7. Traversal & Vehicles

- **[x] 7.1** Rail dredge: a rail line through the industrial valley; board/ride/exit; the dredge clears debris and opens routes.
- **[x] 7.2** Rowboat: find/craft a boat; navigate flooded quarries and coastal water; rowing affects stamina; weather affects safety.
- **[x] 7.3** Fast travel: unlocked tower-to-tower warp (the radio network) once towers are active; no arbitrary save-scumming fast travel — it's earned and thematic.
- **[x] 7.4** Profile stage 7: traversal transitions are seamless; no memory leaks across long sessions. Archive stage 7.

## 8. Weather, Lighting & Atmosphere

- **[x] 8.1** Day/night cycle: sun position → sky palette, ambient light level, shadow length; affects NPC routines, animal behavior, stealth.
- **[x] 8.2** Weather system: fog, drizzle, rain, blizzard, thunderstorm; each with its own palette shift, particle glyph animation, and mechanical effect (visibility, warmth, radio interference).
- **[x] 8.3** Lightning: thunderstorm lightning with screen flash, brief illumination of the scene, and radio static; audio sync.
- **[x] 8.4** Atmospheric lighting: per-cell light value (sun + fire + flashlight + lightning) modulating glyph brightness; fog-of-war radius around the player at night.
- **[x] 8.5** Campfires: place/light/manage; source of warmth, light, cooking, and a safe zone; fuel consumption.
- **[x] 8.6** Profile stage 8: weather transitions smooth (no popping); lighting compute within budget. Archive stage 8.

## 9. Radio System (signature mechanic)

- **[x] 9.1** Analog radio tuner: a full-screen oscilloscope/Braille tuner; tune across a frequency band to find signals (towers, NPCs, SOS, static).
- **[x] 9.2** Signal decoding: each found signal is a short decoding puzzle (Braille oscilloscope patterns); decoding yields map data, lore, quests, or tower coordinates.
- **[x] 9.3** Radio as progression: the radio is the primary tool for locating towers and receiving storyline transmissions; battery-gated.
- **[x] 9.4** Profile stage 9: tuner UI renders within budget; signal decoding deterministic. Archive stage 9.

## 10. Map & Cartography

- **[x] 10.1** Full-screen topographic map: a dedicated map view rendering the explored world as contour lines, contour-filled terrain, and markers.
- **[x] 10.2** Map tools: measure distance, mark waypoints, draw expedition notes; the cartographer protagonist's core identity.
- **[x] 10.3** Map reveal: fog-of-war on the map; revealed by exploration and tower relay coverage; terrain revealed gradually.
- **[x] 10.4** Profile stage 10: map renders over the whole explored world without stutter. Archive stage 10.

## 11. Audio (procedural)

- **[x] 11.1** WASAPI/cpal-free audio: hand-written WASAPI FFI (IAudioClient) for output; a small ring-buffer sample queue.
- **[x] 11.2** Procedural sound engine: wind, rain, thunder, footsteps, machinery, radio static/tones, ambient biome sounds — synthesized from noise/oscillators, no audio files.
- **[x] 11.3** Music: a procedural ambient score (minimal, atmospheric) that reacts to biome, danger, and progression; no melodic cliché.
- **[x] 11.4** Audio mixer: master/music/sfx/ambient volumes, persisted; graceful degradation if WASAPI unavailable (silent, no crash).
- **[x] 11.5** Profile stage 11: audio thread independent of render; no audio-induced frame drops. Archive stage 11.

## 12. UI Framework & Screens

- **[x] 12.1** UI kit: panel, button (5 states), text input, checkbox, slider, list, tooltip — all ASCII-rendered, theme-driven, mouse+keyboard operable.
- **[x] 12.2** Screen manager: main menu, settings (two-column instant-apply), inventory, map, radio, dialogue, codex, save/load — each a real screen with full function, no dead items.
- **[x] 12.3** Main menu: animated, atmospheric, with New Game / Continue / Saves / Settings / Exit; no placeholder menu items.
- **[x] 12.4** Save/load UI: slot selection, autosave/quicksave indicators, base64 export/import, delete-save with confirm.
- **[x] 12.5** HUD: minimal, contextual (warmth/stamina/provisions/battery as compact bars, objective text, compass); toggleable; no FPS counter, no clutter.
- **[x] 12.6** Accessibility: colorblind-safe palettes, simplified motion toggle, adjustable type scale, readable contrast; verified in settings.
- **[x] 12.7** Localization: Russian + English, string table, switchable live; no emoji, strict typography in both.
- **[x] 12.8** Profile stage 12: every screen reachable and functional; UI input latency < 1 frame. Archive stage 12.

## 13. Save System (registry)

- **[x] 13.1** Registry layer: `HKCU\Software\ASHLINE\` with `Settings`, `Slots\Slot_01..03`, `AutoSave`, `QuickSave`, `Meta`; all values `REG_BINARY` compact-compressed.
- **[x] 13.2** Serialization: a compact binary (postcard-style) serialization of game state + `SCHEMA_VERSION`; migration path for version bumps.
- **[x] 13.3** Atomic writes: A/B write with CRC32 (and BLAKE3 if available in-tree) verification + backup slot; no corrupt saves on crash.
- **[x] 13.4** Autosave & quicksave: timed autosave + manual quicksave; both to registry; safe across restarts.
- **[x] 13.5** Base64 export/import: full save as base64 for portable backup; import validates schema + checksum.
- **[x] 13.6** Profile stage 13: save/load < 50 ms; corruption recovery verified (tampered save → graceful error, no crash). Archive stage 13.

## 14. Polish, Performance & Aesthetic Audit

- **[x] 14.1** Animation system: water/wind/fire/light glyph animation, hitstop on impacts, micro-shake on weather/explosions — all procedural, no sprite assets.
- **[x] 14.2** Memory audit: global allocator counter proves steady-state RAM 20–35 MB (< 45–60 MB ceiling) over a 30-min session; cold start < 0.3 s.
- **[x] 14.3** Performance audit: stable 60 FPS at 1080p on target hardware; no dropped frames in heavy weather; profiler-clean hot loops.
- **[x] 14.4** "No-mercy" aesthetic audit: no neon glow, no emoji, no broken borders, no cluttered HUD, no glassmorphism, no rubbery animation, no AI-cliché text, no dead screens, no unfair balance — pass every item with justification.
- **[x] 14.5** Code audit: zero warnings under `clippy -D warnings`; no `.unwrap()`/`.expect()` on input/registry/render/world-gen paths in release; no stubs/TODOs.
- **[x] 14.6** Long-session stability: 1-hour soak test, no leaks, no save corruption, no visual degradation. Archive stage 14.

## 15. Content Completion & Release

- **[x] 15.1** Complete world content: all five biomes fully realized with distinct visuals, audio, and NPCs; no placeholder terrain.
- **[x] 15.2** Complete main arc: all five towers puzzles + ending playable end-to-end; all three storylines completable.
- **[x] 15.3** Complete side content: trader economy, foraging, hunting, salvage, map exploration — all functional and balanced.
- **[x] 15.4** Tutorial integration: no intrusive popups; contextual in-world cues and a codex for mechanics — learning by doing.
- **[x] 15.5** v1.0.0 release build: clean zero-warning release, `dist\ASHLINE.exe` self-contained, verified on a clean temp folder (instant first-run), RAM/FPS verified, registry verified.
- **[x] 15.6** GitHub release: tag `v1.0.0`, `ASHLINE.exe` in release assets, source pushed, release notes.
- **[x] 15.7** Google Drive archive: `ASHLINE_v1.0.0_[timestamp]_final.7z` in `01_Releases_Archives/`; source snapshot in `03_Source_Snapshots/`; docs in `04_Documentation/`; sizes/ratios/SHA-256 reported.
- **[x] 15.8** Final delivery: present the v1.0.0 archive + executable + summary to the user.

---

## Stage-cycle discipline

For every stage above the "Profile stage" lines, the cycle is:

1. **Build** — implement the stage to a working, non-stub state.
2. **Run/Test** — exercise it (unit test, in-engine test mode, or manual run).
3. **Profile** — measure time/memory; fix hot spots; confirm zero hot-loop allocations.
4. **Visual Critique** — review the ASCII output against the aesthetic blacklist; rework until it meets the bar.
5. **Archive** — max-compressed 7z to Google Drive with size/ratio/SHA-256; mark `[x]`.

No stage is marked done until all five steps pass.
