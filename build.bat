@echo off
REM ===========================================================================
REM  ASHLINE build script (Windows, x86_64-pc-windows-msvc)
REM  UTF-8, no console in the release binary.
REM
REM  Usage:
REM    build.bat            dev build  (opt-level 1, debug info)
REM    build.bat release    optimized release (opt-level 3, lto, strip, panic=abort)
REM    build.bat test       run the test suite
REM    build.bat clippy     run clippy with -D warnings
REM    build.bat pack       produce a max-compressed .7z of the release build
REM
REM  The release build requires the MSVC Build Tools (link.exe + the Windows
REM  SDK import libraries + CRT). lld-link is used when available; MSVC's
REM  link.exe is the fallback. The result is a single self-contained
REM  ASHLINE.exe with a static CRT — no external DLLs or assets.
REM ===========================================================================

setlocal enableextensions enabledelayedexpansion
chcp 65001 >nul

set "ROOT=%~dp0"
set "ROOT=%ROOT:~0,-1%"
cd /d "%ROOT%"

set "TARGET=x86_64-pc-windows-msvc"
set "MODE=%~1"
if "%MODE%"=="" set "MODE=dev"

echo.
echo ============================================================
echo   ASHLINE build  (mode: %MODE%)
echo ============================================================
echo.

REM ---- Verify the Rust toolchain -------------------------------------------
echo [1/6] Verifying Rust toolchain...
where rustc >nul 2>nul
if errorlevel 1 (
    echo   ERROR: rustc not found on PATH.
    echo   Install Rust from https://rustup.rs and add the toolchain to PATH.
    exit /b 1
)
where cargo >nul 2>nul
if errorlevel 1 (
    echo   ERROR: cargo not found on PATH.
    exit /b 1
)
for /f "tokens=2 delims= " %%v in ('rustc --version') do set "RUSTC_VER=%%v"
echo   rustc %RUSTC_VER%

REM ---- Verify the target is installed -------------------------------------
echo [2/6] Verifying target ^(%TARGET%^)...
rustup target list --installed 2>nul | findstr /i /c:"%TARGET%" >nul
if errorlevel 1 (
    echo   Target not installed. Installing...
    rustup target add %TARGET%
    if errorlevel 1 (
        echo   ERROR: failed to install target %TARGET%.
        exit /b 1
    )
) else (
    echo   target installed.
)

REM ---- Detect the linker ---------------------------------------------------
REM Prefer lld-link if present (faster, single-file); fall back to MSVC link.exe.
set "LINKER_FLAG="
where lld-link >nul 2>nul
if not errorlevel 1 (
    echo   Using lld-link as the linker.
    set "LINKER_FLAG=-C linker=lld-link"
) else (
    where link.exe >nul 2>nul
    if errorlevel 1 (
        echo   WARNING: neither lld-link nor link.exe found.
        echo   Install Visual Studio Build Tools with the C++ workload.
    ) else (
        echo   Using MSVC link.exe as the linker.
    )
)

REM ---- Mode dispatch ------------------------------------------------------
if /i "%MODE%"=="test" (
    echo [3/6] Running test suite...
    cargo test --target %TARGET% %LINKER_FLAG%
    if errorlevel 1 goto :fail
    echo [4/6] Tests passed.
    echo [5/6] Build script: tests OK.
    echo [6/6] Done.
    endlocal
    exit /b 0
)

if /i "%MODE%"=="clippy" (
    echo [3/6] Running clippy...
    cargo clippy --target %TARGET% --all-targets -- -D warnings
    if errorlevel 1 goto :fail
    echo [4/6] Clippy clean.
    echo [5/6] Build script: clippy OK.
    echo [6/6] Done.
    endlocal
    exit /b 0
)

if /i "%MODE%"=="pack" (
    call :ensure_release
    if errorlevel 1 goto :fail
    call :make_archive
    if errorlevel 1 goto :fail
    endlocal
    exit /b 0
)

