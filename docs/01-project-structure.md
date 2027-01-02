# 01 — Project Structure

- Status: **Phase 2 core + CLI + initial GUI shell landed, including pinned ReShade
  auto-download and the GUI activity sidebar (2026-12-25); multi-sim multi-section design
  landed (2027-01-01, D14/D15); GUI shell redesign planned (2027-01-01, D16,
  `plans/01-multisim-ui-shell-redesign.md`)** — `core` implements the ReShade installer, pinned
  verified download with progress callbacks, the `Session` facade and status inspection
  (69 unit tests); `cli/` is the headless frontend over `core` (12 unit tests); `gui/` is
  a real GTK4/libadwaita mod-manager-style shell over `core` with placeholder preset rows
  and the download/install activity sidebar (8 unit tests, D11/D12); layout per
  D1/D3/D4/D8/D9/D10/D11/D12. Design only for now: `docs/06-multisim-ui-plan.md` and
  `design/multisim-app-proposal.html` (game switcher + ReShade Manager, Mod Manager,
  Mod Browser; not implemented in `gui/`/`core/` yet). Update this file in the same commit
  that changes the layout — rule I1.

## Current layout (2027-01-01, Phase 2 core + CLI + initial GUI + design/ mockups)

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
│       ├── session.rs         # Session facade + InstallProgress used by CLI/GUI (D9/D12)
│       └── reshade/
│           ├── mod.rs         # module re-exports
│           ├── download.rs    # pinned ReShade 6.9.1 HTTPS download + SHA-256 + progress (D8/D12)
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
├── gui/                       # crate ams2-tools-gui, binary `ams2-tools-gui` (D1/D11)
│   ├── Cargo.toml             # core + pinned gtk4 "=0.11.5" / libadwaita "=0.9.2"
│   └── src/
│       ├── main.rs            # GTK entry point (app::run)
│       ├── app.rs             # widgets, dialogs, activity sidebar, worker/progress marshalling
│       └── model.rs           # pure presentation helpers, activity model, presets (tests)
├── docs/
│   ├── README.md              # docs index + reading order
│   ├── 00-vision.md           # goals, vision, non-goals, roadmap
│   ├── 01-project-structure.md# this file
│   ├── 02-invariants.md       # invariants, oddities, traps
│   ├── 03-domain-notes.md     # AMS2/Proton/Wine/ReShade facts (tagged) + research R1–R10
│   ├── 04-open-decisions.md   # decision log
│   ├── 05-reshade-parity.md   # remaining features/gaps vs. LeShade + reasons
│   └── 06-multisim-ui-plan.md # multi-sim scope, 3-section UI plan, open questions (D14/D15)
├── design/                    # UI wireframe mockups — proposals only, not shipped UI (D13)
│   ├── README.md              # mockup workflow + current proposals index
│   └── multisim-app-proposal.html # multi-sim ReShade/Mod Manager/Mod Browser wireframe (D14/D15)
└── plans/                     # detailed implementation plans (work briefs, numbered)
    ├── README.md              # plans index + rules
    └── 01-multisim-ui-shell-redesign.md # GUI shell → multi-sim mockup, layout/navigation only (D16)
