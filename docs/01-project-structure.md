# 01 — Project Structure

- Status: **Phase 2 core landed 2026-12-24** — `core` implements the ReShade installer
  (Steam/AMS2 discovery, payload extraction, state, transactional install/uninstall,
  54 unit tests); `gui/` is still a placeholder (D2); layout per D1/D3/D4. Update this
  file in the same commit that changes the layout — rule I1.

## Current layout (2026-12-24, Phase 2 core)

```
ams2-tools/
├── AGENTS.md                  # rules for coding agents; entry point (read first)
├── README.md                  # short human-facing orientation
├── LICENSE                    # MIT (decision D5)
├── .gitignore                 # includes target/ (cargo build output)
├── Cargo.toml                 # cargo workspace root (members: core, gui)
├── core/                      # crate: ALL domain logic, zero GUI deps
│   ├── Cargo.toml             # single dep: miniz_oxide = "0.9.1" (D6)
│   └── src/
│       ├── lib.rs             # module wiring + top-level re-exports
│       ├── error.rs           # Error enum shared across modules
│       ├── sha256.rs          # hand-written SHA-256 (streaming + one-shot)
│       ├── json.rs            # minimal JSON parser + pretty-printer
│       ├── vdf.rs             # Valve KeyValues (VDF/ACF) parser
│       ├── pe.rs              # PE header inspection: arch + DLL flag
│       ├── archive.rs         # read-only ZIP reader (SFX, stored/deflate, CRC-32)
│       ├── steam.rs           # Steam roots, libraryfolders.vdf, appmanifest_*.acf
│       ├── game.rs            # Ams2Install locator: Steam → library → exe → prefix
│       ├── state.rs           # state.json schema, safe paths, atomic persistence
│       └── reshade/
│           ├── mod.rs         # module re-exports
│           ├── payload.rs     # DllPayload: ReShade setup .exe / DLL validation
│           ├── config.rs      # ReShade.ini seed + shader directory names
│           └── install.rs     # transactional install/uninstall + conflict rules
├── gui/                       # crate: gtk4-rs + libadwaita (stub until build host
│   ├── Cargo.toml             #   provides GTK4/libadwaita dev libraries and Phase 3)
│   └── src/main.rs            # placeholder binary
└── docs/
    ├── README.md              # docs index + reading order
    ├── 00-vision.md           # goals, vision, non-goals, roadmap
    ├── 01-project-structure.md# this file
    ├── 02-invariants.md       # invariants, oddities, traps
    ├── 03-domain-notes.md     # AMS2/Proton/Wine/ReShade facts (tagged)
    └── 04-open-decisions.md   # decision log
```

Planned but **not yet created**: the `cli/` crate (headless front-end over `core`) and
`packaging/flatpak/` (manifest, appdata, icon — D4). They land when their phase starts;
add them to the tree above in the same commit (rule I1).

Workspace facts recorded at scaffold time (2026-12-24): resolver 2; **edition 2024**;
`rust-version = 1.85` (MSRV floor — edition 2024 requires it); workspace lint
`unsafe_code = "deny"` (D1 rationale: memory safety is why this project chose Rust);
gtk-rs dependency versions stay commented out in the manifests until the build host
provides GTK4/libadwaita dev libraries — then pin exact versions per D1.

## Core module map (2026-12-24)

- **`error.rs`** — one `Error` enum (`Io`, `Vdf`, `Json`, `InvalidExecutable`,
  `GameNotFound`, `ExecutableNotFound`, `Archive`, `Payload`, `State`, `Conflict`) so
  callers can distinguish recoverable conflicts from corrupt inputs.
- **`steam.rs` / `game.rs`** — runtime path discovery per P3: candidate Steam roots
  (native, Flatpak, legacy symlinks) → `libraryfolders.vdf` (modern + legacy flat
  format) → `appmanifest_1066890.acf` (installdir validated as one safe component) →
  game dir → `AMS2AVX.exe` preferred, then `AMS2.exe` (PE arch detected) → optional
  `compatdata/1066890/pfx`.
- **`pe.rs` / `archive.rs`** — parse the PE headers we need and read exactly one named
  entry from a ZIP into memory (no path-based extraction). Handles ReShade's
  self-extracting setup exe: PE stub + ZIP payload whose central-directory offsets must
  be re-anchored, plus an Authenticode blob appended after the EOCD. Stored + deflate
  (via `miniz_oxide`), CRC-32 check, size limits; ZIP64, encryption, multi-disk rejected.
