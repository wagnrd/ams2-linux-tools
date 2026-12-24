# 01 — Project Structure

- Status: **foundation** (layout decided 2026-12-24 per D1/D3/D4; code scaffold pending).
  Update this file in the same commit that changes the layout — rule I1.

## Current layout (2026-12-24)

```
ams2-tools/
├── AGENTS.md                  # rules for coding agents; entry point (read first)
├── README.md                  # short human-facing orientation
├── LICENSE                    # MIT (decision D5)
├── .gitignore                 # generic; extend when the scaffold lands
└── docs/
    ├── README.md              # docs index + reading order
    ├── 00-vision.md           # goals, vision, non-goals, roadmap
    ├── 01-project-structure.md# this file
    ├── 02-invariants.md       # invariants, oddities, traps
    ├── 03-domain-notes.md     # AMS2/Proton/Wine/ReShade facts (tagged)
    └── 04-open-decisions.md   # decision log
```

There is **no application code yet**. The stack is decided (D1: Rust + gtk4-rs/libadwaita;
D3: cargo workspace; D4: Flatpak-first) but the dev machine currently lacks the Rust
toolchain (see `03-domain-notes.md`, "Dev environment"), so the layout below is created
as the first code change.

## Layout (decided 2026-12-24 — scaffold pending)

```
ams2-tools/
├── Cargo.toml           # cargo workspace root (members: core, gui, cli)
├── core/                # crate: ALL domain logic, zero GUI deps
├── gui/                 # crate: gtk4-rs + libadwaita, thin shell over core
├── cli/                 # crate: later — headless front-end over core
├── packaging/flatpak/   # Flatpak manifest, appdata, icon (D4)
├── docs/                # this knowledge base
└── ...
```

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
- **Rust:** edition is chosen at scaffold time and recorded here; gtk-rs bindings are
  pinned to exact versions (0.x breaks between minors — D1 constraint); workspace-level
  clippy/rustfmt configuration is set at scaffold time; `cargo test` is the test entry
  point, with fixtures under each crate's `tests/fixtures/`.
- **Commit messages** explain *why*, not just *what* (see `../AGENTS.md`).