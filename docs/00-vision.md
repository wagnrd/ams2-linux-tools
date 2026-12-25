# 00 — Vision & Goals

- Status: **active** (baseline created 2026-12-24)
- Owner decisions reflected here are recorded in `04-open-decisions.md`.

## Problem

- **Automobilista 2** (Reiza Studios) is a Windows-only sim racer. On Linux it runs via
  Steam Proton or Wine-based launchers (Lutris, Heroic). See `03-domain-notes.md`.
- Modding AMS2 (cars, tracks, skins, content packs) means manually copying files into the
  game directory and/or the game's user-data location inside a Wine prefix. This is
  fragile: game updates overwrite it, prefixes differ between setups, and mistakes can
  leave the game unlaunchable.
- ReShade setup on Linux means injecting proxy DLLs / Vulkan layers into a game/prefix —
  awkward to do by hand (and some APIs need registry edits too).
- Existing tools prove the demand but miss the Linux-native mark:
  - **AMS2CM** ([OpenSimTools/AMS2CM][ams2cm]) — C#/.NET, Windows-oriented, one-click
    installation of AMS2 mods. MIT.
  - **LeShade** ([Ishidawg/LeShade][leshade]) — Python/PySide6 ReShade manager for
    Linux; depends on Wine for registry work; ships AppImage/Flatpak/AUR/copr. MIT.

## Vision

A small suite of **Linux-first tools for Automobilista 2** that make modding and graphics
setup trivial, safe, and reversible. One repository hosting multiple tools that share a
single core of hard-won knowledge: where AMS2 lives on this machine, how its prefixes
work, what its mod formats are, and how ReShade attaches to it.

## Goals

- **G1 — Linux-first.** Native feel on Linux; Proton/Wine plumbing is an implementation
  detail hidden from the user as much as possible.
- **G2 — Safety & reversibility.** Never destroy user data or game files without backup
  or explicit confirmation; every mutating operation is undoable or logged (see
  `02-invariants.md` P1–P6).
- **G3 — AMS2-specific defaults, generic hooks.** Defaults tuned for AMS2, but the core
  should not make it impossible to support other Reiza titles or sims later.
- **G4 — Distributable.** Plan for real Linux distribution (AppImage/Flatpak/distro
  packaging) from early on, not as an afterthought.
- **G5 — Documented knowledge base.** This `docs/` tree *is* a deliverable: every future
  change extends it (rule enforced by `../AGENTS.md`).

## Non-goals (for now)

- Not a game launcher replacement; not a mod store or host.
- No piracy support; tools operate on legally obtained game files and mods.
- No commitment to Windows support (Linux is the target; Wine/Proton paths are our
  domain, but the *user experience* target is Linux desktops).
- No anti-cheat circumvention or anything that endangers multiplayer standing.

## Commitments made so far

| Commitment | Where recorded |
| --- | --- |
| MIT license | `04-open-decisions.md` D5 |
| Documentation discipline (docs updated in same change as code) | `../AGENTS.md` |
| No technology commitments until recorded as decisions | `04-open-decisions.md` D1 |
| Technology stack: Rust + gtk4-rs/libadwaita GUI, cargo workspace (core/cli/gui), Flatpak-first | `04-open-decisions.md` D1/D3/D4 |
| Frontend layering: `core::Session` facade, independent thin CLI/GUI wrappers, hand-written CLI parser, reversibility rule P6 | `04-open-decisions.md` D9 |
| Frontend coverage: GUI has all functionality; CLI covers basic install/uninstall/check/etc.; fine editing and multi-step processes are GUI-only; CLI-complex features must be flagged to the owner, who decides | `04-open-decisions.md` D10 |
| Initial GUI shell (GTK4/libadwaita over `core::Session`, startup ReShade status, install/uninstall flows, placeholder presets) and pinned GUI deps | `04-open-decisions.md` D11 |
| GUI activity sidebar: header progress button, width-morphing left sidebar (overlay narrow / push-wide), per-download/install cards and progress callbacks | `04-open-decisions.md` D12 |
| Safety invariants bind all future code | `02-invariants.md` |

## Roadmap (sketch — evolves in `04-open-decisions.md`)

- **Phase 0 — baseline harness (done 2026-12-24):** this repo skeleton, docs, license.
- **Phase 1 — domain research (largely done 2026-12-24):** verify the facts in
  `03-domain-notes.md` (research backlog R1–R4). R1 done (ModFile system, packed
  content); R2 research done (DX11, file-only `dxgi.dll`, no Wine/registry needed,
  setup-exe extraction verified) with in-game verification items listed in
  `03-domain-notes.md`; R3/R4 still open. D1–D8 recorded 2026-12-24 (D8 payload
  acquisition decided 2026-12-25).
- **Phase 2 — first tool: ReShade installer, core-first** (D2, decided 2026-12-24):
  **core + CLI + initial GUI shell landed, including pinned ReShade auto-download and
  the GUI activity sidebar, 2026-12-25** — `core` implements discovery, pinned download
  + payload extraction with progress callbacks, state, transactional
  install/uninstall, status inspection, `Session` facade + 69 unit tests; `cli/` provides
  the headless `ams2-tools` wrapper (12 unit tests, D9); `gui/` is a real
  GTK4/libadwaita mod-manager-style shell over `core::Session` (8 unit tests, D11/D12)
  covering startup status, install (auto-download/local payload + HLSL compiler),
  uninstall, details/refresh, placeholder preset rows and the download/install activity
  sidebar. Remaining: real in-game verification under Proton; optional
  `d3dcompiler_47.dll` acquisition (D8 piece still open); LeShade parity gaps tracked in
  `05-reshade-parity.md`.
- **Phase 3 — mod manager + full unified GUI** (reuses core safety machinery and
  `core::Session`; GUI calls the same core API as CLI): initial shell landed 2026-12-25
  (D11). Still to come: core-first real ReShade preset/shader management (add/remove/
  edit/activate + inverse, replacing placeholder rows), AMS2 mod management, fine
  INI/preset editing, conflict-resolution workflows. Per D10 the GUI is the complete
  frontend (all features), while the CLI keeps the basic headless operations and flags
  anything too complex for it to the owner.
- **Phase 4 — distribution & packaging (G4).**

## Reference projects

| Project | Stack | What we study from it |
| --- | --- | --- |
| [AMS2CM][ams2cm] | C#/.NET | AMS2 mod packaging/install semantics: what "one-click install" actually does to game + user dirs |
| [LeShade][leshade] | Python/PySide6 | Linux ReShade realities: Wine registry manipulation, DLL placement, Vulkan/D8 env-var quirks, AppImage/Flatpak/AUR packaging |

[ams2cm]: https://github.com/OpenSimTools/AMS2CM
[leshade]: https://github.com/Ishidawg/LeShade
