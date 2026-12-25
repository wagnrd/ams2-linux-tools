# 01 — Project Structure

- Status: **Phase 2 core + CLI landed, including pinned ReShade auto-download
  (2026-12-25)** — `core` implements the ReShade installer, pinned verified download,
  the `Session` facade and status inspection (67 unit tests); `cli/` is the headless
  frontend over `core` (12 unit tests); `gui/` is still a placeholder (D2); layout per
  D1/D3/D4/D8/D9. Update this file in the same commit that changes the layout — rule I1.

## Current layout (2026-12-25, Phase 2 core + CLI)

```
ams2-tools/
├── AGENTS.md                  # rules for coding agents; entry point (read first)
├── README.md                  # short human-facing orientation + CLI usage
├── LICENSE                    # MIT (decision D5)
├── .gitignore                 # includes target/ (cargo build output)
├── Cargo.toml                 # cargo workspace root (members: core, cli, gui)
├── core/                      # crate: ALL domain logic, zero GUI deps
│   ├── Cargo.toml             # deps: miniz_oxide + ureq/rustls auto-download (D6/D8)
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
│       ├── session.rs         # Session facade used by CLI + future GUI (D9)
│       └── reshade/
│           ├── mod.rs         # module re-exports
│           ├── download.rs    # pinned ReShade 6.9.1 HTTPS download + SHA-256 check (D8)
│           ├── payload.rs     # DllPayload: ReShade setup .exe / DLL validation
│           ├── config.rs      # ReShade.ini seed + shader dir names (incl. root)
│           ├── status.rs      # read-only: managed-file health, shader dirs, unmanaged targets
│           └── install.rs     # transactional install/uninstall + conflict rules
├── cli/                       # crate ams2-tools-cli, binary `ams2-tools` (D9)
│   ├── Cargo.toml             # only dependency: core; hand-written arg parser (D6/D9)
│   └── src/
│       ├── main.rs            # entry point, exit codes (usage 2, runtime 1), Session calls
│       ├── args.rs            # command parser + help text (no clap)
│       └── render.rs          # presentation-only result formatting
├── gui/                       # crate: gtk4-rs + libadwaita (stub until build host
│   ├── Cargo.toml             #   provides GTK4/libadwaita dev libraries and Phase 3)
│   └── src/main.rs            # placeholder binary
└── docs/
    ├── README.md              # docs index + reading order
    ├── 00-vision.md           # goals, vision, non-goals, roadmap
    ├── 01-project-structure.md# this file
    ├── 02-invariants.md       # invariants, oddities, traps
    ├── 03-domain-notes.md     # AMS2/Proton/Wine/ReShade facts (tagged)
    ├── 04-open-decisions.md   # decision log
    └── 05-reshade-parity.md   # remaining features/gaps vs. LeShade + reasons
```

Planned but **not yet created**: `packaging/flatpak/` (manifest, appdata, icon — D4).
It lands when its phase starts; add it to the tree above in the same commit (rule I1).

Workspace facts recorded at scaffold time (2026-12-24): resolver 2; **edition 2024**;
`rust-version = 1.85` (MSRV floor — edition 2024 requires it); workspace lint
`unsafe_code = "deny"` (D1 rationale: memory safety is why this project chose Rust);
gtk-rs dependency versions stay commented out in the manifests until the build host
provides GTK4/libadwaita dev libraries — then pin exact versions per D1.

## Core module map (2026-12-25)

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
- **`reshade::download`** — auto-download path (D8): `fetch_pinned_setup()` fetches the
  pinned ReShade 6.9.1 setup executable over HTTPS (`ureq` + `rustls`/`ring` + static
  Mozilla roots) into memory, enforcing HTTPS-only, limited redirects, connect/read/
  global timeouts, a 64 MiB size cap, and the pinned setup SHA-256 before any parsing or
  install. Constants (`RESHADE_VERSION`, `RESHADE_SETUP_URL`, `RESHADE_SETUP_SHA256`,
  `RESHADE_LICENSE`) are re-exported for frontend notices. Transport is injectable for
  offline unit tests; explicit local payloads never call this module.
