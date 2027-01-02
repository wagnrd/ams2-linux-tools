# 04 — Decision Log

Format per entry: **status** (open / deferred / decided / superseded), date, context,
options considered, decision + rationale. Rule I2: nothing is settled except what is
recorded here.

## D1 — Technology stack — **decided: Rust + GTK4/libadwaita** (2026-12-24)

- Context: the project needs a language/GUI/framework choice for the tools themselves.
- History: explicitly deferred by the owner on 2026-12-24 ("not a concern for now");
  decided the same day after a feasibility discussion.
- Decision: **Rust**, with the `gtk4-rs` bindings (crates `gtk4` 0.11.x, `libadwaita`
  0.9.x) for a GTK4 + libadwaita GUI, distributed **Flatpak-first** (D4).
- Rationale:
  - Memory safety eliminates whole bug classes from the risky parts of the app (archive
    extraction from untrusted mod files, path handling, subprocess orchestration) — this
    directly serves invariants P1/P2.
  - The bindings are mature and current (gtk4-rs 0.11.5 shipped Sept 2026; the official
    gtk-rs book has a libadwaita chapter) — see `03-domain-notes.md`.
  - libadwaita supplies ready-made widgets that serve our safety invariants (preferences
    window, about dialog, toasts, inline confirmations for destructive actions).
  - Flatpak (GNOME runtime) removes host GTK/libadwaita version skew from the equation.
- Constraints accepted with this decision:
  - gtk-rs crates stay on 0.x with breaking changes between minors → **pin exact versions**
    in `Cargo.toml`; the Flatpak runtime defines the GTK/libadwaita versions we target.
  - C was considered and rejected: GTK's C API is first-class, but C is unsafe-by-default
    in exactly the code paths our invariants care about.
  - Python/PySide6, Tauri, Electron, C#/Avalonia were candidates earlier; rejected against
    the Linux-native + safety goals (G1/G2).
- Revisit trigger: if the bindings prove inadequate (e.g., binding lag blocks a required
  libadwaita feature), record a superseding decision here — never switch silently.

## D2 — First tool after the baseline — **decided: ReShade installer first** (2026-12-24)

- History: owner deferred twice on 2026-12-24 ("not yet to decide"); decided the same day
  after R1 resolved the mod-install mechanics.
- Decision: the **ReShade installer** is the first feature implemented, **core-first** —
  all logic lands in `core` with tests against fake prefix fixtures; `gui/` stays a
  placeholder for now. It is **not a separate app**: the ReShade installer will
  eventually live **inside the mod manager** (one GUI app hosting both features), which
  is why the GUI shell stays placeholder until the mod-manager front-end work starts.
- Rationale: (a) R1 showed the mod manager is simpler than feared (native ModFile scan,
  no Wine/registry), so its unknowns are mapped; (b) the ReShade installer touches the
  risky surface (game-dir DLL placement, prefix registry/env — R2) where our P1–P6
  safety machinery (backup/restore/state, idempotent install/uninstall; P6 added by
  D9) gets built and
  tested once, for both features; (c) LeShade proves the Linux demand but requires
  Wine at runtime.
- Consequence: Phase 2 = ReShade installer (in `core`; `gui/` placeholder at the time);
  the mod manager and the unified GUI follow in Phase 3. Active research blocker: **R2**.
  (2026-12-25: the initial GUI shell landed earlier than this split expected — see D11;
  real preset/shader/mod management is still Phase 3.)

## D3 — Repo shape — **decided: cargo workspace** (2026-12-24)

- Decision: one cargo workspace with three crates — `core` (all domain logic, zero GUI
  dependencies), `gui` (gtk4-rs + libadwaita, thin shell), `cli` (later, headless front-end).
- Rationale: the safety-critical logic (P1–P6) lives in `core` and is unit-tested against
  fake prefix fixtures without a display; frontends stay dumb and swappable; the CLI doubles
  as a scripting/CI surface. Mirrors the shape AMS2CM itself uses (Core/GUI/CLI split),
  which is evidence the shape survives contact with a real mod manager.
- Consequence: the source tree layout in `01-project-structure.md` is now binding once the
  scaffold is created.

## D4 — Distribution channels — **decided: Flatpak-first** (2026-12-24)

- Decision: **Flatpak is the primary distribution channel** (GNOME runtime provides
  GTK4/libadwaita, so host distro version skew disappears). Secondary channels (AUR,
  COPR, AppImage, distro repos) may be added later as supplements — they never replace
  the Flatpak.
- Rationale: best fit for a libadwaita app; LeShade proves Flatpak works for this class of
  tool on Linux; solves the "old distro lacks GTK4" problem without us shipping a toolkit.
- Open sub-question (feeds R2/R3): if the ReShade installer turns out to need Wine at
  runtime for some games, the Flatpak must either bundle/require Wine or document it as a
  host dependency — decide when R2 concludes.
