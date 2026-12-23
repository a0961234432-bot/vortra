# Changelog

## 0.1.0-phase0b (2026-12-24)

### Added
- Monorepo bootstrap with license separation (`vortra-core` as `MIT OR Apache-2.0`, `vortra-server` as `GPL-3.0-or-later`).
- Cross-platform `.githooks/pre-commit` fail-closed leak guard and `deny.toml` license policy.
- Headless OpenCASCADE `V8_0_2` worker (`workers/brep-occt`) emitting STEP (`B_SPLINE_SURFACE`) and `VBM1` indexed binary meshes.
- `vortra-core::mesh::verify_vbm1` exact integer half-edge `MeshInvariants` gate (`watertight`, `NM=0`, `NaN=0`).
- `vortra-server` localhost (`127.0.0.1`) API with SQLite (WAL), SHA-256 CAS, and Win32 Job Object Process-per-Job sandbox.
- Minimal React + TypeScript + Three.js WebGL2 smoke test workbench using `Aero-200 Trainer` and `DESIGN.md` v3.8 tokens.