- **`reshade::payload`** — `DllPayload` validates a PE DLL and checks its architecture
  against the game executable. Accepts a ReShade setup `.exe` or standalone DLL as a
  path or in-memory bytes (extracts `ReShade64.dll`/`ReShade32.dll` from the appended
  ZIP); downloaded payloads record `URL#ReShade64.dll` as their source. No Wine.
- **`reshade::config`** — the create-only seed `ReShade.ini` (`[GENERAL]`, CRLF, relative
  shader search paths, omits `IntermediateCachePath`) and the shader directory names
  (`SHADER_ROOT_DIR = reshade-shaders`, `SHADER_DIR`, `TEXTURE_DIR`).
- **`reshade::install`** — `install()` / `uninstall()` with plan-then-apply, conflict
  preflight, atomic writes, rollback of files/dirs/in-memory state on failure, and
  append-only history entries with before/after SHA-256. Full rule set in D7 and
  `02-invariants.md` (oddities 6–10). `candidate_game_root_keys()` is shared with
  status lookup so canonical and non-canonical game-root paths agree.
- **`reshade::status`** — read-only `inspect()` returning `ReShadeStatus`: record,
  per-managed-file health (`intact`/`modified`/`missing`/`not_regular_file`), shader
  directory state (`present`/`missing`/`not_directory`, managed flag), and existing
  unmanaged target paths (`dxgi.dll`, `d3dcompiler_47.dll`, `ReShade.ini`). Never
  mutates anything; used by both CLI and future GUI.
- **`session.rs`** — `Session` facade for frontends (D9): `discover()` (from `$HOME`
  and `$XDG_STATE_HOME`), `discover_in(home, xdg_state_home)` for deterministic tests,
  `game()`, `state_path()`, `history()`, `status()`, `install_reshade(payload_path,
  hlsl_compiler_path)` (explicit local payload, no network), `install_reshade_downloaded(
  hlsl_compiler_path)` (D8 pinned download path), `uninstall_reshade()`. Wraps payload
  validation + state + core ReShade logic; no frontend duplicates this sequence.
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

## CLI (`cli/`, landed 2026-12-25 — D9)

- Package `ams2-tools-cli`, binary name **`ams2-tools`**; only dependency is
  `ams2-tools-core`. `args.rs` is a hand-written parser (no clap/third-party deps);
  `render.rs` formats core types into stdout text; `main.rs` discovers a `Session`,
  calls the core operation, prints output, and maps failures to exit codes
  (`0` success, `1` runtime/core error, `2` usage error).
- Commands: `locate`; `reshade status`; `reshade uninstall`;
  `reshade install --payload <PATH> [--hlsl-compiler <PATH>]`; `--help`/`-h`
  (per-command too); `--version`/`-V`. See `README.md` for usage examples.
- All mutation, validation, conflict handling and state logic stay in `core`; CLI
  adds no safety rules and has no network code of its own. `reshade install` without
  `--payload` prints a download notice (version/URL/license/SHA-256) to stderr and calls
  `install_reshade_downloaded`; with `--payload` it calls `install_reshade` and never
  triggers any download. Unit tests cover parser/help behavior and rendering (12 tests);
  core `Session` tests cover the full install → status → idempotent reinstall →
  uninstall → idempotent uninstall cycle on fake fixtures, plus the downloaded-payload
  path (URL source, invalid download leaves game/state untouched).
- **CLI coverage policy (D10):** the GUI is the complete frontend (all user-facing
  functionality); the CLI covers the basic headless operations per feature area
  (locate/status/check, install/uninstall and other simple, scriptable operations with a
  clear inverse per P6). Fine editing and multi-step interactive workflows (e.g. INI
  manipulation, preset/shader fine-tuning, conflict-resolution wizards) are **GUI-only
  by design** — still implemented/tested in `core`, just without a CLI command. Any
  functionality too complex or awkward for a good CLI must be explicitly recorded here
  (with the reason) and flagged to the owner for a decision, never silently omitted.
  Currently GUI-only by this policy: none listed yet (GUI itself is Phase 3; the
  ReShade fine-editing features land there and will be tracked here when implemented).