```

Planned but **not yet created**: `packaging/flatpak/` (manifest, appdata, icon — D4).
It lands when its phase starts; add it to the tree above in the same commit (rule I1).

Workspace facts recorded at scaffold time (2026-12-24) and updated with the GUI
(2026-12-25): resolver 2; **edition 2024**; `rust-version = 1.92` (raised from 1.85
because pinned `gtk4` 0.11.5 requires Rust 1.92; D11); workspace lint
`unsafe_code = "deny"` (D1 rationale: memory safety is why this project chose Rust);
exact gtk-rs pins live in `gui/Cargo.toml` per D1/D6/D11.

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
  install. `fetch_pinned_setup_with_progress()` additionally reports
  `DownloadProgress { downloaded, total }` per received chunk (D12). Constants
  (`RESHADE_VERSION`, `RESHADE_SETUP_URL`, `RESHADE_SETUP_SHA256`, `RESHADE_LICENSE`)
  are re-exported for frontend notices. Transport is injectable for offline unit tests;
  explicit local payloads never call this module.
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
  mutates anything; used by both CLI and GUI.
- **`session.rs`** — `Session` facade for frontends (D9): `discover()` (from `$HOME`
  and `$XDG_STATE_HOME`), `discover_in(home, xdg_state_home)` for deterministic tests,
  `game()`, `state_path()`, `history()`, `status()`, `install_reshade(payload_path,
  hlsl_compiler_path)` (explicit local payload, no network), `install_reshade_downloaded(
  hlsl_compiler_path)` (D8 pinned download path), `uninstall_reshade()`.
  `InstallProgress::{Downloading, Installing}` and
  `install_reshade_downloaded_with_progress()` expose download/install phase progress
  (D12). Wraps payload validation + state + core ReShade logic; no frontend duplicates
  this sequence.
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
  Currently GUI-only by this policy: none recorded yet — the initial GUI (below)
  exposes the same ReShade operations as the CLI; future fine editing (INI/preset
  tuning, multi-step conflict workflows) will be listed here when implemented.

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

`gui`'s direct deps (D11): pinned `gtk4 = "=0.11.5"` (MIT; feature `v4_10`) and
`libadwaita = "=0.9.2"` (MIT; features `v1_5`, `gtk_v4_10`). Transitive licenses are all
permissive/MIT-compatible (MIT, Apache-2.0, ISC, BSD-3-Clause, Unlicense,
CDLA-Permissive-2.0; verified via `cargo tree`). These bindings add proc-macro/build
script crates and require `pkg-config` plus GTK4 >= 4.10 and libadwaita >= 1.5 dev
libraries (or the GNOME SDK in Flatpak); `gtk4` 0.11.5 sets the workspace MSRV to 1.92.
Runtime GUI code makes no network calls of its own (D9).

## GUI (`gui/`, initial shell landed 2026-12-25 — D1/D4/D9/D10/D11/D12)

Package `ams2-tools-gui`, binary **`ams2-tools-gui`**; provisional app id
`io.github.wagnrd.Ams2Tools`. Per D10 the GUI is the complete frontend for current
functionality; it calls the same `core::Session` API as the CLI and duplicates no
domain logic:

- **Startup check:** `Session::discover()` + `session.status()` on activation. Failure
  shows an `AdwStatusPage` with the core error text and a `Try Again` button; success
  shows a `PreferencesPage` with the **ReShade group first**, followed by game info
  (`game_info_rows`: root, executable, arch, Steam/library roots, Proton prefix, state
  file).
- **ReShade header:** `ReshadeHeader` derived from `core` status. Absent → red
  (`error` class) `ReShade is not installed` + suggested `Install` button beside the
  group title; installed → green (`success` class) `Installed version 6.9.1` (pinned
  `RESHADE_VERSION`, see oddity 13) and the Install button is hidden. While busy, a
  spinner/busy text appears, actions are disabled, and the Install button stays visible
  but insensitive with label `Installing` (D12).
- **Actions/menu (all CLI operations reachable):**
  - initial `Install` / menu `Download and Install ReShade…` → confirmation dialog
    showing the P5 notice (version/URL/license/checksum from `RESHADE_*`), then
    `Session::install_reshade_downloaded(None)`;
  - menu `Install ReShade from File…` → modal chooser window for a local setup `.exe`
    or ReShade DLL (required) and optional `d3dcompiler_47.dll`
    (`gtk::FileDialog`), then `Session::install_reshade(&payload, hlsl)` — never
    downloads;
  - menu `Uninstall ReShade…` → confirmation dialog (destructive response), then
    `Session::uninstall_reshade()`;
  - menu `Game & Status Details` → dialog rendering locate info + full
    `ReShadeStatus` rows (record/source/hash, managed-file health, shader dirs,
    unmanaged paths); `Refresh Status` re-runs discovery/status; `About AMS2 Tools`
    shows version/MIT license.
  - Mutations run off the GTK main thread via `gio::spawn_blocking`, results delivered
    with `glib::MainContext::spawn_local`; structured `InstallOutcome`/`UninstallOutcome`
    and errors are shown in `AdwAlertDialog` summaries from `model.rs`.
- **Activity sidebar (D12):** a flat header `GtkToggleButton` on the left of the main
  `AdwHeaderBar` shows the shared `ProgressIndicator` (cairo blue-pie fill, native
  `GtkSpinner`, idle `folder-download-symbolic` down-arrow-over-tray glyph —
  same icon as the sidebar empty state, done/error icons). Clicking it reveals an
  `AdwOverlaySplitView` sidebar with its own header bar (titled `Activity`) and one
  `.card` row per download/install (owner review 2026-12-26: no close button and no
  overview card — the header toggle is the single overall indicator). The split view
  **is** the window's content directly and morphs with window width (GNOME
  Calendar/Files utility-pane pattern): an `AdwBreakpoint` (`max-width: 700sp`) sets
  `collapsed = true` so narrow windows get an overlay sidebar, while wide windows
  (`collapsed = false`) push the main content aside. The main `AdwHeaderBar` lives in
  a `ToolbarView` that is the split view's content, so the sidebar header bar and the
  main header bar form one visual title-bar row. `ActivityList` in `model.rs` is the
  pure, unit-tested state; download bytes arrive via
  `Session::install_reshade_downloaded_with_progress()` → `std::sync::mpsc` → 50 ms
  `glib` timeout poll. Indeterminate work pulses a `GtkProgressBar`; completed/failed
  rows show check/error indicators. Late progress events cannot overwrite final state.
- **Placeholder presets:** three hardcoded example rows (`Cinematic.ini`, `Natural.ini`,
  `Vibrant.ini`) with exclusive `GtkCheckButton` radios and one visual `Active` badge;
  `PresetList` selection is in-memory only and touches no files or `core` state (D11).
- **Presentation split:** `app.rs` = widgets/dialogs/worker & progress marshalling;
  `model.rs` = pure header/notice/summary/row/activity/preset helpers with 8 unit tests
  (no GTK dependency). No custom CSS: uses libadwaita `.error`/`.success`/`.accent`
  styles plus the custom cairo pie indicator required for circular progress.
- **Not yet implemented (Phase 3+):** real preset/shader list + add/remove/edit/activate
  (must land in `core` with its inverse first, then replace placeholder rows), mod
  management, ReShade.ini fine editing, conflict-resolution wizard, Flatpak packaging
  (D4; manifest needs `--share=network` for D8 auto-download and final app id). The
  designed multi-sim `AdwNavigationSplitView` shell (game switcher + ReShade Manager,
  Mod Manager, Mod Browser, Game info) is planned in `docs/06-multisim-ui-plan.md`
  (D14/D15) with the implementation brief in `plans/01-multisim-ui-shell-redesign.md`
  (D16) and not yet wired into `gui/`.
- **Boundary:** GUI may display/select/render only — path derivation, payload
  validation, conflict resolution, hashing, state and mutations stay in `core`. Future
  features must land in `core` first with their inverse (P6), then be wired into the
  GUI (always, per D10) and into the CLI for basic operations — or explicitly recorded
  as GUI-only/awaiting owner decision if too complex for the CLI (D10).

## design/ (UI wireframe mockups, added 2027-01-01 — D13)

`design/` holds pre-implementation UI layout proposals (HTML/CSS pages and SVG
wireframes, plus committed PNG renders) for reviewing layout and placement before
implementing it in `gui/`. Mockups are design artifacts only — not part of the Rust
build, not wired into `gui/`/`core/`, and labeled as approximate wireframes, not the
shipping UI. Workflow, formats and the current proposal index live in
`design/README.md`; the decision is D13. The current proposal is
`design/multisim-app-proposal.html` (D14/D15; plan `docs/06-multisim-ui-plan.md`), which
shows the multiple-sim shell and its sections (ReShade Manager, Mod Manager, Mod Browser,
Game info); the older
`preset-manager-proposal.html` / `preset-manager-optionA.svg` remain preset-component
references and are superseded as shell proposals.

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
- **Rust:** edition **2024**, workspace MSRV `rust-version = 1.92` (set by pinned
  `gtk4` 0.11.5, D11; was 1.85 before the GUI); gtk-rs bindings are pinned to exact
  versions in `gui/Cargo.toml` (0.x breaks between minors — D1 constraint); workspace
  lints live in the root `Cargo.toml` (`unsafe_code = "deny"`); `cargo test` is the
  test entry point. Test fixtures are generated on the fly in per-test temp directories
  (`game::test_support::fake_steam_root`, `pe::test_support::fake_dll`,
  `archive::test_support::build_zip`, `steam::test_support::write_library_folders`) —
  no checked-in fixture tree yet. GUI builds need `pkg-config` + GTK4/libadwaita dev
  libraries (host currently lacks `-devel` packages; see `03-domain-notes.md`, "Dev
  environment"). **Where tests run:** the host is the canonical build/test environment
  (`cargo test`); the agent runs build/test/tool commands on the host via
  `flatpak-spawn --host` (owner rule 2026-12-24: do not execute in the sandbox unless
  absolutely necessary — see `03-domain-notes.md`, "Dev environment").
- **Commit messages** explain *why*, not just *what* (see `../AGENTS.md`).