- Constraint (2026-12-24): the shipped Flatpak manifest declares only permissions the tool
  truly needs (expect at minimum `filesystem=home` for game/prefix access; network only
  where a feature requires it, per P5) and **never relies on `flatpak-spawn --host` or any
  other host escape**. The app's sandbox permissions are product surface: minimal,
  documented, user-visible. See trap 5 in `02-invariants.md`. Auto-download (D8, decided
  2026-12-25) is such a feature: when the manifest lands it must declare network access
  (`--share=network`) explicitly and document that it is needed for no-payload installs.

## D5 — License — **decided: MIT** (2026-12-24)

- Context: baseline setup; owner chose MIT (matches both reference projects, maximally
  permissive, easiest for distro packaging).
- Consequence: invariant I4; `LICENSE` file at repo root; third-party code must be
  license-compatible.

## D6 — Core dependencies & hand-written codecs — **decided: minimal pure-Rust deps** (2026-12-24; amended 2026-12-25 for D8)

- Context: Phase 2 `core` needs SHA-256, JSON, VDF, PE and ZIP parsing. Initial
  candidates (`serde_json`, `sha2`, `crc32fast`) require build scripts / proc-macro
  machinery that cannot compile in the agent sandbox (no host C toolchain; see
  `03-domain-notes.md`), and each adds supply-chain surface for small, well-specified
  formats.
- Decision: `core` depends on **`miniz_oxide = "0.9.1"`** (pure Rust deflate/inflate,
  no build script; MIT OR Zlib OR Apache-2.0; pulls `adler2`, 0BSD OR MIT OR
  Apache-2.0). SHA-256, JSON, VDF, PE header inspection and the read-only ZIP reader are
  hand-written in `core` with unit tests (SHA-256 known vectors, JSON/VDF shape tests,
  synthetic ZIP/SFX tests, real ReShade 6.9.1 extraction verified).
  - **Amended 2026-12-25 (D8 auto-download):** `core` additionally depends on pinned
    `ureq = "=3.6.0"` (MIT OR Apache-2.0; `default-features = false` with
    `rustls-no-provider` + `rustls-webpki-roots`) and `rustls = "=0.23.48"`
    (Apache-2.0 OR ISC OR MIT) using the **`ring`** provider (Apache-2.0 AND ISC) plus
    static Mozilla roots from `webpki-roots` 1.0.12 (CDLA-Permissive-2.0, data-only
    permissive). Licenses were checked against I4/MIT and are compatible. `ring` was
    chosen over `aws-lc-rs` to avoid cmake/native build additions for the future Flatpak
    build; `rustls::crypto::ring::default_provider()` is deprecated in rustls 0.23.48
    (no post-quantum support) and is locally allowed with that rationale until ring
    gains PQ or the toolchain choice changes. This also means `core` now has a
    build-script/C-toolchain dependency (`ring` via `cc`), so the host remains the
    canonical build/test environment and Flatpak builds need the SDK toolchain.
- Rationale: keeps `unsafe_code = "deny"` easy to maintain, no proc-macro machinery for
  our own parsers, and the parsers are narrow (read-only, bounded, single-entry ZIP
  extraction into memory). The HTTPS stack is isolated to `core/src/reshade/download.rs`
  and required by D8 (D9: logic belongs in `core`, not duplicated per frontend).
  **Amended 2026-12-25 (D11 GUI):** `gui` depends on pinned
    `gtk4 = "=0.11.5"` (MIT; feature `v4_10`) and `libadwaita = "=0.9.2"` (MIT;
    features `v1_5`, `gtk_v4_10`). `cargo tree` licenses are all permissive and
    MIT-compatible (MIT / Apache-2.0 / ISC / BSD-3-Clause / Unlicense /
    CDLA-Permissive-2.0). `gtk4` 0.11.5 declares `rust-version = "1.92"`, so the
    workspace MSRV rose from 1.85 to **1.92**. The bindings add proc-macro/build-script
    crates (`glib-macros`, `gtk4-macros`, `system-deps`, `pkg-config`) and require
    GTK4 >= 4.10 and libadwaita >= 1.5 dev libraries/pkg-config at build time; runtime
    GUI code stays network-free (D9) and Flatpak will supply the libraries (D4).
    Workspace `unsafe_code = "deny"` still applies to our crates (the bindings
    encapsulate their internals).
- Consequences: adding any dependency requires checking license compatibility (I4) and
  updating this decision; the hand-written parsers must reject malformed/unsupported
  input loudly (already tested). Network/TLS code lives only in `core` for the pinned
  ReShade download; frontends stay network-free (D8/D9).

## D7 — ReShade install strategy, state & conflict rules — **decided** (2026-12-24)

- Context: R2 (see `03-domain-notes.md`) established AMS2 is Direct3D 11, ReShade setup
  executables are self-extracting ZIPs that can be extracted without Wine, and modern
  Wine/Proton prefers an app-local native DLL without registry edits.