### Dependency policy (D6)

`core`'s original direct dependency is `miniz_oxide = "0.9.1"` (pure Rust, no build
script; MIT OR Zlib OR Apache-2.0; pulls `adler2`, 0BSD OR MIT OR Apache-2.0). For D8
auto-download it additionally has pinned `ureq = "=3.6.0"` (MIT OR Apache-2.0; rustls
without a bundled provider + webpki roots) and `rustls = "=0.23.48"` (Apache-2.0 OR ISC
OR MIT) with the `ring` provider (Apache-2.0 AND ISC; via `cc`) and static
`webpki-roots` (CDLA-Permissive-2.0). No proc-macro machinery; `ring` adds a build
script/C toolchain requirement, so host remains the canonical build environment and
Flatpak needs the SDK toolchain. Everything else (SHA-256, JSON, VDF, PE, ZIP reader)
is hand-written and tested in-crate. See D6 (amended 2026-12-25).

## Planned GUI layer (Phase 3 — not implemented yet, D9/D10)

`gui/` remains a placeholder until the build host provides GTK4/libadwaita dev
libraries and Phase 3 frontend work starts. Per D10 the GUI is the complete frontend:
**every user-facing functionality must be available in the GUI** (CLI covers the basic
headless operations; fine editing and multi-step processes are GUI-only). Its interface
is planned around the same `core::Session` API as the CLI, with **no duplicated domain
logic**:

- Startup: `Session::discover()` + `session.status()`; show the ReShade page with game
  root, executable/prefix, installed state, payload hash/source, managed-file health,
  shader directory state, and unmanaged target paths.
- Actions: file chooser(s) for the local ReShade setup `.exe`/DLL and optional
  `d3dcompiler_47.dll`; call `install_reshade()` / `uninstall_reshade()` off the GTK
  main thread; render the structured `InstallOutcome`/`UninstallOutcome` (created,
  replaced, removed, kept_modified, skipped_existing, dirs created/removed/kept). For
  D8 auto-download the GUI must show the same version/URL/license/checksum notice and
  only call `install_reshade_downloaded()` after the user's explicit install action
  without a chosen local payload; it uses `RESHADE_*` constants from `core`.
- Safety UX: confirmation dialog before uninstall; surface `Error::Conflict` /
  `Error::State` and modified-file/unmanaged-path status directly from core data; never
  overwrite or silently discard user files.
- Boundary: GUI may display/select/render only — path derivation, payload validation,
  conflict resolution, hashing, state and mutations stay in `core`. Future features
  (e.g. mod manager, shader/preset fine editing) must land in `core` first with their
  inverse (P6), then be wired into the GUI (always, per D10) and into the CLI for basic
  operations — or explicitly recorded as GUI-only/awaiting owner decision if too complex
  for the CLI (D10).

## Crate responsibilities (D3 — binding)

Crate responsibilities (D3):

| Crate | May contain | Must NOT contain |
| --- | --- | --- |
| `core` | prefix/Steam discovery, path resolution, archive extraction, pinned ReShade download, ReShade install/uninstall, session facade, status inspection, mod operations, state persistence | any GTK/UI dependency; arbitrary/unpinned network access; user-interface concerns of any kind |
| `gui` | windows, widgets, dialogs; presentation logic binding to `core::Session` | business/domain logic that belongs in `core` |
| `cli` | argument parsing, headless commands over `core::Session`, presentation formatting, exit codes | domain logic, filesystem mutations, conflict resolution |

The rule that makes this more than decoration: **every P1–P6 safety behavior lives in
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
  the agent runs build/test/tool commands on the host via `flatpak-spawn --host`
  (owner rule 2026-12-24: do not execute in the sandbox unless absolutely necessary —
  see `03-domain-notes.md`, "Dev environment").
- **Commit messages** explain *why*, not just *what* (see `../AGENTS.md`).
