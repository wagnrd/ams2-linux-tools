# 01 — Project Structure

- Status: **baseline** (structure will grow with the code; update this file in the same
  change that changes the layout — rule I1).

## Current layout (2026-12-24)

```
ams2-tools/
├── AGENTS.md                  # rules for coding agents; entry point (read first)
├── README.md                  # short human-facing orientation
├── LICENSE                    # MIT (decision D5)
├── .gitignore                 # generic, stack-agnostic; extend when stack is decided
└── docs/
    ├── README.md              # docs index + reading order
    ├── 00-vision.md           # goals, vision, non-goals, roadmap
    ├── 01-project-structure.md# this file
    ├── 02-invariants.md       # invariants, oddities, traps
    ├── 03-domain-notes.md     # AMS2/Proton/Wine/ReShade facts (tagged)
    ├── 04-open-decisions.md   # decision log
```

There is **no application code yet**. The technology stack is deliberately undecided
(`04-open-decisions.md` D1), so no source tree exists on purpose — do not create one
until D1 is decided.

## Planned layout (PLACEHOLDER — not committed to)

The sketch below is a placeholder to be replaced when D1/D3 are decided. It reflects the
common shape of both reference projects and the "one repo, shared core" vision (G3):

```
src/           # application code (language TBD)
tests/         # tests mirroring src/ where practical
packaging/     # AppImage/Flatpak/distro packaging assets (decision D4)
docs/          # this knowledge base
```

## Conventions

- **Docs are numbered** `NN-topic.md` in `docs/` so they can be referenced stably and
  reordered by prefix if needed. New docs get the next free number and must be added to
  the index in `docs/README.md` and the map in `../AGENTS.md`.
- **One fact, one home.** Each piece of knowledge has a single canonical doc (see the
  "Where to look for what" table in `../AGENTS.md`); link rather than duplicate.
- **Code conventions (language, formatting, linting, test framework):** TBD with D1.
  When decided, record them here *and* encode machine-checkable ones in tooling config.