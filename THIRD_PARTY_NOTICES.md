# Third-Party Notices

Vortra (`GPL-3.0-or-later` overall; `crates/vortra-core` is `MIT OR Apache-2.0`) uses or interoperates with the following third-party open-source software:

## OpenCASCADE Technology (OCCT) — V8_0_2
- **Role**: Headless B-Rep/NURBS geometry and STEP export via isolated `vortra-brep.exe` subprocess (dynamic linking only; never statically linked into `vortra-core`).
- **License**: `LGPL-2.1-only WITH OCCT-exception-1.0`
- **Source**: https://github.com/Open-Cascade-SAS/OCCT
- **License Texts**: Included in `licenses/occt/LICENSE_LGPL_21.txt` and `licenses/occt/OCCT_LGPL_EXCEPTION.txt`.
- **Replacement Notice**: Dynamic OCCT DLLs distributed alongside `vortra-brep.exe` may be replaced by the user with compatible builds per LGPL-2.1 requirements. Only headless geometry/STEP toolkits are linked (no `TKV3d`, `FreeImage`, `FFmpeg`, or `Tcl/Tk`).

## OCCT V8_0_2 Local-Dev Prebuilt Runtime Dependencies
Because upstream prebuilt OCCT `V8_0_2` links `TKDESTEP.dll` through `TKXCAF.dll -> TKVCAF.dll -> TKV3d.dll -> TKService.dll`, the local-dev `workers/brep-occt/bin/` bundle (gitignored) currently includes the following transitive runtime DLLs (all `GPL-3.0-or-later` compatible):
- **Intel oneTBB (`tbb12.dll`)**: `Apache-2.0` — https://github.com/uxlfoundation/oneTBB
- **jemalloc (`jemalloc.dll`)**: `BSD-2-Clause` — https://github.com/jemalloc/jemalloc
- **FreeImage (`FreeImage.dll`)**: `GPL-3.0-or-later` (dual-licensed FIPL / GPLv2 / GPLv3) — https://freeimage.sourceforge.io/
- **FreeType (`freetype.dll`)**: `FTL OR GPL-2.0-or-later` — https://freetype.org/
- **OpenVR (`openvr_api.dll`)**: `BSD-3-Clause` — https://github.com/ValveSoftware/openvr
- **FFmpeg 3.3.4 (`avcodec-57.dll`, `avformat-57.dll`, `swscale-4.dll`, `avutil-55.dll`)**: `LGPL-2.1-or-later` — https://ffmpeg.org/
- **zlib (`zlib.dll`)**: `Zlib` — https://zlib.net/

> **Phase 1B / Release Action Item**: Compile a stripped headless OCCT build (`-DUSE_FREEIMAGE=OFF -DUSE_FFMPEG=OFF -DUSE_OPENVR=OFF -DUSE_FREETYPE=OFF -DBUILD_MODULE_Draw=OFF`) before binary distribution to remove GUI/media DLLs.

## Subprocess Network Import Audit Note
- `vortra-brep.exe` itself imports zero network libraries (`WS2_32`, `WSOCK32`, `WINHTTP`, `WININET`, `URLMON`).
- In the temporary local-dev prebuilt OCCT `V8_0_2` bundle, `TKernel.dll` imports legacy `WSOCK32.dll` (ordinals `11 inet_ntoa`, `16 recv`, `52 gethostbyname`, `115 WSAStartup`; zero `connect`/`send`/`socket`), and transitive media DLLs (`FreeImage.dll`, `avformat-57.dll`) import `WS2_32.dll`. Zero bundled DLLs import `WINHTTP.dll`, `WININET.dll`, or `URLMON.dll`. Compiling headless OCCT without FreeImage/FFmpeg in Phase 1B will remove both media `WS2_32.dll` edges.

## Rust & Web Dependencies
- All Rust crates in `crates/vortra-core` are strictly limited to permissive licenses (`MIT`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Unicode-3.0`, `Zlib`, `BSL-1.0`, `CC0-1.0`, `Unlicense`), mechanically enforced by `deny.toml` (`cargo-deny`).
- SQLite (via `rusqlite` bundled): `Public Domain`.
- React, Vite, Zustand, Three.js, TypeScript: `MIT`.
