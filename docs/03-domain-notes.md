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
  layout still needs mapping (R1). The `graphicsconfigdx11.xml` filename confirms the guest
  graphics API is Direct3D 11 — matching the R2 findings below. `[verified 2026-12-24 —
  file exists in prefix; community reports]`

## ReShade on Linux (R2 research, 2026-12-24)

### ReShade payload & distribution facts

- ReShade injects through proxy DLLs placed next to the game executable (DX9
  `d3d9.dll`, DX10 `d3d10.dll`, DX11 `dxgi.dll` or `d3d11.dll`, DX12 `dxgi.dll`,
  OpenGL `opengl32.dll`) or a Vulkan implicit layer. `[verified — ReShade runtime
  source, LeShade installer source, SteamTinkerLaunch wiki]`
- Latest release at research time: tag **v6.9.1**. Download URL
  `https://reshade.me/downloads/ReShade_Setup_6.9.1.exe` (4,171,000 bytes; SHA-256
  `383354d97bab8378bcc132e2e214010f7220f45021903108754bc4dac01b8eca`). `[verified
  2026-12-24 — downloaded]`
- `ReShade_Setup_6.9.1.exe` is a PE32 `.NET` executable that is also a valid ZIP:
  a PE stub is prepended to the ZIP payload (so ZIP central-directory/local-header
  offsets are relative to the ZIP start, not the file), and a PKCS#7 Authenticode
  signature blob (7,960 bytes) is appended after the EOCD record. ZIP entries:
  `ReShade32.dll` (4,209,432 B), `ReShade32.json`, `ReShade32_XR.json`,
  `ReShade64.dll` (5,395,736 B, SHA-256
  `6a8c5eef0e68edc7cbc97d5bb215a765345bf02d945d2fd16d7807f77cc4a5a5`),
  `ReShade64.json`, `ReShade64_XR.json`. The JSON files are Vulkan layer manifests;
  there is no version metadata inside the archive. `[verified 2026-12-24 — inspected
  with Python zipfile and parsed/extracted with our Rust reader]`. Consequence:
  extraction needs no Wine; `archive.rs` supports this layout (oddity 9 in
  `02-invariants.md`).
- ReShade license: BSD-3-Clause-style text, "Copyright 2014 Patrick Mours. All rights
  reserved." — compatible with this MIT project; copyright notice must be preserved
  when redistributing. `[verified 2026-12-24 — LICENSE.md in crosire/reshade]`
- LeShade installer behavior (`install.py`, read 2026-12-24): extracts
  `ReShade64.dll`; maps DX11 → `d3d11.dll`, DX12 → `dxgi.dll`, DX10 → `d3d10.dll`,
  DX9 → `d3d9.dll`, OpenGL → `opengl32.dll`; downloads a Microsoft
  `d3dcompiler_47.dll` from
  `https://github.com/Ishidawg/reshade-installer-linux/raw/main/d3dcompiler_dll/{win64,win32}/d3dcompiler_47.dll`
  into the game dir if absent; creates `reshade-shaders/{Shaders,Textures}`; writes a
  full `ReShade.ini` `[GENERAL]` section including
  `IntermediateCachePath=C:\users\steamuser\AppData\Local\Temp\ReShade` (hardcoded
  steamuser path) and `PreprocessorDefinitions` depth defaults; sets no DLL overrides
  for DX11 (only wrapper instructions for D3D8/Vulkan); stores manager state in
  `~/.config/leshade/manager.json`; uninstall deletes `api_dll`, `ReShade*.*`,
  `reshade*.*`, `renodx*.*`, `reshade-shaders`. `[verified — source read]`
- SteamTinkerLaunch wiki: DX11 default is `dxgi.dll` (or `d3d11.dll`); claims Wine
  needs a DLL override (STL sets it); always installs `d3dcompiler_47.dll`; some Proton
  setups need `WINEDLLOVERRIDES="d3dcompiler_47=n,b"`; warns about `ReShade.ini`
  line endings. `[verified — wiki read]`
