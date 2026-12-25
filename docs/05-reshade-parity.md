# 05 — ReShade Parity vs. LeShade (gaps & intentional omissions)

- Status: **living inventory** (created 2026-12-25). Scope: what our ReShade feature
  deliberately does not do yet compared with LeShade's installer, and why. Decisions
  are recorded in `04-open-decisions.md`; invariants in `02-invariants.md`; domain
  facts in `03-domain-notes.md`.

LeShade is a general ReShade manager for any Linux game/API; ams2-tools targets
Automobilista 2 (Direct3D 11 under Steam Proton) first. Some LeShade behaviors are
**intentionally omitted** because they conflict with our safety model or are
unnecessary for AMS2; others are **deferred** until a decision or verification unblocks
them. Revisit a row only by recording a new/superseding decision (I2), not by silently
changing the code.

| Missing feature / difference | Status | Reason / owner / revisit trigger |
| --- | --- | --- |
| Proxy/wrapper setup for non-DX11 APIs (DX8/9/10/12, OpenGL), their environment/wrapper scripts, and Vulkan implicit-layer manifests + prefix registry edits | **Intentional out of scope** | AMS2 is DX11; D7 chose a file-only `dxgi.dll` install with no Wine, no registry edits, and no network in `core`. Revisit only if a future game/API needs a superseding decision (would add prefix registry work and likely a Wine dependency, see `02-invariants.md` trap 4). |
| `d3d11.dll` alternative proxy name | **Intentional** | D7 fixes the AMS2 proxy to `dxgi.dll` (STL DX11 default + community report). Revisit if in-game testing proves `d3d11.dll` behaves better; switching requires a superseding decision. |
| Automatic ReShade download, update check, or version picker | **Deferred (D8)** | P5 forbids surprise network access and requires documenting URL/license; `core` stays network-free (D6/D7). CLI/GUI accept a user-supplied local setup `.exe` or DLL. Download UX and version pinning await D8. |
| Downloading/bundling Microsoft's `d3dcompiler_47.dll` | **Deferred (D8)** | Whether the Wine/Proton builtin suffices for AMS2+ReShade is still `[needs-verification]`; Microsoft redistribution licensing is unverified. `core` only accepts an optional user-supplied file and manages it like any binary; never downloads or bundles it. |
| Authenticode/certificate and known-hash verification of the ReShade payload | **Missing intentionally for now** | Current validation checks PE format/DLL flag/architecture and ZIP CRC-32/size limits; verifying Authenticode needs X.509/crypto machinery beyond D6's minimal dependency policy. Revisit together with D8 payload version pinning/known hashes. Users should obtain ReShade from the documented upstream source. |
| Shader pack/preset/add-on management, ReShade.ini editing (hotkeys, preprocessor definitions, etc.), full default INI | **Missing intentionally** | `ReShade.ini` is create-only and never overwrites an existing/modified file (P1); the seed is minimal and omits `IntermediateCachePath` (oddity 10, P3). Downloading shader packs would violate P5 until a user-visible, license-documented flow is decided; editing user ReShade settings safely is a future feature. |
| Wildcard cleanup of `ReShade*.*`, `reshade*.*`, `renodx*.*`, arbitrary shader directories | **Intentional refusal** | LeShade deletes by wildcard; we remove only exact files recorded in state whose hash still matches, and only recorded empty directories (P1/P2, oddity 6). User-created presets, shaders, logs, caches and modified files are preserved and reported. |
| Automatic backup/replacement of pre-existing unmanaged `dxgi.dll` / `d3dcompiler_47.dll` | **Intentional** | An unmanaged or user-modified target conflicts with `Error::Conflict` before any write; nothing is silently overwritten or backed up behind the user's back (P1). A future explicit user-confirmed backup flow can be added if needed. |
| Lutris/Heroic prefixes, custom game directories, multi-game profiles (LeShade supports any game) | **Deferred (R3 / Phase 3+)** | Phase 2 targets Steam AMS2 only (`03-domain-notes.md` R3 covers other launcher/prefix layouts). The `Session`/state design is extensible to more games later, but no multi-game UI/CLI exists yet. |
| Game-update detection, version tracking, automatic repair/notifications | **Deferred** | Steam updates can clobber injected files (trap 1). Re-running `reshade install` repairs missing managed files and status reports missing/modified health, but there is no game-version watcher or update notification yet. |
| Backup copies of the previously managed ReShade binary bytes | **Not needed for P1 safety** | Only our own unmodified managed files are upgraded (hash checked); state history records before/after SHA-256 hashes and the old payload can be re-obtained. Full binary rollback backups may be added later if user demand requires offline downgrade. |
| GUI and Flatpak packaging | **Planned later (Phase 3/4, D4/D9)** | CLI is the first landed frontend; `gui/` remains a placeholder until GTK4/libadwaita development and frontend work starts. GUI will call the same `core::Session` API and add no domain logic. |

See `01-project-structure.md` for module/CLI layout and `04-open-decisions.md` D7/D8/D9
for the binding decisions behind each row.
