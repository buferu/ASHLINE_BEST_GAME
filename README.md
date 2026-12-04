# ASHLINE (Bledny Meridian)

An atmospheric open-world ASCII survival game in Rust for Windows.

## Requirements
- Windows 10/11 (x86_64)
- Rust toolchain (rustup)
- MSVC Build Tools (Visual Studio Build Tools with C++ workload)

## Build
```bat
build.bat release
```

The executable will be copied to `dist\ASHLINE.exe`.

## Run
Double-click `ASHLINE.exe` or run it from the command line.

## Controls
- **WASD / Arrow keys** — move
- **Shift** — sprint
- **C** — crouch (stealth)
- **M** — map
- **R** — radio tuner
- **N** — interact / note
- **Esc** — menu / close

## About
Zero external dependencies. Everything (terrain, fonts, audio, UI) is
generated procedurally in code. No external assets required.

See `ROADMAP.md` for the full development plan and `RELEASE_NOTES.md` for
version history.
