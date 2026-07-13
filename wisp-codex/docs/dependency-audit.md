# Dependency audit decisions

The 2026-07-13 RustSec review scanned all 578 packages resolved by `Cargo.lock`.

`RUSTSEC-2026-0194` and `RUSTSEC-2026-0195` affect `quick-xml` 0.39.4. In this workspace it is reachable only through the `wayland-scanner` build-time proc macro required by the frozen `eframe` 0.35.0 baseline. It parses vendored Wayland protocol XML while compiling; provider data, workspace data, and packaged application input cannot reach it. The advisory fix requires `quick-xml` 0.41+, which is outside the compatible range of that frozen dependency chain. The two advisories are therefore explicitly and narrowly ignored until the principal UI baseline is separately upgraded.

`RUSTSEC-2026-0192` reports that `ttf-parser` 0.25.1 is unmaintained. It arrives through `winit`/`sctk-adwaita` in the same frozen UI baseline and has no patched compatible release in that chain. WISP does not expose arbitrary provider-controlled font loading. The audit keeps this visible as a warning.

All ignores remain in `.cargo/audit.toml`, so new vulnerabilities, unsoundness, and yanked dependencies still fail validation.
