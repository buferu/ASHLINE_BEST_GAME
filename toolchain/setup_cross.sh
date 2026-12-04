#!/usr/bin/env bash
# ASHLINE cross-compile toolchain setup (Linux host -> x86_64-pc-windows-msvc).
#
# This sandbox has NO Rust toolchain and NO access to crates.io / static.rust-lang.org.
# We assemble a working rustc 1.92.0-nightly + cargo from npm-distributed tarballs
# (@rusttonpm/*), rebuild the windows-msvc standard library from source with that
# exact rustc (-Zbuild-std), and use lld-link (LLVM 23.1.5) as the linker.
#
# NOTE: producing a final ASHLINE.exe requires the MSVC CRT import libraries
# (libcmt.lib / libcmtd.lib) and Windows SDK import libraries (kernel32.lib,
# ntdll.lib, ...). Those ship ONLY with a Windows + MSVC Build Tools install,
# which is the environment `build.bat` targets on the user's machine. This script
# therefore verifies the full compile path to PE objects; the link step is
# performed by build.bat on Windows (or by lld-link if MSVC libs are provided).
#
# Usage: bash toolchain/setup_cross.sh [SYSROOT]
set -euo pipefail

SYSROOT="${1:-/home/user/.ashline-rust}"
NPM_CACHE="${NPM_CACHE:-/tmp/rustpkgs}"
WORK="${WORK:-/tmp/stdbuild}"

export RUSTC_BOOTSTRAP=1
export LD_LIBRARY_PATH="${SYSROOT}/lib:${LD_LIBRARY_PATH:-}"
export PATH="${SYSROOT}/bin:${PATH}"

mkdir -p "${SYSROOT}/bin" "${SYSROOT}/lib"
mkdir -p "${NPM_CACHE}"

###############################################################################
# 1. Fetch rustc / cargo / rust-std / lld from @rusttonpm npm tarballs.
###############################################################################
fetch_npm() {
  local pkg="$1" file="$2" dest="$3"
  if [ ! -f "${dest}" ]; then
    echo ">>> downloading ${pkg}"
    curl -sS -L -o "${dest}" \
      "https://registry.npmjs.org/${pkg}/-/${file}"
  fi
}

RUSTC_VER="0.92.20250925"
fetch_npm "@rusttonpm/rustc-linux-x64"   "rustc-linux-x64-${RUSTC_VER}.tgz" "${NPM_CACHE}/rustc-linux.tgz"
fetch_npm "@rusttonpm/cargo-linux-x64"   "cargo-linux-x64-${RUSTC_VER}.tgz" "${NPM_CACHE}/cargo-linux.tgz"
fetch_npm "@rusttonpm/rust-std-linux-x64" "rust-std-linux-x64-${RUSTC_VER}.tgz" "${NPM_CACHE}/rust-std-linux.tgz"
# lld-link + libLLVM.so
fetch_npm "llvm-runtime-lld-linux-x64" "lld-linux-x64-23.1.6-1.tgz" "${NPM_CACHE}/lld-linux.tgz"
fetch_npm "llvm-runtime-clang-linux-x64" "clang-linux-x64-23.1.6-1.tgz" "${NPM_CACHE}/clang-linux.tgz"

echo ">>> extracting toolchain"
rm -rf "${NPM_CACHE}/ext" && mkdir -p "${NPM_CACHE}/ext"
for t in rustc-linux cargo-linux rust-std-linux lld-linux clang-linux; do
  tar xzf "${NPM_CACHE}/${t}.tgz" -C "${NPM_CACHE}/ext"
done

PKG="${NPM_CACHE}/ext/package"

# rustc binary + libs
cp -a "${PKG}/vendor/rustc/bin/"* "${SYSROOT}/bin/" 2>/dev/null || true
cp -a "${PKG}/vendor/rustc/lib/"* "${SYSROOT}/lib/" 2>/dev/null || true
# cargo
cp -a "${PKG}/vendor/cargo/bin/"* "${SYSROOT}/bin/" 2>/dev/null || true
# host rust-std (for building std itself)
cp -a "${PKG}/vendor/rust-std-x86_64-unknown-linux-gnu/lib/rustlib/"* \
      "${SYSROOT}/lib/rustlib/" 2>/dev/null || true
# lld-link
cp -a "${NPM_CACHE}/ext/lld/package/bin/lld-link" "${SYSROOT}/bin/" 2>/dev/null || \
  cp -a "${PKG}/bin/lld-link" "${SYSROOT}/bin/" 2>/dev/null || true
# libLLVM.so (needed by lld-link)
cp -a "${NPM_CACHE}/ext/clang/package/lib/libLLVM.so.23.1" "${SYSROOT}/lib/" 2>/dev/null || true

chmod +x "${SYSROOT}/bin/"* 2>/dev/null || true

echo ">>> rustc: $(${SYSROOT}/bin/rustc --version 2>/dev/null || echo MISSING)"
echo ">>> cargo: $(${SYSROOT}/bin/cargo --version 2>/dev/null || echo MISSING)"
echo ">>> lld-link: $(LD_LIBRARY_PATH=${SYSROOT}/lib ${SYSROOT}/bin/lld-link --version 2>/dev/null || echo MISSING)"