- Decision — **file-only install into the game directory; no Wine, no registry edits**;
  payload acquisition follows D8 (local `--payload` or pinned verified download when
  omitted):
  - Payload: accept a ReShade setup `.exe` (extract `ReShade64.dll` for x86-64 /
    `ReShade32.dll` for x86; ARM64 rejected — ReShade ships no ARM64 DLL) or a
    standalone DLL. Validate PE header is a DLL and architecture matches the game
    executable (derived from `AMS2AVX.exe`/`AMS2.exe`).
  - Files placed: ReShade DLL as **`dxgi.dll`** in the game root (STL DX11 default +
    community report; `d3d11.dll` is the known alternative, revisit only with evidence
    and a superseding decision); optional user-supplied **`d3dcompiler_47.dll`**
    (validated/managed like any binary, never downloaded or bundled); create-only
    `ReShade.ini` seed (`[GENERAL]`, CRLF, `EffectSearchPaths=.\\reshade-shaders\\Shaders\\**`,
    `TextureSearchPaths=.\\reshade-shaders\\Textures\\**`, `PresetPath=.\\ReShadePreset.ini`,
    no `IntermediateCachePath`); create `reshade-shaders/Shaders` and
    `reshade-shaders/Textures`.
  - State: `$XDG_STATE_HOME/ams2-tools/state.json` (only if absolute) else
    `$HOME/.local/state/ams2-tools/state.json`, schema version 1, canonical game root
    key; tracks managed files (relative path, role, SHA-256), created dirs, payload
    source/hash, and append-only history with before/after hashes. Corrupt/unsupported
    state refuses mutation.
  - Conflict/Safety rules (P1–P4, detailed in `02-invariants.md` oddities 6–8):
    preflight all conflicts before writes; unmanaged or user-modified
    `dxgi.dll`/`d3dcompiler_47.dll` → `Error::Conflict` with no side effects; unmodified
    managed files may be upgraded (history records before/after hashes); existing
    `ReShade.ini` is left untouched, reported `SkippedExisting`, and never claimed;
    symlinks/non-regular paths rejected; uninstall removes only intact managed files
    (modified files kept/dropped from state), only recorded empty directories
    deepest-first, carries over unmodified managed HLSL compiler when reinstalling
    without one; idempotent reinstall (no-op) and second uninstall (no-op); temp+rename
    atomic writes and rollback of files/dirs/in-memory state if apply or state save
    fails.
- Rationale: satisfies P1/P2/P4 with tests, avoids LeShade's Wine dependency for the
  AMS2 case, and keeps the ReShade layer additive/reversible.
- Revisit trigger: in-game testing shows `d3d11.dll` works better than `dxgi.dll`, or
  native `d3dcompiler_47.dll` is proven required (then acquisition moves to D8), or a
  Vulkan-layer path is ever needed (would require prefix registry work and a new
  decision).

## D8 — ReShade payload acquisition & d3dcompiler distribution — **decided: pinned auto-download when no payload; d3dcompiler stays local-only** (2026-12-25; supersedes deferred status of 2026-12-24)

- Question: how do the ReShade setup executable (and optional `d3dcompiler_47.dll`)
  reach the user? Options considered: user selects a locally downloaded file; explicit
  user-visible download from `https://reshade.me/downloads/...` with version pinning;
  bundle a payload. Also: whether to fetch Microsoft's `d3dcompiler_47.dll` (LeShade
  mirrors it in its GitHub repo) — its redistribution license is not verified.
- History: deferred 2026-12-24 (local paths only, `core` network-free); owner decided
  2026-12-25 that omitting `--payload` automatically downloads ReShade, while an
  explicit `--payload` skips downloading.