- Community forum report (2025): AMS2 is DX11; ReShade 6.4.1 works while 6.5.1
  crashes to desktop; launching via `dxgi.dll` works; LeShade's compatibility list does
  not mention AMS2. `[community report — needs-verification on this machine]`

### AMS2 under Proton on this machine

- Local compatibility tool: `Proton-CachyOS Latest-x86_64_v3`
  (`compatibilitytools.d`), prefix `config_info` reports `11.0-100`. `[verified
  2026-12-24 — inspected on this machine]`
- Prefix `system32` contains DXVK `dxgi.dll` (5.28 MB, MS Windows PE) and `d3d11.dll`
  (7.28 MB DXVK), `d3d12.dll`/`d3d12core.dll`, plus Wine's builtin PE
  `d3dcompiler_47.dll` (370,537 B, marked "for WINE"). `user.reg` has no `DllOverrides`
  entry for AMS2 (only Proton app-default entries for other apps). `[verified
  2026-12-24 — inspected prefix files/registry]`
- Proton-CachyOS `proton` script sets `WINEDLLOVERRIDES` per launch (`dxgi=n`,
  `d3d11=n`, `d3d12=n`, `d3d10core=n`, `d3d9=n`, `nvapi*=n`, …) and copies
  `d3dcompiler_*.dll` builtins into the prefix; no user registry edit is required for
  game-dir native DLLs. `[verified — read the installed proton script]`
- Wine loader evidence (`dlls/ntdll/unix/loadorder.c`): for non-system-directory DLLs,
  `get_load_order` runs `version_heuristics`; a DLL with no version resource yields
  `LO_NATIVE_BUILTIN`, and an unknown vendor falls through to the `{ {0},
  LO_NATIVE_BUILTIN }` terminator. So an app-local native `dxgi.dll` (or
  `d3dcompiler_47.dll`) in the game directory is preferred over the prefix builtin
  under modern Wine/Proton without any override; Proton's `dxgi=n` reinforces it.
  `[verified — Wine source + Proton script]`
