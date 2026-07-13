# Third-party notices

WISP is built with Rust dependencies recorded exactly in `Cargo.lock`. Principal runtime components include:

- egui and eframe 0.35.0, used under their published dual MIT/Apache-2.0 terms.
- GitHub Copilot SDK for Rust 1.0.6 and its SDK-managed bundled Copilot CLI payload, subject to their published terms and the authenticated GitHub Copilot service terms.
- Tokio and the remaining Rust crates enumerated by `cargo metadata`/`cargo tree`, under the license expressions published in their package metadata.

Release automation must generate and review the complete dependency-license inventory before distribution. No dependency notice grants access to GitHub Copilot or embeds a credential.

