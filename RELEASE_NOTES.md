# ASHLINE v1.0.0 — Release Notes

## Overview
ASHLINE is an atmospheric open-world ASCII survival game in Rust, targeting
Windows (x86_64-pc-windows-msvc) with **zero external dependencies**.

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
Requires Windows + MSVC. Run `build.bat release` for a release build.
