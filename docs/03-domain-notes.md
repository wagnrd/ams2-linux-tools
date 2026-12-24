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
- Game dir layout: `[verified 2026-12-24 — inspected on this machine]`
  `~/.local/share/Steam/steamapps/common/Automobilista 2/` root holds `Audio/`, `GUI/`,
  `Languages/`, `Movies/`, `Pakfiles/`, `Pakfiles.x64/`, `Render/`, `Resources/`,
  `Settings/`, `Support/`, `TextureOverrides/`, `TOCFiles/`, `UserData/`, `Vehicles/`,
  `x64/`, plus loose `AMS2.exe` / `AMS2AVX.exe` (the AVX2 build; AMS2CM's config uses
  `AMS2AVX` as the process name). Content is **packed**:
  `Pakfiles/{TRACKS,VEHICLES,CROWDS,PITSTOPS,DRIVERS,DIR,SCRIPTS}/` holds ~4,000
  `.bff` files (proprietary container, magic `PAK`+space); `Vehicles/` holds only loose
  `Textures/`. **Naming trap:** `Resources/*.pak` are CEF/Chromium resource packs, *not*
  game content — never conflate the two `.pak`/`.bff` families in code or docs.
- Mod formats — **resolved 2026-12-24 by the game's own bundled documentation**
  (`UserData/Mods/README.txt`, shipped inside the game): `[verified]`. The official
  mechanism is the **ModFile**: each mod is a uniquely-named directory (ideally
  alphanumeric, no spaces) under the *game install's* `UserData/Mods/`, containing a
  ModFile XML (required `Name` field; optional `DisplayName`, currently unused by the
  client) plus supporting files `vehiclelist.lst` (vehicles to load, "just as it would be
  if it was appended to the games main lst via bootfiles") and `driveline.rg` (extra
  driveline records); optional readme/changelog/paint templates are recommended.
  `UserData/Mods/Example.zip` is the shipped template (a plain zip whose top folder
  mirrors game-tree layout: `GUI/`, `Pakfiles/`, `Vehicles/`,
  `UserData/Mods/<modid>/`). Consequence for us: **the game natively scans
  `UserData/Mods/` — a Linux-native mod manager is file placement + XML generation, no
  registry/Wine needed** (feeds D2/R2). Whether in-the-wild mods are always plain zips:
  `[needs-verification]` (AMS2CM's ArchiveInstaller wraps libarchive, i.e. it accepts
  more than zip — confirm what real packs use).
- "Bootfiles" concept — **resolved 2026-12-24** (same README): bootfiles are Reiza's
  *legacy* manual mechanism (users appending to content lists / driveline files across
  game versions); the ModFile system exists precisely "to remove the need of users to
  install bootfiles and maintain content lists and driveline files across game versions."
  A clean install contains **no loose** `vehiclelist.lst` / `tracklist.lst` /
  `driveline.rg` anywhere in the game dir (verified by full-tree find) — base lists are
  internal/packed. AMS2CM's `GeneratedBootfilesInstaller` generates its own combined
  lists; whether that is still required alongside native ModFile support is an open R1
  question.
- User-data location ("My Documents" equivalent) inside a Proton prefix:
  `<prefix>/drive_c/users/steamuser/Documents/Automobilista 2/`. `[verified 2026-12-24 on
  this machine]` — contains `savegame/`, `workshop/`, `ugc/`, `records/`, `log/`,
  `graphicsconfigdx11.xml`, `ffb_custom_settings.txt`, `triplescreensettings.xml`. Internal
  layout still needs mapping (R1). The `graphicsconfigdx11.xml` filename hints the guest
  graphics API is Direct3D 11 — relevant to the ReShade-flavor question (R2);
  `[needs-verification]`.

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

- Steam Proton prefixes live at `<steam>/steamapps/compatdata/<appid>/`. `[verified
  2026-12-24 on this machine]` — `~/.local/share/Steam/steamapps/compatdata/1066890/`
  exists with `pfx/` (standard `drive_c/users/steamuser/` layout plus `system.reg` /
  `userdef.reg` / `user.reg`) alongside `pfx.lock`, `config_info`, `tracked_files`,
  `upscaler_files`, `version`. Path shape is confirmed **for this client generation only** —
  invariant P3 still requires runtime resolution (other clients/versions may differ).
