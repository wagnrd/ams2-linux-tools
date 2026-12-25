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
- Consequence: Phase 2 = ReShade installer (in `core`; `gui/` placeholder); the mod
  manager and the unified GUI follow in Phase 3. Active research blocker: **R2**.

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
  documented, user-visible. See trap 5 in `02-invariants.md`.

## D5 — License — **decided: MIT** (2026-12-24)

- Context: baseline setup; owner chose MIT (matches both reference projects, maximally
  permissive, easiest for distro packaging).
- Consequence: invariant I4; `LICENSE` file at repo root; third-party code must be
  license-compatible.

## D6 — Core dependencies & hand-written codecs — **decided: minimal pure-Rust deps** (2026-12-24)

- Context: Phase 2 `core` needs SHA-256, JSON, VDF, PE and ZIP parsing. Initial
  candidates (`serde_json`, `sha2`, `crc32fast`) require build scripts / proc-macro
  machinery that cannot compile in the agent sandbox (no host C toolchain; see
  `03-domain-notes.md`), and each adds supply-chain surface for small, well-specified
  formats.
- Decision: `core` depends only on **`miniz_oxide = "0.9.1"`** (pure Rust deflate/inflate,
  no build script; MIT OR Zlib OR Apache-2.0; pulls `adler2`, 0BSD OR MIT OR
  Apache-2.0). SHA-256, JSON, VDF, PE header inspection and the read-only ZIP reader are
  hand-written in `core` with unit tests (SHA-256 known vectors, JSON/VDF shape tests,
  synthetic ZIP/SFX tests, real ReShade 6.9.1 extraction verified).
- Rationale: keeps `unsafe_code = "deny"` easy to maintain, no proc-macro/build-script
  deps keeps sandbox musl tests and audits simple, and the parsers are narrow
  (read-only, bounded, single-entry ZIP extraction into memory).
- Consequences: adding any dependency requires checking license compatibility (I4) and
  updating this decision; the hand-written parsers must reject malformed/unsupported
  input loudly (already tested). No network/TLS crate in `core` — acquisition stays in
  frontends (D8).

## D7 — ReShade install strategy, state & conflict rules — **decided** (2026-12-24)

- Context: R2 (see `03-domain-notes.md`) established AMS2 is Direct3D 11, ReShade setup
  executables are self-extracting ZIPs that can be extracted without Wine, and modern
  Wine/Proton prefers an app-local native DLL without registry edits.
- Decision — **file-only install into the game directory; no Wine, no registry edits,
  no network in `core`**:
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

## D8 — ReShade payload acquisition & d3dcompiler distribution — **deferred / open** (2026-12-24)

- Question: how do the ReShade setup executable (and optional `d3dcompiler_47.dll`)
  reach the user? Options: user selects a locally downloaded file; frontend offers an
  explicit user-visible download from `https://reshade.me/downloads/...` with version
  pinning; or bundle a payload. Also: whether to fetch Microsoft's
  `d3dcompiler_47.dll` (LeShade mirrors it in its GitHub repo) — its redistribution
  license is not verified, so no bundling/copying until checked.
- Constraints: P5 (downloads only as a user-visible action; document URL and license of
  fetched content — ReShade is BSD-3-Clause-style, attribution preserved; I4
  compatibility), core stays network-free (it accepts local paths only, per D6/D7).
- Current behavior: **deferred** — `core` only reads payloads from local paths passed
  by the caller. No downloader, HTTP client, or bundled third-party binaries until the
  owner decides.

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
  - **Independent wrappers, no shared frontend crate.** Both `cli/` and the future
    `gui/` depend directly on `core` only; neither knows about the other. GUI is
    still a placeholder until Phase 3; its planned interface is documented in
    `01-project-structure.md` ("Planned GUI layer").
  - **CLI crate and dependency policy.** Add workspace member `cli/` (package
    `ams2-tools-cli`, binary `ams2-tools`) with a hand-written argument parser and
    no third-party dependencies beyond `core` (consistent with D6). Commands:
    `locate`, `reshade status`, `reshade uninstall`,
    `reshade install --payload <PATH> [--hlsl-compiler <PATH>]`, plus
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
- Consequences: any new user-facing operation (e.g. mod install, payload download
  after D8) must first land in `core` with its inverse and tests, then be wired into
  CLI and/or GUI; `05-reshade-parity.md` tracks features deliberately not yet
  covered relative to LeShade.
