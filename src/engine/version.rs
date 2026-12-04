//! ASHLINE version constants — single source of truth for versioning.
//!
//! `build.rs` reads `CARGO_PKG_VERSION` and stamps the git commit (when
//! available) into `ASHLINE_BUILD`. The runtime reads these for the main menu,
//! save schema metadata, and the registry `Meta` key.

/// Semantic version, mirrored from `Cargo.toml`'s `version`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Build stamp injected by `build.rs` (git short hash or "dev").
pub const BUILD: &str = env!("ASHLINE_BUILD");

/// Save-schema version. Bump on any breaking change to the save format; the
/// migration path in `engine::save` reads this to migrate older saves.
pub const SCHEMA_VERSION: u32 = 1;

/// Numeric version as `(major, minor, patch)` parsed from [`VERSION`].
/// Parsed at runtime (not `const`) to avoid unstable const-fn limitations.
pub fn version_parts() -> (u32, u32, u32) {
    let mut parts = VERSION.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    (major, minor, patch)
}

/// Human-readable full version string for the main menu / registry.
pub fn full_version() -> String {
    format!("ASHLINE v{VERSION} ({BUILD})")
}
