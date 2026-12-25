# 05 — ReShade Parity vs. LeShade (gaps & intentional omissions)

- Status: **living inventory** (created 2026-12-25; D8 auto-download rows updated 2026-12-25). Scope: what our ReShade feature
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
| Proxy/wrapper setup for non-DX11 APIs (DX8/9/10/12, OpenGL), their environment/wrapper scripts, and Vulkan implicit-layer manifests + prefix registry edits | **Intentional out of scope** | AMS2 is DX11; D7 chose a file-only `dxgi.dll` install with no Wine and no registry edits; the only network path is the D8 pinned ReShade setup download. Revisit only if a future game/API needs a superseding decision (would add prefix registry work and likely a Wine dependency, see `02-invariants.md` trap 4). |
| `d3d11.dll` alternative proxy name | **Intentional** | D7 fixes the AMS2 proxy to `dxgi.dll` (STL DX11 default + community report). Revisit if in-game testing proves `d3d11.dll` behaves better; switching requires a superseding decision. |
| Automatic ReShade download when `--payload` is omitted | **Implemented (D8 decided 2026-12-25)** | `reshade install` without `--payload` downloads pinned ReShade 6.9.1 from the documented HTTPS URL into memory, verifies the pinned setup SHA-256 before parsing/install (failure leaves game dir/state untouched), and prints URL/version/license/SHA-256 notice to stderr (P5). Explicit `--payload` skips all network access; `status`/`locate`/`uninstall` stay offline. Covered by offline unit tests with injected transport + live host verification with isolated state. |
| Automatic update checks, version picker, mirrors, or disk cache for ReShade downloads | **Deferred (D8 follow-up)** | Version is pinned in code (6.9.1) + docs; bumping requires updating version/URL/SHA-256. No background/update-check traffic, no mirror fallback, download stays in memory (no cache/temp artifact) to keep P5/P6 simple. Revisit only with a new/superseding decision. |
| Downloading/bundling Microsoft's `d3dcompiler_47.dll` | **Deferred (D8 d3dcompiler part)** | Whether the Wine/Proton builtin suffices for AMS2+ReShade is still `[needs-verification]`; Microsoft redistribution licensing is unverified. D8 auto-download covers only the ReShade setup exe; `core` accepts an optional user-supplied `--hlsl-compiler` file and manages it like any binary; never downloads or bundles it. |
| Authenticode/certificate verification and known-hash checks for local payloads | **Missing intentionally for now** | Downloaded setup is verified against the pinned setup SHA-256 (D8, 2026-12-25); local `--payload` files are still only checked for PE format/DLL flag/architecture and ZIP CRC-32/size limits (no Authenticode/X.509 machinery). Users should obtain local ReShade payloads from the documented upstream source. Revisit if local-payload pinning is requested. |
| Shader pack/preset/add-on management, ReShade.ini editing (hotkeys, preprocessor definitions, etc.), full default INI | **Missing intentionally** | `ReShade.ini` is create-only and never overwrites an existing/modified file (P1); the seed is minimal and omits `IntermediateCachePath` (oddity 10, P3). Downloading shader packs would violate P5 until a user-visible, license-documented flow is decided; editing user ReShade settings safely is a future feature. |
| Wildcard cleanup of `ReShade*.*`, `reshade*.*`, `renodx*.*`, arbitrary shader directories | **Intentional refusal** | LeShade deletes by wildcard; we remove only exact files recorded in state whose hash still matches, and only recorded empty directories (P1/P2, oddity 6). User-created presets, shaders, logs, caches and modified files are preserved and reported. |
| Automatic backup/replacement of pre-existing unmanaged `dxgi.dll` / `d3dcompiler_47.dll` | **Intentional** | An unmanaged or user-modified target conflicts with `Error::Conflict` before any write; nothing is silently overwritten or backed up behind the user's back (P1). A future explicit user-confirmed backup flow can be added if needed. |
| Lutris/Heroic prefixes, custom game directories, multi-game profiles (LeShade supports any game) | **Deferred (R3 / Phase 3+)** | Phase 2 targets Steam AMS2 only (`03-domain-notes.md` R3 covers other launcher/prefix layouts). The `Session`/state design is extensible to more games later, but no multi-game UI/CLI exists yet. |
| Game-update detection, version tracking, automatic repair/notifications | **Deferred** | Steam updates can clobber injected files (trap 1). Re-running `reshade install` repairs missing managed files and status reports missing/modified health, but there is no game-version watcher or update notification yet. |
| Backup copies of the previously managed ReShade binary bytes | **Not needed for P1 safety** | Only our own unmodified managed files are upgraded (hash checked); state history records before/after SHA-256 hashes and the old payload can be re-obtained. Full binary rollback backups may be added later if user demand requires offline downgrade. |
| GUI and Flatpak packaging | **Planned later (Phase 3/4, D4/D9)** | CLI is the first landed frontend; `gui/` remains a placeholder until GTK4/libadwaita development and frontend work starts. GUI will call the same `core::Session` API and add no domain logic. |

See `01-project-structure.md` for module/CLI layout and `04-open-decisions.md` D7/D8/D9
for the binding decisions behind each row.
