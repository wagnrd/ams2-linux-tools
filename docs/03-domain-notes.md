# 03 — Domain Notes (AMS2 / Steam / Proton / Wine / ReShade)

Working knowledge about the domain. Every fact is tagged per invariant I3:
`[verified]` = observed/read from a primary source · `[assumed]` = plausible, unconfirmed ·
`[needs-verification]` = must be checked before we build on it.

## Automobilista 2

- Developer/publisher: Reiza Studios; sim racer; Windows-only native build. `[assumed]`
  (common knowledge; confirm against the store page during research task R1)
- Steam AppID: **1066890** `[verified 2026-12-24 — Steam store URL
  store.steampowered.com/app/1066890, cross-checked against the SteamDB app page]`.
- Current game version at time of writing: V1.6.8.5 `[verified 2026-12-24 — Steam news
  hub]`. Updates are frequent; see trap 1 in `02-invariants.md`.
- Runs on Linux via Steam Proton (DXVK → Vulkan) or Wine-based launchers (Lutris,
  Heroic). `[assumed]`
- Primary mod distribution channel: RaceDepartment (AMS2CM's official docs live there).
  `[verified]` — linked from the AMS2CM README.
- Mod formats & install locations (game dir vs. user Documents inside the prefix;
  archive types such as `.mas`): `[needs-verification]` — research task R1. This is the
  single most important unknown for the future mod manager.
- User-data location ("My Documents" equivalent) inside a Proton prefix: `[needs-verification]` — R1.

## ReShade on Linux

- ReShade injects via proxy DLLs (e.g., `dxgi.dll`, `d3d11.dll`, `d3d12.dll`) next to the
  game executable, or via a Vulkan implicit layer for Vulkan titles. `[assumed]` (general
  ReShade knowledge; which flavor AMS2 needs under Proton is R2)
- LeShade (reference impl) manages all of this with a PySide6 GUI and **depends on Wine
  being installed** to add/remove registry keys in the game prefix; it documents env-var
  requirements for Direct3D 8 and Vulkan titles (set in the game's launcher). `[verified]`
  — read from the LeShade README on 2026-12-24.
- Open question: what graphics API does AMS2 actually use when running under Proton
  (DXVK presents Vulkan to the game, but the guest API is still Direct3D)? This determines
  which ReShade build/flavor our installer must place. `[needs-verification]` — R2.

## Steam / Proton mechanics

- Steam Proton prefixes live at `<steam>/steamapps/compatdata/<appid>/` (path shape
  depends on the Steam client generation). `[assumed]` — confirm exact current layout in R1;
  invariant P3 requires us to resolve this at runtime anyway.
- Compatibility-tool selection (Proton vs. Proton-GE vs. custom) changes prefix behavior
  and available overrides (`WINEDLLOVERRIDES`, env vars). `[assumed]`
- Steam "verify integrity" / game updates replace files in the game directory → mods and
  any injected DLLs may be removed or overwritten (trap 1 in `02-invariants.md`).
  `[assumed]`

## AMS2CM source map (R1 ground truth) — surveyed 2026-12-24

File tree of https://github.com/OpenSimTools/AMS2CM @ commit `d6922cd` `[verified —
GitHub API tree listing]`. Concepts observed in file names (their *semantics* are
`[needs-verification]` until we read the code):

- `src/Core/` holds the platform-independent logic; `src/GUI/` is WPF; `src/CLI/` is a
  console front-end; `src/Installer/` is a WiX Windows installer. Same "core + thin
  frontends" shape we committed to in D3 — evidence the shape survives contact with a real
  mod manager.
- **"Bootfiles" is an AMS2-specific mod concept**: `IBootfilesNaming`,
  `PrefixBootfilesNaming`, `BootfilesInstaller`, `GeneratedBootfilesInstaller`. Open
  question for R1: what are bootfiles in AMS2, and why does a mod manager generate them?
- **Package reconciliation** with pluggable backup strategies (`MoveFileBackupStrategy`,
  `SkipInstalledBackupStrategy`, `SkipUpdatedBackupStrategy`, `SuffixBackupStrategy`) and
  heavy test coverage (`ModReconciliationContextTest` ≈ 40 KB, `ModManagerTest` ≈ 43 KB).
  This is their answer to our P1/P2/P4 — study it before designing ours.
- `src/Core/IO/FreeDesktopTrash.cs` + `WindowsRecyclingBin.cs`: AMS2CM's IO layer already
  implements freedesktop.org trash semantics, i.e. it is Linux-aware at the IO level.
  `[verified: files exist in tree]`
- `src/Core/Games/Steam.cs` + `ISteamLibraryLocator`: Steam library discovery pattern to
  mirror in our `core` crate.
- State persistence is JSON-file based (`src/Core/State/JsonFile/`); app config is YAML
  (`src/Shared/Config.yaml`).
- Tests in `tests/Core.Tests/` mirror `src/Core/` — the fixture pattern to copy for our
  fake-prefix tests.

## Rust GTK toolchain — surveyed 2026-12-24

- `gtk4-rs`: bindings at 0.11.x (0.11.5 shipped Sept 2026), MIT-licensed; the official
  gtk-rs book includes a libadwaita chapter. `[verified — web search 2026-12-24]`
- `libadwaita` crate: safe bindings tracking libadwaita 1.x; a third-party project was
  seen using libadwaita-rs 0.9 with the `v1_5` feature flag. `[verified via search
  snippet — confirm exact current version on crates.io at scaffold time]`
- gtk-rs crates stay on 0.x with breaking changes between minors → pin exact versions
  (D1 constraint). `[assumed from version history; confirm at scaffold time]`
- Real-world GTK4/libadwaita Rust apps exist (e.g. Mission Center). `[assumed — not needed
  for the decision; verify at scaffold time if useful as a reference codebase]`

## Dev environment (this machine, 2026-12-24)

`[verified]` Present: git. Absent: cargo/rustc/rustup, flatpak, wine, pkg-config/GTK4
dev headers. Prerequisites before the scaffold (first code change): rustup (Rust
toolchain) and flatpak + the GNOME runtime; wine only if R2 concludes AMS2 needs registry
access (it may not — see the ReShade section above).

## Reference implementations

| | AMS2CM | LeShade |
| --- | --- | --- |
| URL | https://github.com/OpenSimTools/AMS2CM | https://github.com/Ishidawg/LeShade |
| License | MIT `[verified]` | MIT `[verified]` |
| Stack | C#/.NET (WPF-era desktop) | Python + PySide6 (Qt widgets) |
| Focus | AMS2 mod content manager: one-click install of mods | ReShade manager for any game; multi-API (DX8/9/10/11/12, OpenGL, Vulkan) |
| Linux angle | Windows-centric target | Linux-native; requires Wine for registry keys; AppImage/Flatpak/AUR/copr packaging |
| Studies for | mod install semantics, AMS2 content layout | ReShade injection mechanics, prefix handling, Linux packaging |

Both were inspected only at README level on 2026-12-24; deeper source study is a research
task, not yet scheduled.

## Research backlog

- **R1 — AMS2 ground truth:** ~~AppID~~ **done 2026-12-24: 1066890**; AMS2CM source map
  started (see "AMS2CM source map" above). Still open: game dir layout; user-data dir;
  mod archive formats; what a mod install actually touches (incl. the "bootfiles" concept);
  behavior across game updates.
- **R2 — ReShade under Proton for AMS2:** required API/flavor; DLL vs. Vulkan-layer
  approach; interaction with DXVK/`WINEDLLOVERRIDES`; what LeShade does for D8/Vulkan
  env vars and whether it applies to AMS2.
- **R3 — Prefix landscape:** how to robustly locate the AMS2 prefix across Steam
  (stock/GE), Lutris, Heroic; per-distro differences.
- **R4 — Packaging survey:** AppImage vs. Flatpak vs. distro repos for our target users
  (informs decision D4).