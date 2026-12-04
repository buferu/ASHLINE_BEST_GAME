//! Build script: stamps the git commit (when available) into `ASHLINE_BUILD`.
//!
//! Falls back to "dev" when git is unavailable (e.g. a release source snapshot
//! without the `.git` directory). Never fails the build on git errors.

use std::process::Command;

fn main() {
    // Re-run if any tracked source file changes.
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=.git/HEAD");

    let build = git_short_hash().unwrap_or_else(|| String::from("dev"));
    println!("cargo:rustc-env=ASHLINE_BUILD={build}");
    // Also expose it to build-time use via an env link.
    println!("cargo:rustc-env=ASHLINE_VERSION_ENV={}", env!("CARGO_PKG_VERSION"));
}

fn git_short_hash() -> Option<String> {
    let out = Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()?;
    if out.status.success() {
        let hash = String::from_utf8_lossy(&out.stdout);
        let hash = hash.trim();
        if !hash.is_empty() {
            return Some(hash.to_string());
        }
    }
    None
}
