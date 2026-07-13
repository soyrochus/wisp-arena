# R1 release decisions requiring sign-off

- Development application identifier: `com.wisp.wisp`; confirm the final reverse-DNS identifier and organization before signed release.
- Diagram strategy: raster diagrams plus inert readable SVG fallback; no active SVG renderer is included.
- Credential scope: existing authenticated Copilot CLI identity is the normal path; development environment tokens are debug-only and WISP serializes no token. Confirm whether enterprise OS credential-store integration is required.
- Package targets: Windows x86-64, Linux x86-64, and macOS ARM64.
- Documented deferrals: see `docs/limitations.md`.

