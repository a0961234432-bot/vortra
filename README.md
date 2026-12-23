# Vortra

Fixed-wing UAV plugin-based local aerospace CAE platform (Core + Sandboxed Subprocesses + WebGL2 Workbench).

- **Public Sample Baseline**: `Aero-200 Trainer` (de-identified trainer aircraft)
- **License**: `GPL-3.0-or-later` for the overall platform (`crates/vortra-server`); `MIT OR Apache-2.0` for the pure domain core (`crates/vortra-core`) with zero GPL/LGPL/AGPL/NOSA dependencies.

## Architecture (Phase 0B Bootstrap)

- `crates/vortra-core` (`MIT OR Apache-2.0`): Pure `f64` domain configuration, `VBM1` indexed binary mesh parser, `MeshInvariants` exact integer half-edge verifier (`watertight`, `NM=0`, `NaN=0`), and single-source JSON Schema / TypeScript contracts (`schemars` + `ts-rs`).
- `crates/vortra-server` (`GPL-3.0-or-later`): Localhost-only (`127.0.0.1`) `axum` API server, SQLite (WAL) metadata store, SHA-256 Content-Addressed Store (CAS), and Win32 Job Object Process-per-Job sandbox executor.
- `workers/brep-occt`: Headless C++20 OpenCASCADE `V8_0_2` NURBS Loft worker (`vortra-brep.exe`) emitting STEP (`B_SPLINE_SURFACE`) and `VBM1` indexed binary meshes with zero network DLL imports.
- `apps/web`: React + TypeScript + Vite + Zustand + imperative Three.js WebGL2 viewport aligned with `docs/design/DESIGN.md` (v3.8).

## Local Environment Variables

- `VORTRA_DATA_DIR`: External private data directory (`db/`, `cas/`, `bin/`, `private_golden/`, `precommit_denylist.txt`).
- `VORTRA_BREP_BIN`: Path to `vortra-brep.exe` (defaults to `workers/brep-occt/bin/vortra-brep.exe`).
- `VORTRA_PORT`: Localhost bind port (default `18420`).

## Development Checks

```powershell
# Rust tests, lint & license gate
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check licenses

# Frontend checks
pnpm --dir apps/web lint
pnpm --dir apps/web typecheck
pnpm --dir apps/web build
```
