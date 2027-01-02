# AGENTS.md — instructions for coding agents

This file is the entry point for any AI agent (or human) working on this repository.
Read it fully before making changes. **It is also a rule about how to keep documentation
alive: you must follow the Documentation Discipline below.**

## What this project is

`ams2-tools` is a suite of tools for running and modding racing sims **on Linux**,
started with **Automobilista 2** (Reiza Studios) and now designed as a **general-purpose
mod and ReShade manager** with game auto-discovery and per-game profiles (D14, 2027-01-01):
AMS2 and Assetto Corsa Rally are the first design targets, Assetto Corsa next; the number
of supported sims is unbounded. Current implementation is still AMS2-only: a ReShade
installer and an initial mod-manager-style GUI, with full mod/preset management and the
multi-section multi-sim layout designed/planned (ReShade Manager / Mod Manager / Mod
Browser / Game info), in the spirit of [AMS2CM][ams2cm] and
[LeShade][leshade].

**Current phase: Phase 2 core + CLI + GUI with activity sidebar landed, including pinned
ReShade auto-download (2026-12-25); multi-sim multi-section design mocked up (2027-01-01).**
`core` implements the ReShade installer
(Steam/AMS2 discovery, pinned checksum-verified ReShade 6.9.1 download when no payload
is given, payload extraction, state, transactional install/uninstall, `Session` facade,
read-only status, and download/install progress callbacks; 69 unit tests). `cli/` is the
headless `ams2-tools` wrapper over `core` (12 unit tests); `gui/` is a
GTK4/libadwaita mod-manager-style shell over `core::Session` with startup ReShade
status, install/uninstall/local-payload flows, details, three placeholder preset rows
with radio selection, and a GNOME-style activity sidebar with per-download/install
progress (8 unit tests; real preset/shader management still follows). The technology
stack and install strategy are decided — Rust + GTK4/libadwaita via pinned gtk4-rs
crates, cargo workspace (MSRV 1.92 from `gtk4` 0.11.5), Flatpak-first, minimal core
deps (plus the pinned HTTPS client for D8), file-only ReShade install, independent thin
CLI/GUI wrappers over `core::Session` (see `docs/04-open-decisions.md` D1, D3–D12). Frontend policy (D10): the
GUI has all functionality; the CLI covers the basic install/uninstall/check/etc.
operations; fine editing and multi-step processes are GUI-only, and anything too
complex for the CLI must be flagged to the owner rather than silently omitted. The
project's foundation — goals, conventions, invariants, and the documentation discipline
every future change must extend — lives in `docs/`.

**Execution rule (owner, 2026-12-24):** do not execute build/test/tool commands in the
agent sandbox unless absolutely necessary; run them on the host via `flatpak-spawn --host`
(see `docs/03-domain-notes.md`, "Dev environment").

## Documentation Discipline (non-negotiable)

All integral and basic knowledge about this project lives in `docs/`. Future prompts must
be able to orient themselves from these files alone. The rules:

1. **Read before you change.** Before any non-trivial change, read the docs listed in the
   map below that relate to what you are touching.
2. **Update in the same change.** If your change adds/removes/renames a module, changes
   the project structure, introduces an invariant or oddity, settles an open decision, or
   teaches you a fact about the domain — update the corresponding doc **in the same
   commit**. Docs that lag behind code are a bug.
3. **No silent decisions.** Never settle a technology, architecture, or scope question
   implicitly. Record it in `docs/04-open-decisions.md` (status: decided, with date and
   rationale). If the owner defers a question, record it as deferred — do not decide for them.
4. **Tag domain facts.** In `docs/03-domain-notes.md`, mark every fact as
   `[verified]`, `[assumed]`, or `[needs-verification]`. Never present an assumption as
   a fact. Promote/demote tags as evidence arrives.
5. **Keep the index honest.** Every new doc file must be listed in `docs/README.md`.
6. **Safety invariants are law.** See `docs/02-invariants.md`. Product safety invariants
   (P1–P6) bind all future code; harness invariants (I1–I5) bind this file's process.

## Where to look for what

| Question | File |
| --- | --- |
| Why does this project exist? Goals, vision, non-goals, roadmap | `docs/00-vision.md` |
| What is the repo layout? What do the modules/dirs do? | `docs/01-project-structure.md` |
| What must never break? Invariants, oddities, gotchas | `docs/02-invariants.md` |
| Facts about AMS2, Proton/Wine, ReShade, reference projects; dev environment & execution rules | `docs/03-domain-notes.md` |
| What has been decided / what is still open? | `docs/04-open-decisions.md` |
| What ReShade features are covered vs. LeShade, what is missing and why? | `docs/05-reshade-parity.md` |
| Multi-sim plan: game profiles, ReShade Manager / Mod Manager / Mod Browser / Game info, open questions | `docs/06-multisim-ui-plan.md` |
| Documentation map and maintenance rules | `docs/README.md` |
| UI layout proposals / wireframe mockups before implementation | `design/README.md` (D13) |
| Implementation plans: detailed work briefs written before a change | `plans/README.md` |

## Change checklist (run before committing)

- [ ] New/renamed/removed top-level dir or module → `docs/01-project-structure.md`
- [ ] New invariant, gotcha, or "weird but intentional" behavior → `docs/02-invariants.md`
- [ ] Learned a domain fact (AMS2/Steam/Proton/ReShade/etc.) → `docs/03-domain-notes.md` (tagged)
- [ ] Made or deferred a decision → `docs/04-open-decisions.md`
- [ ] Vision/scope shifted → `docs/00-vision.md`
- [ ] New doc file → listed in `docs/README.md` and in the map above

## Commit & hygiene rules

- License is **MIT** (decided 2026-12-24, `docs/04-open-decisions.md` D5). Do not add
  code or dependencies with incompatible licenses without recording a new decision.
- Write commit messages that explain *why*, not just *what*.
- Keep this file short and current; it is a rules file, not a history file.

[ams2cm]: https://github.com/OpenSimTools/AMS2CM
[leshade]: https://github.com/Ishidawg/LeShade