- ReShade runtime source: default shader search path is `.\`; `EffectSearchPaths`,
  `TextureSearchPaths`, `PresetPath` are read from `[GENERAL]`; if
  `IntermediateCachePath` is missing/unresolvable it falls back to the temp dir /
  `ReShade` instead of failing. Therefore omitting it avoids a hardcoded Windows
  user path (P3). `[verified — ReShade runtime.cpp]`
- **Chosen proxy DLL: `dxgi.dll`** (D7) — matches SteamTinkerLaunch's DX11 default and
  the community report for AMS2; LeShade's `d3d11.dll` mapping is an alternative.
  Which of the two behaves better in AMS2 is `[assumed]` until tested in-game.
- **`d3dcompiler_47.dll`:** Wine/Proton provides a builtin, but whether AMS2 + ReShade
  needs the native Microsoft DLL (LeShade/STL always install one) is
  `[needs-verification]`. Core accepts an optional user-supplied file and manages it
  with the same safety rules; it never downloads it (D8, decided 2026-12-25: auto-download
  covers the ReShade setup exe only, not the Microsoft DLL).

### Remaining R2 verification (needs a game launch / owner)

- Actually launch AMS2 under Proton with the installed `dxgi.dll` and confirm ReShade
  loads, renders its overlay, and finds shaders/presets from the seeded INI.
- Confirm whether the Wine builtin `d3dcompiler_47.dll` suffices, or a native
  Microsoft DLL is required (and then settle its acquisition/licensing — D8).
- Pick a recommended ReShade version: v6.9.1 is current, parsed correctly, and is the
  D8 pinned auto-download version, but community reports mention 6.4.1 working and 6.5.1
  crashing; test 6.9.1 in AMS2. (D8 payload acquisition was decided 2026-12-25: pinned
  v6.9.1 auto-download when `--payload` is omitted; explicit `--payload` stays offline;
  `d3dcompiler_47.dll` remains user-supplied only.)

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

## Rust GTK toolchain — surveyed 2026-12-24, pinned 2026-12-25

- `gtk4-rs`: bindings at 0.11.x (0.11.5 shipped Sept 2026), MIT-licensed; the official
  gtk-rs book includes a libadwaita chapter. `[verified — crates.io + crate manifest
  2026-12-25]` The pinned `gtk4` 0.11.5 crate declares `rust-version = "1.92"`, which
  raises the workspace MSRV from 1.85 to **1.92**. `[verified 2026-12-25]`
- `libadwaita` crate: exact version **0.9.2**, MIT-licensed, safe bindings tracking
  libadwaita 1.x. `[verified — crates.io 2026-12-25]` The host runtime is GTK **4.24.2**
  / libadwaita **1.10.0**; GUI feature flags are `gtk4/v4_10` and
  `libadwaita/v1_5,gtk_v4_10` (GTK >= 4.10 / libadwaita >= 1.5 baseline).
  `[verified 2026-12-25]`
- gtk-rs crates stay on 0.x with breaking changes between minors → pin exact versions
  in `gui/Cargo.toml` (D1 constraint, D6/D11). The transitive tree is all permissive
  (MIT / Apache-2.0 / ISC / BSD-3-Clause / Unlicense / CDLA-Permissive-2.0).
  `[verified via cargo tree 2026-12-25]`
- libadwaita's built-in CSS status classes `.error` (red), `.success` (green) and
  `.accent` are available in the bundled `gtk.css` and work across light/dark themes;
  the GUI uses them instead of custom color CSS. `[verified via gresource extract
  2026-12-25]`
- Real-world GTK4/libadwaita Rust apps exist (e.g. Mission Center). `[assumed — not needed
  for the decision; verify at scaffold time if useful as a reference codebase]`

## Dev environment (this machine, 2026-12-24)

- **Rust toolchain: installed 2026-12-24** `[verified]` via the official rustup script
  (chosen over distro packaging: user-scoped, no sudo, canonical, version-managed):
  rustc/cargo **1.101.0** stable + rustfmt + clippy, in `~/.cargo` + `~/.rustup`.
  `findmnt` confirms `$HOME` is a bind mount of the host's btrfs subvolume
  (`/dev/nvme0n1p3[/home00/wagnrd]`) — so this install *is* also a host install and
  survives the sandbox. Owner requirement (2026-12-24): **the host stays the canonical
  build/run environment**.
- **Owner execution rule (2026-12-24):** **do not execute commands in the agent sandbox
  unless absolutely necessary** — it introduces too much complexity (missing C toolchain,
  musl workarounds, two environments to reason about). Run builds, tests, clippy, fmt and
  other tool commands on the **host** via `flatpak-spawn --host`, e.g.:
  ```sh
  flatpak-spawn --host sh -c 'cd /home/wagnrd/Projects/ams2-tools && PATH="$HOME/.cargo/bin:$PATH" cargo test'
  ```
  File edits and read-only research stay in the agent environment; execution goes to the
  host.
- **Sandbox link limitation** `[verified 2026-12-24]`: the agent sandbox (Freedesktop
  SDK 26.08 base) has **no C toolchain** (no cc/gcc/clang, no `libgcc_s`, no `crt1.o`),
  so gnu-target linking/tests fail inside it (`linker 'cc' not found` /
  `unable to find library -lgcc_s`). A fallback exists (static musl target with the
  rustup-bundled `rust-lld`; 54 core tests passed that way on 2026-12-24), but it is
  **not the normal workflow** and should not be used when host execution is possible.
  Limitation: crates whose build script / proc macro must compile-and-link a host binary
  fail in the sandbox (tried `serde_json`/`sha2`/`crc32fast`, reverted — D6).
- **Host status (owner-confirmed 2026-12-24; updated 2026-12-25):** flatpak, gcc,
  rustc/cargo 1.101.0 + rustfmt + clippy are installed on the host. As of the GUI
  activity sidebar (2026-12-25), `cargo test --workspace` passes **89/89** tests on the
  host gnu target (69 core + 12 CLI + 8 GUI), `cargo clippy --workspace --all-targets
  -- -D warnings` and `cargo fmt --all -- --check` are clean. (Earlier milestones: 54
  core on 2026-12-24; 70 total = 59 core + 11 CLI; 79 total = 67 core + 12 CLI after
  D8; 85 total = 67 core + 12 CLI + 6 GUI with the initial shell.)
  The host has GTK **4.24.2** and libadwaita **1.10.0** (runtime **and** dev):
  `gtk4-devel` 4.24.2 and `libadwaita-devel` 1.10.0 were installed on 2026-12-25
  `[verified 2026-12-25 — rpm -q + pkg-config --modversion on the host]`, so a plain
  `cargo run -p ams2-tools-gui` / `cargo test` on the host now resolves `gtk4`,
  `libadwaita-1`, `gdk-pixbuf-2.0`, `pango`, `cairo` and `graphene-gobject-1.0` via
  system pkg-config with **no** `PKG_CONFIG_*` env vars needed. History: the initial
  2026-12-25 GUI build used a temporary Fedora 45 devel sysroot extracted to
  `/tmp/ams2-devel-root` with `PKG_CONFIG_SYSROOT_DIR`/`PKG_CONFIG_PATH`; that
  workaround is obsolete now that the dev packages are installed (the stale
  `/tmp/ams2-devel-root` may be deleted). A Fedora 45+ host is the current reference;
  other distros need their equivalent `gtk4`/`libadwaita` -devel packages. Builds inside
  `org.gnome.Sdk` remain an option for reproducible packaging; the GNOME runtime/SDK for
  Flatpak packaging is still unconfirmed.
  No Wine is needed for our file-only ReShade DX11 path or native ModFile mod installs
  (ReShade section above); wine only if a future feature requires prefix registry
  access.
- **CLI live verification (2026-12-25)** `[verified on host]`: built
  `target/debug/ams2-tools` and ran it on the real host AMS2 install
  (`~/.local/share/Steam/steamapps/common/Automobilista 2`, x86-64). Before touching
  anything, `locate` and `reshade status` showed no ReShade installation and no
  unmanaged target paths. Re-downloaded ReShade 6.9.1 setup to a temporary path (SHA-256
  `383354d97bab8378bcc132e2e214010f7220f45021903108754bc4dac01b8eca`, matching the
  documented value). Ran the full cycle with an **isolated temporary `XDG_STATE_HOME`**
  so the real default `~/.local/state/ams2-tools/state.json` stayed absent:
  `reshade install --payload target/live-verify/ReShade_Setup_6.9.1.exe` → `dxgi.dll`
  (5,395,736 B, SHA-256 `6a8c5eef0e68edc7cbc97d5bb215a765345bf02d945d2fd16d7807f77cc4a5a5`),
  `ReShade.ini` (141 B, SHA-256 `70a04bfd3a2d9028c0518dce481c0fffb7c6210fce4eac688251389af20fc9c3`),
  and `reshade-shaders/{Shaders,Textures}` created; `status` showed both managed files
  intact and all three dirs managed/present; a repeated install reported `result: no
  changes` with no extra history; `uninstall` removed both files and the three empty
  dirs (`directories_removed` deepest-first); a second uninstall reported not installed
  with no changes; `status` returned installed/clean. Verified the game dir had none of
  those paths afterward, default state file remained absent, and removed the temporary
  verification directory. This verifies file/state reversibility only — **not** an
  in-game Proton launch (still on R2's verification list).
- **Auto-download live verification (2026-12-25)** `[verified on host]`: built
  `target/debug/ams2-tools`, ran `reshade install` **without `--payload`** against the
  real host AMS2 install with an isolated temporary `XDG_STATE_HOME`. The CLI printed
  the download notice (ReShade 6.9.1 URL, BSD-3-Clause-style license, pinned SHA-256),
  fetched `ReShade_Setup_6.9.1.exe` over HTTPS and verified its SHA-256; `status` showed
  `payload_source: https://reshade.me/downloads/ReShade_Setup_6.9.1.exe#ReShade64.dll`,
  managed `dxgi.dll` (SHA-256 `6a8c5eef0e68edc7cbc97d5bb215a765345bf02d945d2fd16d7807f77cc4a5a5`)
  and `ReShade.ini` intact, plus the three shader dirs; `uninstall` removed them all and
  a follow-up `status` showed installed/no unmanaged paths; the game dir was clean and
  the temp verification directory removed. The default
  `~/.local/state/ams2-tools/state.json` remained absent. (Still not tested: launching
  AMS2 under Proton with ReShade; explicit `--payload` no-network behavior is covered
  structurally + by unit tests, not by packet capture.)