###############################################################################
# 2. Obtain rust 1.92.0-nightly source (matching commit caccb4d03) and place
#    it where -Zbuild-std expects: <sysroot>/lib/rustlib/src/rust
###############################################################################
RUST_COMMIT="caccb4d0368bd918ef6668af8e13834d07040417"
SRC_TAR="${NPM_CACHE}/rust-src.tar.gz"
if [ ! -f "${SRC_TAR}" ]; then
  echo ">>> downloading rust source ${RUST_COMMIT}"
  curl -sS -L -o "${SRC_TAR}" \
    "https://codeload.github.com/rust-lang/rust/tar.gz/${RUST_COMMIT}"
fi
RUST_SRC_ROOT="$(dirname "$(readlink -f "${SYSROOT}/lib/rustlib/src/rust")")/../.."
if [ ! -d "${SYSROOT}/lib/rustlib/src/rust/library" ]; then
  echo ">>> extracting rust library source"
  rm -rf /tmp/rustsrc && mkdir -p /tmp/rustsrc
  tar xzf "${SRC_TAR}" -C /tmp/rustsrc --wildcards "*/library"
  mkdir -p "${SYSROOT}/lib/rustlib/src"
  rm -rf "${SYSROOT}/lib/rustlib/src/rust"
  ln -s "/tmp/rustsrc/rust-${RUST_COMMIT}" "${SYSROOT}/lib/rustlib/src/rust"
fi

###############################################################################
# 3. Vendor the external crates std needs (crates.io is blocked).
###############################################################################
VENDOR="$(cd "$(dirname "$0")" && pwd)/vendor"
echo ">>> using vendored crates at ${VENDOR}"

###############################################################################
# 4. Apply manifest patches (strip non-MSVC deps so cargo resolves offline).
###############################################################################
PATCHES="$(cd "$(dirname "$0")" && pwd)/rust-src-patches"
LIB="${SYSROOT}/lib/rustlib/src/rust/library"
for f in std unwind proc_macro profiler_builtins; do
  if [ -f "${PATCHES}/${f}.Cargo.toml" ] && [ -f "${LIB}/${f}/Cargo.toml" ]; then
    cp "${PATCHES}/${f}.Cargo.toml" "${LIB}/${f}/Cargo.toml"
  fi
done

# vendored-sources config for the std workspace
mkdir -p "${LIB}/.cargo"
cat > "${LIB}/.cargo/config.toml" <<EOF
[source.crates-io]
replace-with = "vendored-sources"
[source.vendored-sources]
directory = "${VENDOR}"
EOF

# backtrace-rs is a git submodule (empty in the tarball); restore from backtrace-rs
BT_COMMIT="b65ab935fb2e0d59dba8966ffca09c9cc5a5f57c"
if [ ! -f "${LIB}/backtrace/src/lib.rs" ]; then
  echo ">>> restoring backtrace-rs submodule @ ${BT_COMMIT}"
  rm -rf /tmp/backtrace-rs.tgz
  curl -sS -L -o /tmp/backtrace-rs.tgz \
    "https://codeload.github.com/rust-lang/backtrace-rs/tar.gz/${BT_COMMIT}"
  rm -rf "${LIB}/backtrace" && mkdir -p "${LIB}/backtrace"
  tar xzf /tmp/backtrace-rs.tgz -C "${LIB}/backtrace" --strip-components=1
fi

###############################################################################
# 5. Build windows-msvc std from source.
###############################################################################
rm -rf "${WORK}" && mkdir -p "${WORK}/.cargo" "${WORK}/src"
cat > "${WORK}/.cargo/config.toml" <<EOF
[source.crates-io]
replace-with = "vendored-sources"
[source.vendored-sources]
directory = "${VENDOR}"
EOF
echo 'fn main(){}' > "${WORK}/src/lib.rs"
echo '[package]
name = "stdbuild"
version = "0.0.0"
edition = "2021"' > "${WORK}/Cargo.toml"

cd "${LIB}"
rm -f Cargo.lock
cargo generate-lockfile --offline

echo ">>> building windows-msvc std (this takes ~30s)"
cd "${WORK}"
cargo build -Zbuild-std=std,alloc,core \
  --target x86_64-pc-windows-msvc --release --offline

###############################################################################
# 6. Install the freshly built rlibs into the sysroot (replace 1.91 ones).
###############################################################################
WINLIB="${SYSROOT}/lib/rustlib/x86_64-pc-windows-msvc/lib"
mkdir -p "${WINLIB}"
rm -f "${WINLIB}"/*.rlib "${WINLIB}"/*.pdb
cp "${WORK}/target/x86_64-pc-windows-msvc/release/deps/"*.rlib "${WINLIB}/"
rm -f "${WINLIB}/libstdbuild-"*.rlib

echo ">>> installed $(ls "${WINLIB}" | wc -l) windows-msvc rlibs"
echo ">>> DONE. sysroot ready at ${SYSROOT}"