- Decision (2026-12-25):
  - `ams2-tools reshade install` **without `--payload`** downloads the pinned release
    **ReShade 6.9.1** from
    `https://reshade.me/downloads/ReShade_Setup_6.9.1.exe` over HTTPS into memory,
    verifies the setup exe against SHA-256
    `383354d97bab8378bcc132e2e214010f7220f45021903108754bc4dac01b8eca`, extracts
    `ReShade64.dll` (validated as PE DLL matching the game's arch), and installs via the
    existing transactional path. No disk cache/temp artifact: failures leave the game
    directory and state untouched; the download is bounded (64 MiB cap, connect/read/
    total timeouts, HTTPS-only with limited redirects).
  - **Explicit `--payload <PATH>` never touches the network** — including invalid paths
    (never falls back to download). `locate`, `reshade status`, and `reshade uninstall`
    stay offline.
  - **`d3dcompiler_47.dll` is still never downloaded or bundled**: only the optional
    local `--hlsl-compiler <PATH>` remains. Whether the Wine/Proton builtin suffices is
    still on R2's verification list; Microsoft redistribution licensing is unverified.
  - **P5:** no-payload install is the user-visible action; CLI prints version, URL,
    license (ReShade BSD-3-Clause-style, Copyright 2014 Patrick Mours, attribution
    preserved), and checksum notice before downloading; docs record the source. State
    records `payload_source = URL#ReShade64.dll`. No background/update-check traffic.
  - **Architecture/dependencies:** download logic lives in `core` (`reshade/download.rs`,
    `Session::install_reshade_downloaded`) with an injectable transport for offline unit
    tests; dependency/license change is recorded in D6 (amended 2026-12-25). Frontends
    stay thin wrappers (D9). Flatpak manifest must declare `--share=network` (D4).
  - Version bumps require updating the pinned version/URL/SHA-256 in code and in
    `03-domain-notes.md`/help/README; no version picker, mirror fallback, caching, or
    update check in this decision.
- Rationale: makes the common install path one command while preserving P5 and
  supply-chain safety through an exact version + checksum pin; keeps CLI and GUI
  behavior identical (initial GUI shell landed 2026-12-25, D11) and testable without
  network; leaves the unverified Microsoft DLL and Authenticode validation out of
  scope.
- Revisit trigger: in-game verification selects a different recommended ReShade version
  (bump pin), or owner wants cached downloads/version picker/update checks, or
  `d3dcompiler_47.dll` redistribution licensing is verified.

## D9 — Frontend layering: core session facade, independent CLI/GUI wrappers — **decided** (2026-12-25)

- Context: `core` implemented the ReShade installer, and the project needs a headless
  CLI now while the GUI remains a planned Phase 3 layer. The owner requested that CLI
  and GUI stay **independent thin wrappers over `core`**, and that every mutating
  feature have its inverse so tests can be reversed and a real AMS2 install left as
  untouched as possible.
- Decision:
  - **`core` owns all behavior.** Add `core/src/session.rs` (`core::Session`) as the
    frontend-facing facade: `discover` / `discover_in`, `game`, `state_path`,
    `history`, `status`, `install_reshade`, `uninstall_reshade`. Add
    `core/src/reshade/status.rs` for read-only status calculation (managed-file
    health, shader-directory state, unmanaged paths occupying target locations).
    Frontends receive structured core types and perform no path derivation,
    validation, conflict resolution, hashing, or state logic.
  - **Independent wrappers, no shared frontend crate.** Both `cli/` and `gui/` depend
    directly on `core` only; neither knows about the other. At the time of D9 the GUI
    was still a placeholder; the initial shell landed 2026-12-25 (D11) and is
    documented in `01-project-structure.md` ("GUI").
  - **CLI crate and dependency policy.** Add workspace member `cli/` (package
    `ams2-tools-cli`, binary `ams2-tools`) with a hand-written argument parser and
    no third-party dependencies beyond `core` (consistent with D6). Commands:
    `locate`, `reshade status`, `reshade uninstall`,
    `reshade install [--payload <PATH>] [--hlsl-compiler <PATH>]`, plus
    `--help`/`--version`. Core/runtime errors exit 1; usage errors exit 2.
    Presentation formatting stays in `cli/src/render.rs`.
  - **Reversibility rule.** Every mutating feature must ship with its inverse and
    tests that reverse/clean up its effects before being tried on a real game
    install. This is recorded as product invariant P6 in `02-invariants.md`; the
    first instance is ReShade install ↔ uninstall, verified both in unit tests and
    live (isolated state, restored game dir).
- Rationale: keeps P1–P6 safety logic in one tested place, prevents CLI/GUI
  behavior drift, adds no supply-chain dependencies, and gives both frontends the
  same deterministic API for fake-fixture and live verification.
- Consequences: any new user-facing operation (e.g. mod install; payload download
  landed 2026-12-25 as `Session::install_reshade_downloaded` per D8) must first land in
  `core` with its inverse and tests, then be wired into CLI and/or GUI;
  `05-reshade-parity.md` tracks features deliberately not yet covered relative to
  LeShade.

## D10 — Frontend coverage policy: GUI-full, CLI-basic — **decided** (2026-12-25)

- Context: ams2-tools is a **GUI-centric** app, but the owner does not want to lose sight
  of the CLI. An earlier D9 wording ("then be wired into CLI and/or GUI") left it
  ambiguous which features need a CLI surface. The owner clarified the policy on
  2026-12-25.
- Decision:
  - **Every user-facing functionality must be available in the GUI.** The GUI is the
    complete frontend and eventually hosts all features (ReShade installer, mod manager,
    fine editing, multi-step workflows).
  - **The CLI provides the basic headless operations** for every feature area that
    sensibly supports them: discovery/locate, status/check/verify, install/uninstall
    (and any other simple command with a clear inverse per P6), plus scripting/CI-friendly
    options. The ReShade commands are the first instance.
  - **Fine editing and multi-step processes are GUI-only by design**: INI manipulation,
    preset/shader fine-tuning, browsing/choosing files, conflict-resolution wizards, and
    other interactive or stateful workflows are easier in a GUI/file editor than over the
    CLI. They still need the `core` API and tests; they just do not need a CLI command.
  - **CLI complexity/intent must not be silent.** If a functionality is too complex or
    awkward to expose sensibly on the CLI, the implementer must explicitly flag it to
    the owner (and record it in the structure/parity docs) rather than silently omitting
    it or forcing a poor CLI interface. The owner decides whether to add CLI support,
    defer it, or make it GUI-only. Expect this to happen often, given the GUI-centric
    scope.
  - Both frontends stay independent thin wrappers over `core` (D9); the policy does not
    relax D9's rule that behavior lives in `core` and every mutating feature ships with
    its inverse (P6).
- Rationale: the GUI is the primary product surface and must not be artificially limited
  by CLI ergonomics, while the CLI remains a first-class scripting, headless, recovery,
  and testing surface for the basic operations.
- Consequences: when a new feature lands, wire it into the GUI fully; add/update the CLI
  for the basic operations or record the CLI gap (with reason and owner decision) in
  `01-project-structure.md` (CLI section). "GUI-only" means an intentional, documented
  CLI omission, not an oversight.

## D11 — Initial GUI shell & placeholder ReShade presets — **decided** (2026-12-25)

- Context: the owner asked for a real GTK4/libadwaita GUI covering the existing CLI
  functionality, styled like a mod manager ("ReShade presets/shaders are mods"), with a
  ReShade section at the top listing installed presets. Startup must check ReShade:
  absent → red warning + `Install` button beside the section header; installed → the
  button disappears and green text reads `Installed version x.xx`. Core has no preset
  management yet, so the owner asked for three placeholder presets with mutually
  exclusive radio buttons for now.
- Decision:
  - Implement `gui/` as a thin GTK4/libadwaita shell over `core::Session` using pinned
    `gtk4 = "=0.11.5"` and `libadwaita = "=0.9.2"` (D1/D6/D11; workspace MSRV 1.92).
    `gui/src/app.rs` owns widgets/dialogs/background-thread marshalling; `gui/src/model.rs`
    is pure presentation (header state, notices, outcome/status formatting, placeholder
    preset selection) with unit tests, and still delegates every discovery/validation/
    mutation/state decision to `core`. Provisional app id: `io.github.wagnrd.Ams2Tools`.
  - **Startup check:** `Session::discover()` + `Session::status()` on activation.
    Discovery/status failure shows a status page with the error and a retry button.
  - **ReShade header:** first group, title `ReShade`. Not installed → red `error` label
    `ReShade is not installed` + suggested `Install` button; installed → green `success`
    label `Installed version <RESHADE_VERSION>` and the Install button is hidden.
    Busy operations show a spinner and busy text, and disable actions; the Install
    button's busy appearance was later refined by D12 (visible but insensitive, labeled
    `Installing`). Because state schema v1 records `payload_source`/`payload_sha256` but
    no payload version, the label uses core's pinned `RESHADE_VERSION` (accurate for the
    D8 auto-download; a limitation for arbitrary local payloads — see parity/oddity).
  - **CLI parity in the GUI (D10):** first `Install` press shows the P5 notice
    (version/URL/license/SHA-256, `RESHADE_*` constants) in a confirmation dialog before
    calling `Session::install_reshade_downloaded` (auto-download when no local payload).
    The main menu also exposes `Download and Install ReShade…` (re-run/repair, same
    confirmation), `Install ReShade from File…` (file chooser for local setup `.exe`/DLL
    plus optional `d3dcompiler_47.dll`, never downloads), `Uninstall ReShade…`
    (confirmation; destructive response), `Game & Status Details` (game locate info +
    full ReShade status rows), `Refresh Status`, and `About AMS2 Tools`. Install and
    uninstall execute on a blocking worker (`gio::spawn_blocking`) and marshal results
    back with `glib::MainContext::spawn_local`; structured outcomes/errors appear in
    alert dialogs.
  - **Placeholder presets (explicitly temporary):** three hardcoded `ExamplePreset` rows
    (Cinematic/Natural/Vibrant) with exclusive `GtkCheckButton` radios and a single
    visual `Active` badge. Selection is in-memory UI state only — no files are created,
    read or modified, and nothing is written to `core` state. Real preset/shader
    add/remove/edit and activation remain absent until they land core-first with their
    inverse (P6); this is the tracked parity gap.