- `~/.local/share/Steam/steamapps/libraryfolders.vdf` exists and maps app 1066890 →
  `/home/wagnrd/.local/share/Steam`. `[verified 2026-12-24]` — AMS2CM's `Steam.cs`
  discovery pattern (parse `libraryfolders.vdf`, find the app's library, use its path)
  ports to Linux as-is; the Windows registry half of that class is irrelevant to us.
  P3 still requires runtime resolution (flatpak/snap Steam and other clients may differ).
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

Semantics read from source on 2026-12-24 (upgraded from file names to behavior):

- App config is YAML (`src/Shared/Config.yaml`): `Game.SteamId/Path/ProcessName`
  (process `AMS2AVX`) and `ModInstall.ExcludedFromConfig` — glob patterns excluding
  specific files (e.g. an IndyCar `.crd`) from the manager's reconciliation.
- `ArchiveInstaller` wraps **libarchive** (LibArchive.Net) with large streaming buffers
  (8 MiB blocks, 128 MiB copy) — mod archives are generic archive containers; our `core`
  should use equivalent streaming extraction (zip crate / libarchive bindings) with the
  same P1/P2 hardening (path traversal, symlinks, size bombs).
- `BaseModInstaller`: glob-matcher-driven file selection + staging root + post-processing
  hooks; `ConfigEntries` (crd/trd/driveline records) is combined across mods — `.crd`/
  `.trd` semantics still `[needs-verification]` (likely per-vehicle setup/record files).
- `ReconciliationAction`: package identity model = name, optional version hash,
  dependency set, install time, install state, installed-files set, shadowed-by set —
  the closest existing design to our P1/P2/P4 state persistence; study before designing.
- `PrefixBootfilesNaming`: bootfile packages are identified by a configurable name
  prefix; the generated combined list package is `<prefix>_generated`.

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

- **Rust toolchain: installed 2026-12-24** `[verified]` via the official rustup script
  (chosen over distro packaging: user-scoped, no sudo, canonical, version-managed):
  rustc/cargo **1.101.0** stable + rustfmt + clippy, in `~/.cargo` + `~/.rustup`.
  `findmnt` confirms `$HOME` is a bind mount of the host's btrfs subvolume
  (`/dev/nvme0n1p3[/home00/wagnrd]`) — so this install *is* also a host install and
  survives the sandbox. Owner requirement (2026-12-24): **the host stays the canonical
  build/run environment**; the sandbox is for research and check-only work.
- **Sandbox link limitation** `[verified 2026-12-24]`: the agent sandbox (Freedesktop
  SDK 26.08 base) has **no C toolchain** (no cc/gcc/clang, no `libgcc_s`, no `crt1.o`),
  so linking gnu-target binaries fails inside it even with `rust-lld` (`unable to find
  library -lgcc_s`). Inside the sandbox: `cargo check` / `clippy` / `fmt` /
  `check --all-targets` work (no linking required); `cargo build` / `cargo test` must
  run on the host.
- **Host status (owner-confirmed 2026-12-24):** flatpak **and** gcc are already
  installed on the host; the scaffold's `cargo test` ran successfully on the host
  (build + link + test end-to-end). Still unconfirmed on the host: GTK4/libadwaita dev
  headers (needed when `gui/` gains real GTK code — dnf-based hosts:
  `gtk4-devel libadwaita-devel`, or build inside `org.gnome.Sdk`), and the GNOME
  runtime/SDK for the Flatpak packaging phase. wine only if R2 concludes AMS2 needs
  registry access (it may not — see the ReShade section above and the ModFile finding:
  native mod install needs no registry at all).

### The agent's sandbox (OpenCode runs as a Flatpak app)

The coding agent itself runs sandboxed as Flatpak app `ai.opencode.opencode`
(`container=flatpak`, runtime `org.freedesktop.Platform/26.08`). `[verified 2026-12-24]`

- **Home is fully shared read/write** (`filesystems=home`): from inside the sandbox the real
  `~/.local/share/Steam` (incl. the AMS2 appmanifest and the `compatdata/1066890` prefix)
  and all other home content are directly observable — no escape needed for R1/R3 research.
- **Network egress is allowed** from inside the sandbox.
- **The `flatpak` CLI is absent inside the sandbox** (hence the note above); the host has
  it — the agent app is itself flatpak-distributed.
- **`flatpak-spawn --host` escapes to the real host** (the app's manifest grants
  `org.freedesktop.Flatpak=talk`): `[verified 2026-12-24]` — host PID 1 is `systemd`
  with ~663 processes, vs. `bwrap` / ~19 inside. This reaches anything outside `$HOME`
  (system paths, host services).

**Which situation gets what:**

- *Agent research / scoping (now):* shared home + network suffice for essentially every
  AMS2/Steam/Proton question; prefer those paths. The host escape is a fallback for
  host-side facts only (host packages, system services) — use sparingly, read-only where
  possible.
- *Shipped ams2-tools:* the product's own Flatpak manifest is part of the product surface —
  declare only permissions the tool truly needs and document them (see the D4 constraint
  and trap 5 in `02-invariants.md`). Shipped code must **never** depend on
  `flatpak-spawn --host` or any other host escape.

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

- **R1 — AMS2 ground truth:** ~~AppID~~ **done: 1066890**; ~~user-data dir~~ **done**;
  ~~game dir layout~~ **done 2026-12-24** (packed `.bff` content; CEF `.pak` trap);
  ~~mod formats~~ **done 2026-12-24** — official ModFile system from the game's own
  `UserData/Mods/README.txt`; ~~bootfiles~~ **resolved: legacy mechanism superseded by
  ModFile**. Still open: whether AMS2CM-style generated bootfiles are needed alongside
  native ModFile support; `.crd`/`.trd` file semantics; archive formats used by
  in-the-wild mods (zip confirmed for the shipped example only); what a mod install
  touches beyond `UserData/Mods/` (the Example.zip template also shows `GUI/`,
  `Pakfiles/`, `Vehicles/` trees — clarify whether those are copied into the game dir);
  behavior across game updates (trap 1).
- **R2 — ReShade under Proton for AMS2:** required API/flavor; DLL vs. Vulkan-layer
  approach; interaction with DXVK/`WINEDLLOVERRIDES`; what LeShade does for D8/Vulkan
  env vars and whether it applies to AMS2.
- **R3 — Prefix landscape:** how to robustly locate the AMS2 prefix across Steam
  (stock/GE), Lutris, Heroic; per-distro differences.
- **R4 — Packaging survey:** AppImage vs. Flatpak vs. distro repos for our target users
  (informs decision D4).