- **`reshade::payload`** — `DllPayload` validates a PE DLL and checks its architecture
  against the game executable. Accepts a ReShade setup `.exe` (extracts
  `ReShade64.dll`/`ReShade32.dll` from the appended ZIP) or a standalone DLL. No Wine.
- **`reshade::config`** — the create-only seed `ReShade.ini` (`[GENERAL]`, CRLF, relative
  shader search paths, omits `IntermediateCachePath`) and the `reshade-shaders/{Shaders,
  Textures}` directory names.
- **`reshade::install`** — `install()` / `uninstall()` with plan-then-apply, conflict
  preflight, atomic writes, rollback of files/dirs/in-memory state on failure, and
  append-only history entries with before/after SHA-256. Full rule set in D7 and
  `02-invariants.md` (oddities 6–10).
- **`state.rs`** — versioned state document (`STATE_VERSION = 1`) stored at
  `$XDG_STATE_HOME/ams2-tools/state.json` (absolute path only) or fallback
  `$HOME/.local/state/ams2-tools/state.json`. Records per-game `game_root` (canonical
  UTF-8 path) → optional `ReshadeInstallation { proxy_dll, payload_sha256,
  payload_source, files[{path, sha256, role}], directories[] }`, plus global `history`
  entries (`timestamp_unix`, `action`, `game_root`, file changes with before/after
  SHA-256, dirs removed/kept). Relative paths are validated on load and use
  (`is_safe_relative_path`); corrupt JSON, missing fields, unsupported versions and
  unsafe paths fail with `Error::State` and mutation must not proceed.
- **`sha256.rs` / `json.rs` / `vdf.rs`** — dependency-free codecs chosen under D6; unit
  tests include SHA-256 known vectors, JSON unicode/limits, VDF modern + legacy shapes.

### Dependency policy (D6)

`core` has one direct dependency: `miniz_oxide = "0.9.1"` (pure Rust, no build script;
MIT OR Zlib OR Apache-2.0; pulls `adler2`, 0BSD OR MIT OR Apache-2.0). No proc-macro or
build-script dependencies — this keeps sandbox `cargo check`/musl test builds possible
without a C toolchain and minimizes supply chain. Everything else (SHA-256, JSON, VDF,
PE, ZIP reader) is hand-written and tested in-crate.

## Crate responsibilities (D3 — binding)

Crate responsibilities (D3):

| Crate | May contain | Must NOT contain |
| --- | --- | --- |
| `core` | prefix/Steam discovery, path resolution, archive extraction, ReShade install/uninstall, mod operations, state persistence | any GTK/UI dependency; network downloads; user-interface concerns of any kind |
| `gui` | windows, widgets, dialogs; presentation logic binding to `core` | business/domain logic that belongs in `core` |
| `cli` | argument parsing, headless operations over `core` | domain logic |

The rule that makes this more than decoration: **every P1–P5 safety behavior lives in
`core` and is unit-tested there** against fake prefix fixtures; frontends stay dumb.

## Conventions

- **Docs are numbered** `NN-topic.md` in `docs/` so they can be referenced stably and
  reordered by prefix if needed. New docs get the next free number and must be added to
  the index in `docs/README.md` and the map in `../AGENTS.md`.
- **One fact, one home.** Each piece of knowledge has a single canonical doc (see the
  "Where to look for what" table in `../AGENTS.md`); link rather than duplicate.
- **Rust:** edition **2024**, MSRV floor `rust-version = 1.85` (recorded above);
  gtk-rs bindings will be pinned to exact versions when `gui` gains them (0.x breaks
  between minors — D1 constraint); workspace lints live in the root `Cargo.toml`
  (`unsafe_code = "deny"`); `cargo test` is the test entry point. Test fixtures are
  generated on the fly in per-test temp directories (`game::test_support::fake_steam_root`,
  `pe::test_support::fake_dll`, `archive::test_support::build_zip`,
  `steam::test_support::write_library_folders`) — no checked-in fixture tree yet.
  **Where tests run:** the host is the canonical build/test environment (`cargo test`);
  the sandbox lacks a C toolchain for gnu linking but can run the same unit tests with
  `cargo test --target x86_64-unknown-linux-musl` using `rust-lld` (exact env in
  `03-domain-notes.md`, "Dev environment").
- **Commit messages** explain *why*, not just *what* (see `../AGENTS.md`).