REM ---- dev / release build -------------------------------------------------
if /i "%MODE%"=="dev" (
    echo [3/6] Building development profile...
    cargo build --target %TARGET% %LINKER_FLAG%
    if errorlevel 1 goto :fail
    set "PROFILE_DIR=debug"
) else if /i "%MODE%"=="release" (
    echo [3/6] Building optimized release profile...
    cargo build --release --target %TARGET% %LINKER_FLAG%
    if errorlevel 1 goto :fail
    set "PROFILE_DIR=release"
) else (
    echo   Unknown mode: %MODE%
    echo   Use: dev ^| release ^| test ^| clippy ^| pack
    exit /b 1
)

REM ---- Locate and copy the executable ---------------------------------------
echo [4/6] Locating executable...
set "EXE=%ROOT%\target\%TARGET%\%PROFILE_DIR%\ASHLINE.exe"
if not exist "%EXE%" (
    echo   ERROR: executable not found at %EXE%
    goto :fail
)
if not exist "%ROOT%\dist" mkdir "%ROOT%\dist"
copy /y "%EXE%" "%ROOT%\dist\ASHLINE.exe" >nul
echo   copied to dist\ASHLINE.exe

REM ---- Report size ---------------------------------------------------------
for %%f in ("%ROOT%\dist\ASHLINE.exe") do set "SIZE=%%~zf"
echo   size: !SIZE! bytes

REM ---- Done -----------------------------------------------------------------
echo [5/6] Build complete.
echo [6/6] Executable: %ROOT%\dist\ASHLINE.exe
echo.
endlocal
exit /b 0

REM ---- Subroutine: ensure a release build exists --------------------------
:ensure_release
if not exist "%ROOT%\dist\ASHLINE.exe" (
    echo   No release build found. Building release first...
    cargo build --release --target %TARGET% %LINKER_FLAG%
    if errorlevel 1 exit /b 1
    if not exist "%ROOT%\dist" mkdir "%ROOT%\dist"
    copy /y "%ROOT%\target\%TARGET%\release\ASHLINE.exe" "%ROOT%\dist\ASHLINE.exe" >nul
)
exit /b 0

REM ---- Subroutine: produce a max-compressed archive ------------------------
:make_archive
set "TS=%date:~0,4%%date:~5,2%%date:~8,2%_%time:~0,2%%time:~3,2%"
set "TS=%TS: =0%"
set "VER="
for /f "tokens=2 delims=+ " %%v in ('powershell -NoProfile -Command "(Get-Content Cargo.toml ^| Select-String '^version = ' ^| ForEach-Object { $_.Split('"')[1] })"') do set "VER=%%v"
if "%VER%"=="" set "VER=0.0.0"
set "ARCHIVE=%ROOT%\ASHLINE_v%VER%_%TS%_pack.7z"

echo [5/6] Packing archive...
where 7z >nul 2>nul
if errorlevel 1 (
    echo   ERROR: 7z not found. Install 7-Zip and add it to PATH.
    exit /b 1
)
REM Exclude target/, .git/, dist build intermediates, and junk.
7z a -t7z "%ARCHIVE%" ^
    -mx=9 -md=64m -mfb=273 -ms=on -mhc=on ^
    -m0=lzma2 -m1=lzma2 -m2=lzma2 -m3=lzma2 -mb0:1 -mb0:2 -mmt=on ^
    .\dist\ASHLINE.exe ^
    .\Cargo.toml .\Cargo.lock .\build.rs .\ROADMAP.md .\README.md ^
    .\src .\tests .\docs .\scripts .\LICENSE
if errorlevel 1 (
    echo   ERROR: 7z packing failed.
    exit /b 1
)

REM ---- Report size, ratio, SHA-256 -----------------------------------------
for %%f in ("%ARCHIVE%") do set "ARCH_SIZE=%%~zf"
echo   archive: %ARCHIVE%
echo   size: !ARCH_SIZE! bytes
where sha256sum >nul 2>nul
if errorlevel 1 (
    powershell -NoProfile -Command "Get-FileHash '%ARCHIVE%' -Algorithm SHA256 | ForEach-Object { Write-Host ('sha256: ' + $_.Hash) }"
) else (
    sha256sum "%ARCHIVE%"
)
echo [6/6] Archive ready.
exit /b 0

:fail
echo.
echo BUILD FAILED.
endlocal
exit /b 1