- **GUI startup smoke (2026-12-25)** `[verified on host]`: built
  `target/debug/ams2-tools-gui` and launched it under `gtk4-broadwayd` with
  `GDK_BACKEND=broadway`, using the real host AMS2 install and default state path
  read-only. The process stayed alive until the timeout (`exit 124`) with no
  panic/Rust error (only portal/Broadway/GLib debug output from the headless session).
  This verifies startup session/status load and window creation only; **no interactive
  click-through or mutating GUI flow** was performed. Install/uninstall behavior is
  core-tested and CLI live-verified above; GUI header/activity/preset/summary logic has
  8 headless unit tests.
- **GTK/libadwaita activity-widget facts (2026-12-25):** `[verified against the host
  libadwaita 1.10 GIR/docs]` `AdwOverlaySplitView` with `collapsed = true` presents its
  sidebar as an overlay above the content, and `collapsed = false` pushes the content
  aside side-by-side (the GNOME Calendar/Files utility-pane morph); `show-sidebar`
  controls visibility; `sidebar-position = START` puts it on the left. `[verified in
  code/tests]` GTK4's `GtkProgressBar::pulse()` supplies indeterminate activity without
  custom CSS, while a small `GtkDrawingArea` draw function supplies the circular
  blue-pie download fill. `[verified against the host GIR + gtk4-rs 0.9.2]`
  `AdwBreakpoint` (`condition` string like `max-width: 700sp`, parsed via
  `BreakpointCondition::parse`) attaches to an `AdwApplicationWindow` with
  `add_breakpoint` — which in the gtk4-rs bindings takes the `Breakpoint` **by value**,
  not by reference — and `Breakpoint::add_setter(&object, "property", Some(&Value))`
  sets/restores the property while the breakpoint is active. The inner sidebar
  `AdwHeaderBar` needs its start/end title buttons disabled defensively; the GUI
  disables them and the breakpoint keeps one shared title-bar row (main header bar
  becomes the split view content's top bar).
- **GTK 4.24 `GtkSpinner` is self-contained; `adw-gtk3` theme could not blank it**
  `[verified against GTK 4.24 source + host files 2027-01-01; owner report 2026-12-26
  unexplained by rendering]`. GTK 4.24's `GtkSpinner` embeds an SVG paintable
  (`/org/gtk/libgtk/icons/process-working.gpa`, `sand-watch.svg` under reduced motion)
  and animates it on the frame clock — themes only style it (size, color, opacity).
  The `adw-gtk3` pack installed on the host is a hybrid: it ships both `gtk-3.0` and
  `gtk-4.0` (a 431 KB `libadwaita.css` copy of libadwaita's CSS, plus
  `libadwaita-tweaks.css`), so `gtk-theme = 'adw-gtk3'` did style this GTK4 app. Its
  spinner CSS (`spinner { opacity: 0; ... }`, `spinner:checked { opacity: 1; ... }`)
  still renders while spinning, so it cannot explain a missing install-phase spinner.
  The owner disabled the theme system-wide on 2027-01-01 (it looked fake; `gtk-theme`
  is back to the default `'Adwaita'`, and GTK4 falls back to its built-in theme since
  no `/usr/share/themes/Adwaita/gtk-4.0` exists) and chose native `GtkSpinner` over a
  hand-drawn spinner. The leading explanation for the 2026-12-26 report is now that
  the install phase (checksum + extract + copy) is simply too short to perceive;
  measure phase durations before drawing further conclusions.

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

- *Agent execution (build/test/tools):* **run on the host** via `flatpak-spawn --host`
  (owner rule 2026-12-24 — nothing executed in the sandbox unless absolutely necessary;
  it adds avoidable complexity). The host has gcc/cargo and shares `$HOME`.
- *Agent research / scoping:* shared home + network suffice for essentially every
  AMS2/Steam/Proton question; prefer those paths. Use the host escape read-only where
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

LeShade's installer was read on 2026-12-24 (specifics in the ReShade section above);
AMS2CM's source was surveyed on 2026-12-24 (specifics in the AMS2CM source map above).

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
- **R2 — ReShade under Proton for AMS2:** *research largely done 2026-12-24* — AMS2 is
  DX11; file-only `dxgi.dll` proxy install into the game dir needs no Wine/registry edit
  (Wine loader + Proton-CachyOS evidence above); setup-exe parsing works without Wine;
  LeShade/D8 findings recorded. Remaining verification needs a real game launch:
  ReShade actually loads, whether Wine builtin `d3dcompiler_47.dll` suffices, which
  ReShade version to recommend (v6.9.1 is pinned for D8 auto-download but not yet
  launched in-game). D8 payload acquisition decided 2026-12-25 (pinned auto-download;
  d3dcompiler still deferred); remaining open D8 piece is only the optional Microsoft
  `d3dcompiler_47.dll` redistribution/licensing question.
- **R3 — Prefix landscape:** how to robustly locate the AMS2 prefix across Steam
  (stock/GE), Lutris, Heroic; per-distro differences.
- **R4 — Packaging survey:** AppImage vs. Flatpak vs. distro repos for our target users
  (informs decision D4).
- **R5 — Assetto Corsa Rally (ACR) ground truth** `[needs-verification]`: Steam app id /
  install layout / Proton prefix discovery; mod formats, install locations and
  activation semantics; graphics API and ReShade proxy compatibility; how auto-discovery
  should detect ACR. First multi-sim target after AMS2 (D14).
- **R6 — ReShade version catalog & trust** `[needs-verification]`: where the version
  list and metadata come from, checksum/signature verification, per-game recommended
  version policy, update-check policy; defines how D8's single pinned version is
  superseded by the ReShade Manager version picker (D15).
- **R7 — ReShade presets, shortcuts & settings** `[needs-verification]`: per-game preset
  storage/activation and import/delete semantics; shortcut storage and editability;
  complete list of safe ReShade.ini/UI settings worth exposing; what is “other ReShade
  settings” (D15).
- **R8 — Mod hub integration (Overtake.gg first)** `[needs-verification]`: API vs
  scraping, terms of service and licensing, capability matrix (search/filter/sort),
  rate limits, download URL resolution, authentication (propose no accounts in v1),
  archive verification/scanning and attribution requirements.
- **R9 — Embedded website page** `[needs-verification]`: feasibility of embedding hub
  pages (WebKitGTK dependency/licensing/Flatpak sandboxing/security) vs native metadata
  display + “Open on Website” system-browser fallback (D15).
- **R10 — Per-game mod semantics** `[needs-verification]`: AMS2 + ACR mod install
  locations, packaging formats, activate/deactivate/delete behaviour, conflict
  detection, backup/rollback and import formats; AC later (D14/D15).
