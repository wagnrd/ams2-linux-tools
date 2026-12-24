# 01 — Project Structure

- Status: **scaffold landed 2026-12-24** (layout per D1/D3/D4; workspace + `core` + `gui`
  stubs exist and pass `cargo check`/`clippy`/`fmt`). Update this file in the same commit
  that changes the layout — rule I1.

## Current layout (2026-12-24, scaffold landed)

```
ams2-tools/
├── AGENTS.md                  # rules for coding agents; entry point (read first)
├── README.md                  # short human-facing orientation
├── LICENSE                    # MIT (decision D5)
├── .gitignore                 # includes target/ (cargo build output)
├── Cargo.toml                 # cargo workspace root (members: core, gui)
├── core/                      # crate: ALL domain logic, zero GUI deps
│   ├── Cargo.toml
│   └── src/lib.rs             # placeholder fn + test proving the harness works
├── gui/                       # crate: gtk4-rs + libadwaita (stub until build host
│   ├── Cargo.toml             #   provides GTK4/libadwaita dev libraries)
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

## Crate responsibilities (D3 — binding)

Crate responsibilities (D3):

| Crate | May contain | Must NOT contain |
| --- | --- | --- |
| `core` | prefix/Steam discovery, path resolution, archive extraction, ReShade install/uninstall, mod operations, state persistence | any GTK/UI dependency; user-interface concerns of any kind |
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
  (`unsafe_code = "deny"`); `cargo test` is the test entry point, with fixtures under
  each crate's `tests/fixtures/`. **Where tests run:** linking needs a C toolchain the
  agent sandbox lacks — `cargo build`/`test` run on the host (see `03-domain-notes.md`,
  "Dev environment"); the sandbox runs check/clippy/fmt only.
- **Commit messages** explain *why*, not just *what* (see `../AGENTS.md`).