- Rationale: delivers the requested mod-manager-style shell and startup/install UX
  while keeping P1–P6, P5 (no hidden network) and D9 (thin frontends) intact. The
  placeholder rows avoid pretending to manage files core cannot yet safely manage.
- Revisit trigger: core gains preset/shader management (replace placeholders with real
  rows + add/remove/edit/activate); state records payload version (show real version);
  owner wants layout/feature changes; Flatpak packaging (D4) replaces the provisional
  app-id/build setup.

## D12 — GUI activity sidebar, progress indicators & busy install button — **decided** (2026-12-25; owner-review round 2 on 2026-12-26; theme follow-up 2027-01-01)

- Context: the owner asked for a GNOME-style activity surface: a header-bar button on
  the left showing overall download/install progress, opening a sliding left sidebar
  with one card per download/install and detailed progress bars; the ReShade section
  header's `Install` button must become non-interactive and read `Installing` while its
  operation runs.
- Decision:
  - **Activity model stays pure and tested.** `gui/src/model.rs` gains
    `ActivityList`/`ActivityTask`/`ActivityStatus`/`IndicatorState`, task-name helpers,
    byte formatting and `overall_indicator()`. It aggregates
    only *active* tasks: measurable sized downloads contribute to one overall blue-pie
    fraction; installs/uninstalls without measurable progress contribute a loading
    spinner; no active tasks means the idle down-arrow state. Late progress events for
    completed/failed tasks are ignored so worker messages cannot overwrite final state.
  - **Core exposes progress callbacks, no new dependencies.**
    `core::reshade::download::DownloadProgress` +
    `fetch_pinned_setup_with_progress()` report bytes downloaded/total while reading the
    pinned setup in 64 KiB chunks (still enforcing the size cap and SHA-256 pin);
    `core::InstallProgress::{Downloading, Installing}` and
    `Session::install_reshade_downloaded_with_progress()` wrap that phase transition.
    Callbacks run synchronously on the caller's thread; the GUI marshals them through an
    `std::sync::mpsc` channel + a 50 ms `glib::timeout_add_local` poll. The plain
    `install_reshade_downloaded()` API remains for the CLI.
  - **Header button + sidebar use one indicator widget.** `ProgressIndicator` is a
    `gtk::Stack` of a custom cairo DrawingArea (GNOME-blue pie fill), a native
    `GtkSpinner` and an icon (`folder-download-symbolic` idle,
    `object-select-symbolic` done, `dialog-error-symbolic` failed). The header
    `GtkToggleButton` (flat, accessible label) shows the overall state; each
    activity row card reuses the per-task state plus a detailed `GtkProgressBar`
    (fraction for sized downloads, pulsing while indeterminate, full/empty when
    done/failed).
  - **Owner-review round 2 (2026-12-26): no sidebar close button, no sidebar
    overview card.** The header toggle button already shows the overall state and
    toggles the sidebar, and the sidebar's own header plus activity rows already
    communicate everything; the extra `×` button and "Overview" card were redundant
    and were removed (with `model::activity_overview_text()`).
  - **Theme follow-up (owner decision 2027-01-01): native `GtkSpinner`, no
    hand-drawn spinner.** An interim custom-drawn `ArcSpinner` (round 2,
    2026-12-26) was reverted: GTK 4.24's `GtkSpinner` embeds its own SVG paintable
    and animates it on the frame clock, so themes cannot hide it (see
    `docs/02-invariants.md` oddity 16 and `docs/03-domain-notes.md`); the
    `adw-gtk3` theme was not the cause of the 2026-12-26 "no spinner during
    install" report. The owner disabled that theme system-wide (it looked fake)
    and chose native `GtkSpinner` over custom drawing. If the install-phase
    spinner still appears missing, suspect the install phase being too short to
    perceive before suspecting rendering.
  - **Sidebar is an `AdwOverlaySplitView` that morphs with window width** (owner
    review 2026-12-25: "like GNOME Calendar/Files", HIG utility-pane pattern). The
    split view is the window's content directly — no outer title bar above it — so
    the sidebar's `AdwHeaderBar` (titled `Activity`) and the main header bar share
    one visual title-bar row. An `AdwBreakpoint` (`max-width: 700sp`) sets
    `collapsed = true` on narrow windows, where the sidebar shows as an overlay; on
    wide windows `collapsed = false` and the sidebar pushes the whole app aside.
    Min/max sidebar width 320/420 px; show/hide gestures enabled; the header toggle
    button and `show-sidebar` notify are kept in sync. No custom CSS: libadwaita
    `.card`/`.heading`/`.caption`/`.dim-label`/`.error`/`.success`/`.accent`
    classes only.
  - **Idle indicator icon is `folder-download-symbolic`** (down arrow over a tray
    line), the same glyph the sidebar empty state uses — not a bare chevron
    (`go-down-symbolic`).
  - **Busy ReShade header.** During a mutation the section spinner/busy text remains and
    the Install button stays visible but **insensitive with label `Installing`** (this
    supersedes D11's "hide the button while busy" for the install/download path); menu
    actions stay disabled. Uninstall still hides the Install button because the
    recorded status is installed.
- Rationale: gives the requested GNOME-style progress/activity UX without moving any
  domain logic out of `core` (D9/D10), keeps the activity state headless-tested, and
  reuses libadwaita widgets/classes instead of custom CSS.
- Consequences: future operations that gain measurable progress should report through the
  same `core` callback pattern and `ActivityList`; the sidebar currently retains
  completed/failed rows for the lifetime of the process (no persistence yet).
- Revisit trigger: the width-morph (`700sp` breakpoint, overlay-narrow /
  push-wide) landed 2026-12-25 after owner review; revisit the threshold if owner
  feedback wants a different breakpoint, plus persistent activity history, or future
  operations expose different progress semantics.

## D13 — UI prototyping workflow: wireframe mockups in `design/` — **decided** (2027-01-01)

- Context: the owner asked for a scratchpad/design tool to visualize UI layout and
  placement proposals before implementing them in the real GTK4/libadwaita app, and
  whether rendered images of mockups can be shown in the conversation. The owner
  approved the demonstrated approach and asked for it to live in `design/`.
- Options tested (2027-01-01):
  - **AI image generation** (`generate_image`): failed with "Invalid credential"
    (provider unauthenticated) and is a poor fit for precise layout/text. Rejected.
  - **Rune browser screenshot** (`tools.rune.browser_screenshot`): failed in the
    agent's session type ("This session isn't open in OpenCode (Rune)"). Not relied on.
  - **OpenCode desktop in-app browser** (`tools.browser`): works — `tabs.open({ path })`
    shows a workspace HTML file live beside the conversation, and
    `screenshot({ tabID })` captures the rendered page into the chat.
  - **SVG → PNG** via host `rsvg-convert` (available; e.g.
    `rsvg-convert -w 1800 x.svg -o x.png`) — works; PNG viewable via `tabs.open` or any
    viewer.
  - **HTML/CSS wireframes**: works; most iterable format.
- Decision:
  - UI layout proposals are wireframe mockups stored in the repo's **`design/`**
    folder; `design/README.md` documents the workflow and indexes current proposals.
  - Primary format: self-contained HTML/CSS per proposal/option, shown live in the
    OpenCode desktop browser and screenshot-able into the conversation; SVG when
    precise vector geometry matters (rendered to committed PNG via `rsvg-convert`).
  - Mockups are **proposals, not shipping UI**: colors/spacing/fonts only approximate
    libadwaita, each file is labeled as a mock, and nothing is wired into the Rust
    build. They are versioned in git next to `docs/`.
  - When a mockup is implemented, update `docs/01-project-structure.md` (GUI section)
    and mark the mockup's status in `design/README.md`.
- Rationale: the owner can see the layout before implementation; HTML/SVG is precise,
  diffable, offline and dependency-free; the in-app browser route answers the
  "rendered images in chat" requirement without an image model.
- Revisit trigger: if the desktop-app browser is unavailable for a session, fall back
  to SVG→PNG files for the owner to open; if the image provider gains credentials, AI
  concept art may be added as an optional mood layer — never as the layout source of
  truth.

## D14 — Product scope: general-purpose multi-sim manager — **decided** (2027-01-01)

- Context: the owner found the AMS2-only layout did not scale and wants support for a
  variety of racing sims on Linux. The product should become a general-purpose mod and
  ReShade manager with auto-discoverability of games and per-game specifics, designed
  to support an unlimited number of sims. First design targets are **AMS2** and
  **Assetto Corsa Rally (ACR)**; **Assetto Corsa (AC)** is a good later target because
  of its modding ecosystem.
- Decision:
  - Expand product scope from AMS2-only to a **multi-sim, Linux-first mod & ReShade
    manager**. The shell, navigation and core interactions must be game-agnostic;
    adding a sim is a **game profile/adapter** (discovery, paths, mod semantics,
    ReShade specifics, categories), not a UI fork.
  - Games are **auto-discovered** (with manual add/rescan fallbacks), and the selected
    game is a persistent context for all sections.
  - **AMS2 and ACR are the first design targets**; AC is planned next. No fixed list of
    supported sims.
  - Implementation remains AMS2-only for now (current `core`/`cli`/`gui` unchanged).
    Domain facts for ACR/AC are not assumed; research items R5–R10 are recorded in
    `03-domain-notes.md` and the plan lives in `docs/06-multisim-ui-plan.md`.
- Supersedes/amends: the AMS2-only framing in `00-vision.md` (goal G3 becomes
  game-agnostic profiles with AMS2 as the first profile; historical text kept there
  with an update). D2/D9/D10/D11/D12 remain valid for implementation layering and
  safety.
- Open follow-ups: project/app name and app id still contain “ams2” (rename undecided);
  multi-game state schema; per-game safety/network decisions before implementation.

## D15 — App structure & UI direction: ReShade Manager, Mod Manager, Mod Browser, Game info — **decided (design)** (2027-01-01)

- Context: the owner described the desired layout for the multi-sim app and asked for a
  GNOME HIG/libadwaita-style design approximating the final layout without implementing
  it in the app.
- Decision (design direction; UI must follow GNOME HIG and libadwaita patterns, e.g.
  navigation split view / sidebar, header bars with primary actions, boxed
  preference/action lists, shared rich list rows, cards where a detail panel warrants
  them, switches, dialogs):
  - **Shell**: persistent sidebar with a game switcher (auto-discovered games, rescan,
    manual add) and three manager top-level sections plus an informational **Game info**
    section (owner, 2027-01-01: game name/version, install & Proton prefix paths, Steam
    AppID, ProtonDB/SteamDB links; paths/links open with the system defaults; read-only).
    Game selection applies to all sections. Existing Activity model (D12) stays a single
    global surface.
  - **ReShade Manager**: installed/not-installed indicator; uninstall; auto-download
    with a **searchable, scrollable version picker that scales to hundreds of
    releases** and the recommended version preselected; edit shortcuts;
    show/import/delete presets and select the active preset as rich list rows shared
    with the mod sections; additional ReShade settings surfaced after research. The
    version picker supersedes D8’s “no version picker” limitation at the design level;
    implementation still uses pinned 6.9.1 until a separate decision updates the
    version/checksum policy (R6).
  - **Mod Manager**: show all mods per game as **rich list rows** (text-first: title,
    metadata, tags/provenance, active/inactive switch, `⋯` menu, trailing go-next
    chevron) — no card grid and no classic spreadsheet table. Images are optional and
    never integral to the row layout. Rows keep all capabilities of the
    earlier card design and share the preset/Mod Browser row language; import and
    delete; select/deselect active mods; clicking a mod opens a detail page with
    further information and a link to the original webpage **if downloaded through
    the internal Mod Browser** (otherwise source info may be missing; never invent it).
  - **Mod Browser**: supports multiple mod hubs (Overtake.gg first) in app-native UI
    with search/filters adapted to each hub’s capabilities; result rows show a
    **Download button on the list**; clicking a mod opens an info page with website
    info (optionally the whole page itself) and a **Download button on the info page**.
    Downloads feed the Mod Manager and record provenance for source links.
  - Owner feedback (2027-01-01): cards rejected for presets/mods/browser results
    (unify presentation as lists with the same capabilities); version picker cannot
    be a short fixed list because ReShade has hundreds of versions. Follow-up the
    same day: rows must be **text-first with images optional** (most mods and all
    presets have no artwork), and row navigation uses the standard trailing
    go-next chevron instead of a “Details” text link. Install is a one-time job,
    so the installed page keeps it to a single compact row (version dropdown +
    Download &amp; Install); a dedicated near-empty frame shows the not-installed
    state with only the installation option active. Rows are two text lines
    (title + tags, then metadata); “Active/Inactive” text labels are removed
    from lists (the switch alone conveys state; the label stays on the detail
    page).
  - Provenance, reversibility (P6), explicit user-visible network (P5), core-first
    layering (D9/D10) and safe extraction of untrusted downloads (P1/P2) apply.
- Artifacts: wireframe `design/multisim-app-proposal.html`; plan, architecture sketch
  and open questions `docs/06-multisim-ui-plan.md`; research items R5–R10 in
  `03-domain-notes.md`. Earlier `design/preset-manager-*` mockups remain reference for
  the preset component but are superseded as shell proposals.
- Rationale: separates three distinct jobs, scales to unlimited games and hubs via
  adapters, exposes download actions where users look for them, and honors GNOME
  platform conventions.
- Consequences: future implementation needs core game-profile/hub-adapter APIs and
  state-schema changes with inverses and tests; browser/embedding/version-catalog
  decisions are deliberately left open (R5–R10, `docs/06-multisim-ui-plan.md` §5).

## D16 — Multi-sim UI shell redesign phase: scope & layout decisions — **decided** (2027-01-01)

- Context: the owner asked for a detailed implementation plan (`plans/`) to redesign the
  GTK4/libadwaita GUI shell to the D14/D15 mockup — layout/navigation only, no new
  functionality. Clarifying questions were put to the owner on 2027-01-01 and answered;
  the plan is `plans/01-multisim-ui-shell-redesign.md`.
- Decision (owner, 2027-01-01):
  - **Unimplemented sections:** Mod Manager and Mod Browser appear in the sidebar and open
    honest `AdwStatusPage` placeholder pages ("not implemented yet"); all four sidebar
    entries are visible from the start.
  - **Unsupported mockup controls are omitted, not faked:** no preset import/delete, no
    shortcuts, no ReShade-settings rows, no multi-version picker, no "Add game manually…".
    The three placeholder preset rows (D11) are kept, restyled in the rich-list pattern.
  - **Game switcher:** AMS2-only popover (Automobilista 2 entry + "Rescan games" mapped to
    the existing status reload); manual add omitted until multi-game discovery exists.
  - **ReShade version:** single-entry dropdown (ReShade 6.9.1) with a note that only the
    pinned version is supported; the searchable catalog stays a design-level idea until
    R6 is decided (D8 pin unchanged).
  - **Game info page:** close to the mockup — existing discovery rows plus Steam AppID and
    derived ProtonDB/SteamDB links with open buttons; game version omitted (core has no
    data for it; never invent fields).
  - **Activity surface:** stays the single D12 global surface but moves to a **right-hand
    panel** (outer `AdwOverlaySplitView`, `sidebar-position = End`); model, indicators,
    progress polling and busy-button behavior unchanged.
  - **"Game & Status Details" dialog removed:** the full ReShade status rows move to a
    "ReShade status" group on the Game info page.
- Scope guard: layout/navigation only — no `core`/`cli` changes, no new dependencies or
  feature flags (verified 2027-01-01 against the pinned bindings: everything needed is
  available under `gtk4 =0.11.5` feature `v4_10` + `libadwaita =0.9.2` features
  `v1_5`/`gtk_v4_10`), no new functionality. Known deliberate deviations from the mockup
  (e.g. neutral `AdwBanner` styling instead of the mockup's colored banner) are listed in
  the plan (§6/§13) for owner review during implementation.
- Owner follow-up (2027-01-01): the neutral `AdwBanner` styling is explicitly approved —
  the D11 red/green status label is replaced by the banner title text; no colored banner
  is required.
- Rationale: lands the D15 shell with only existing, tested behavior so the layout can be
  validated live before the riskier core work (mod management, hubs, version catalog)
  begins; nothing is faked beyond the already-agreed placeholder presets.
- Revisit trigger: real preset/mod management lands (replace placeholders); R6 (version
  catalog) decided; multi-game discovery implemented; app rename (D14 open follow-up);
  Flatpak packaging (D4) — portal behavior for open-folder/open-link buttons to verify.
