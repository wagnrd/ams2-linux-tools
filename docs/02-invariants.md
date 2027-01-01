# 02 — Invariants & Oddities

Things that are true about this project but **not strictly apparent from code and tests**.
The harness invariants bind the process; the product invariants bind all code (existing
and future). Violating an invariant is a bug, even if tests pass.

## Harness invariants (bind the process, apply now)

- **I1 — Docs lag is a bug.** Any change to structure, modules, invariants, decisions, or
  scope updates the corresponding doc in the same commit (full rules in `../AGENTS.md`).
- **I2 — No silent decisions.** Technology/architecture/scope questions are settled only
  by recording a decision in `04-open-decisions.md`. Deferrals are recorded too.
- **I3 — Facts are tagged.** Domain knowledge in `03-domain-notes.md` carries
  `[verified]` / `[assumed]` / `[needs-verification]`. Assumptions never masquerade as facts.
- **I4 — MIT license** unless a superseding decision is recorded. Third-party code with
  incompatible licensing is not added.
- **I5 — The index is honest.** `docs/README.md` (and the map in `../AGENTS.md`) list
  every doc file that exists.

## Product safety invariants (bind all future code)

- **P1 — User data is sacred.** Never delete or overwrite user files (saves, settings,
  installed mods, shader caches) without a backup or explicit, informed confirmation.
  Mutating operations produce a log entry sufficient to reconstruct the previous state.
- **P2 — The game belongs to the user and Steam.** Tools must never leave AMS2
  unlaunchable. Prefer additive changes into game directories; every change to the game
  directory is recorded so it can be undone (e.g., ReShade uninstall must restore the
  original state).
- **P3 — Derive paths, never hardcode.** All game/prefix/document locations are resolved
  from the actual environment (Steam library, compatibility tool, prefix layout). Assume
  Proton, Proton-GE, Wine-GE, and Lutris-managed prefixes coexist and differ.
- **P4 — Idempotent operations.** Install/uninstall/repair actions are safe to re-run;
  re-running must not duplicate state or corrupt anything.
- **P5 — No surprise network access.** Downloads happen only as a user-visible action,
  and every remote source is documented (URL, license of fetched content).
- **P6 — Every mutating feature ships with its inverse.** Before a feature that changes
  a game directory, prefix, or state is tested (especially against a real AMS2
  install), its inverse operation must exist and be tested so the change can be
  reversed and test side effects cleaned up as far as safely possible. Frontends
  (CLI/GUI) never mutate directly; they call `core`, so inverse safety is implemented
  and tested once in `core`. First instance: ReShade install ↔ uninstall
  (`core/src/reshade/install.rs` + `core/src/session.rs` tests, live-verified
  2026-12-25); future mod install ↔ uninstall/restore follows the same rule (D9).

Where P1–P6 are enforced today (2026-12-25): `core/src/game.rs` + `steam.rs` (P3 runtime
path derivation), `core/src/state.rs` (P1/P2/P4 audit state, safe paths, atomic save),
`core/src/reshade/install.rs` (P1/P2/P4/P6 plan-then-apply, inverse uninstall, conflict
rules, rollback), `core/src/reshade/download.rs` (pinned ReShade 6.9.1 HTTPS download
with SHA-256 verification; the only network path — P5, D8, oddity 12),
`core/src/reshade/payload.rs` (payload validation from paths or in-memory downloaded
bytes; explicit local payloads never reach the download module),
`core/src/reshade/status.rs` (read-only health/unmanaged-target reporting),
`core/src/session.rs` (the only frontend-facing facade: `install_reshade` for explicit
local payloads, `install_reshade_downloaded` for the D8 download path, and
`InstallProgress` callbacks for D12, D9). CLI/GUI are independent thin wrappers;
`cli/src/*` contains argument parsing and presentation only, `gui/src/app.rs` owns
widgets/dialogs/background & progress marshalling and `gui/src/model.rs` pure
presentation formatting/normalization/activity state (D9/D11/D12) — no mutation logic.
Details in `01-project-structure.md` ("Core module map", "GUI") and
D7/D8/D9/D10/D11/D12.

## Known traps / oddities (discovered so far)

These are recorded as `[needs-verification]` until proven — see `03-domain-notes.md`:

1. **Game updates silently clobber mods.** Steam/Proton updates replace game-directory
   files; a mod manager must detect game-version changes and re-apply or warn. (Not yet
   verified how AMS2's own updater interacts with manually installed files.)
2. **ReShade proxy DLLs vs. DXVK/Wine DLL overrides.** `[verified 2026-12-24 for loader
   behavior; in-game launch still needs verification]` Under modern Wine/Proton, an
   app-local native `dxgi.dll` / `d3dcompiler_47.dll` placed in the game directory wins
   over Wine's builtin without any registry edit: Wine's load-order heuristics return
   `LOAD_NATIVE_BUILTIN` for a DLL lacking a recognized version/vendor resource, and
   Proton-CachyOS additionally sets `WINEDLLOVERRIDES` per launch (`dxgi=n`, `d3d11=n`,
   `d3d12=n`, `d3d10core=n`, `d3d9=n`, …). LeShade's Wine/registry requirement exists for
   other wrappers (D3D8/Vulkan-layer setup), not for a DX11 `dxgi.dll` proxy. We install
   file-only (no registry edits, no Wine); see `03-domain-notes.md` for source evidence
   and remaining R2 verification items (actual in-game launch, ReShade version).
3. **Prefix location varies by launcher.** Steam Proton prefixes live under
   `compatdata/<appid>`; Lutris/Heroic keep their own prefixes. Path assumptions that
   hold for one break for the others (invariant P3 exists because of this).
4. **LeShade requires Wine installed even on a "Linux-native" tool** — it shells out to
   Wine for registry edits (needed for its wider API support / Vulkan layer). Our AMS2
   DX11 ReShade path deliberately avoids Wine and registry edits entirely (D7); if a
   future feature needs prefix registry access, that dependency must be a documented,
   checked-for requirement, not an implicit crash.
5. **The dev agent runs inside a Flatpak sandbox — and so will the shipped app.** `[verified
   2026-12-24]` OpenCode's sandbox (`ai.opencode.opencode`) shares `$HOME` read/write and
   allows network, so research can observe the real Steam/AMS2 install directly;
   `flatpak-spawn --host` can additionally escape to the host (details in
   `03-domain-notes.md`, "Dev environment"). Two rules follow:
   - *Execution:* run builds/tests/tool commands on the host via `flatpak-spawn --host`,
     not in the sandbox unless absolutely necessary (owner rule 2026-12-24 — the sandbox
     lacks a C toolchain and maintaining two execution environments adds complexity).
   - *Research:* prefer the shared-home paths; use the host escape read-only where
     possible.
   - *Shipped product:* ams2-tools code must **never depend on any host escape**. The
     sandbox permissions the product's manifest declares (expect at minimum
     `filesystem=home` for game/prefix access; `--share=network` is required for D8
     auto-download and must be documented as such) are user-facing product surface:
     minimal, documented, and treated with the same care as any requirement (network per
     P5). The sandbox will confine the shipped tool exactly as it confines the agent.
6. **Modified or unmanaged files are left alone, never overwritten** `[verified in code +
   tests 2026-12-24]`. ReShade install (`reshade/install.rs`):
   - Existing `dxgi.dll` / `d3dcompiler_47.dll` not recorded in state → `Error::Conflict`
     before any write; nothing in the game dir or state file changes.
   - A managed file whose current SHA-256 no longer matches the recorded hash (user
     modification) → reinstall fails with `Error::Conflict` (does not clobber).
   - `ReShade.ini` is create-only. If any `ReShade.ini` already exists (user's own or a
     modified seed), it is left untouched, reported `SkippedExisting`, and never claimed
     by state.
   - Symlinks or non-regular files at target paths/dirs are rejected (`Error::Conflict`);
     we never follow or delete them.
   - Uninstall removes a managed file only if its hash still matches the install-time
     hash. Modified files stay on disk (`KeptModified`) and are dropped from state.
   - Only directories we recorded creating are removed, deepest-first and only if empty;
     user-created shader directories and non-empty directories stay (`directories_kept`).
   - Reinstalling with the same payload is a no-op (no new history entry); a second
     uninstall without a record is a no-op. Reinstalling without an HLSL payload carries
     over a previously managed unmodified `d3dcompiler_47.dll`; if that file vanished
     it is simply dropped from state.
7. **Corrupt/unsupported state refuses mutation** `[verified in code + tests 2026-12-24]`.
   `StateStore::open` returns `Error::State` on malformed JSON, missing required fields,
   state schema version other than 1, or unsafe relative paths (`..`, absolute paths,
   backslashes, empty components). Callers must surface the error and must not mutate
   the game directory. State lives at `$XDG_STATE_HOME/ams2-tools/state.json` only when
   `XDG_STATE_HOME` is absolute; otherwise `$HOME/.local/state/ams2-tools/state.json`
   (P3).
8. **Plan-then-apply, atomic writes, rollback, audit trail** `[verified in code + tests
   2026-12-24]`. Both install and uninstall validate all paths and conflicts before the
   first mutation. New files use `create_new` (no overwrite race); replacements and
   `state.json` use temp-file + sync + rename; state saves only after game-dir mutations.
   If an apply step or the state save fails, files/directories touched in this run are
   restored (or removed if newly created), in-memory `StateStore` is rolled back, and
   the error is returned. Successful operations append a history entry with the action,
   timestamp, relative paths, and before/after SHA-256 hashes.
9. **ReShade payloads are self-extracting ZIPs with signatures** `[verified 2026-12-24
   against ReShade 6.9.1]`. `ReShade_Setup_<version>.exe` is a PE (`.NET`) executable that
   is also a ZIP: a PE stub is prepended to the ZIP payload (central-directory and
   local-header offsets are relative to the ZIP start, not the file), and an Authenticode
   signature blob is appended after the EOCD record. `archive.rs` re-anchors offsets and
   accepts a trailing overlay only when the EOCD points at a plausible central
   directory; extraction is a single named entry read into memory (no path traversal
   possible), with size limits, CRC-32 verification, and no Wine needed. Supported ZIP
   features: stored + deflate, single-disk, non-ZIP64; other inputs are rejected loudly.
10. **ReShade.ini deliberately omits `IntermediateCachePath`** `[verified in ReShade
    runtime source]`. ReShade falls back to a temp directory when the key is absent or
    unresolvable; hardcoding `C:\users\steamuser\...` would violate P3 across prefixes.
    The seed uses CRLF line endings and relative `EffectSearchPaths`,
    `TextureSearchPaths`, `PresetPath` under `[GENERAL]`; ReShade resolves them relative
    to the game directory. Core only creates the seed when no INI exists (oddity 6).
11. **Frontends are independent thin wrappers; `core` owns every behavior** `[verified
    2026-12-25]`. `cli/` and `gui/` depend directly on `core` (not on each other);
    `core::Session` (`session.rs`) wraps discovery, state, status and install/uninstall,
    and `core::reshade::status` computes health/occupancy in `core`. CLI modules
    (`args.rs`, `render.rs`) only parse arguments, format structured results and choose
    exit codes (runtime error 1, usage error 2). GUI modules (`app.rs`, `model.rs`) only
    build widgets/dialogs, format `core` data, show the P5 notice, pick local files and
    run `Session` calls on a blocking worker (`gio::spawn_blocking` + main-context
    continuation) so the UI stays responsive. Never add path derivation, payload
    validation, conflict rules or state mutation to a frontend — they belong in `core`
    and must be tested there (P1–P6, D9/D11). `status()` is strictly read-only and finds
    records with the same candidate-key logic as uninstall (`candidate_game_root_keys`),
    so canonical and non-canonical caller paths agree. Frontend coverage follows D10:
    the GUI exposes **all** user-facing functionality, the CLI exposes the basic headless
    operations (locate/status/check/install/uninstall) and documents GUI-only features
    (fine editing, multi-step workflows) instead of silently omitting them; anything too
    complex for the CLI is flagged to the owner.
12. **Auto-download is pinned, verified, and only on explicit no-payload install**
    `[verified in code/tests + live 2026-12-25]`. `reshade install` without `--payload`
    downloads exactly ReShade 6.9.1 from the pinned HTTPS URL in
    `core/src/reshade/download.rs` into memory, accepting only HTTP 200, HTTPS
    (including redirects), bounded timeouts/redirects, a 64 MiB cap, and bytes whose
    SHA-256 matches the pinned setup hash; any failure returns `Error::Download` before
    payload parsing, game-dir mutation, or state save. An explicit `--payload` (even an
    invalid path) never calls the download module, and `locate`/`status`/`uninstall`
    make no network calls. Both frontends surface the notice before a download (CLI
    stderr, GUI confirmation dialog with `RESHADE_*` constants, D11); the GUI only calls
    `Session::install_reshade_downloaded` after the user confirms. State records
    `payload_source = URL#ReShade64.dll`. No disk cache is written. Live-verified
    2026-12-25 against upstream with isolated `XDG_STATE_HOME` (CLI; downloaded
    `ReShade64.dll` SHA-256 matched, install → status → uninstall left game dir clean).
13. **GUI installed-version label uses the pinned version, not a per-install version**
    `[verified in code/docs 2026-12-25]`. State schema v1 records `payload_source` and
    `payload_sha256` but no payload version. The GUI's green header therefore shows
    `Installed version <RESHADE_VERSION>` using `core`'s pinned 6.9.1 constant
    (D8/D11). This is accurate for the automatic pinned download; a locally supplied
    ReShade payload of a different version would still display 6.9.1 until state/core
    records payload version. Status/details dialogs show the recorded source/hash for
    truth. Revisit with real version tracking in core/state (tracked in
    `05-reshade-parity.md`).
14. **Activity progress is UI state only; domain truth still comes from `core`**
    `[verified in code/tests 2026-12-25]`. The GUI header button and per-row
    indicators are derived from `gui/src/model.rs::ActivityList`, never from a
    second source of domain truth. Overall progress aggregates only *active* tasks with
    a known total; installs/uninstalls without measurable progress produce a loading
    spinner, and an empty/finished set produces the idle down arrow. Worker progress
    events are marshalled through `std::sync::mpsc` + a 50 ms `glib` timeout; events for
    already completed/failed tasks are dropped so final state cannot regress. The busy
    ReShade Install button is insensitive and labeled `Installing`; menu actions stay
    disabled (D12). Progress callbacks run on the caller's thread and add no dependencies
    or background threads in `core`.
15. **Every widget callback capturing `Weak<Ui>` depends on a strong home for the UI**
    `[verified in code 2026-12-25 — this caused the dead Install button]`. `build_ui`
    keeps the app's `Rc<Ui>` alive in the thread-local `LIVE_UI` registry so the
    `Weak<Ui>` captures inside closures upgrade successfully; without it, the only strong
    reference was dropped when `on_activate` returned and every callback became a silent
    no-op (buttons appeared unresponsive with no error anywhere). Any future code that
    creates a UI outside `build_ui` (e.g. a second window) must register its strong
    reference the same way; conversely, do not "fix" dead UI by leaking strong cycles —
    the registry is the intended lifetime owner.
16. **GTK 4.24's `GtkSpinner` is self-contained; themes cannot hide it**
    `[verified against GTK 4.24 source + host files 2027-01-01]`. GTK 4.24's
    `GtkSpinner` embeds its own SVG paintable
    (`/org/gtk/libgtk/icons/process-working.gpa`, or `sand-watch.svg` under reduced
    motion) and animates it on the frame clock; themes only style it (size, color,
    opacity). The community `adw-gtk3` pack is a hybrid (ships both `gtk-3.0` and
    `gtk-4.0`), so it did style this GTK4 app, but its
    `spinner { opacity: 0 }` / `spinner:checked { opacity: 1 }` rules still render
    while spinning — it could not have blanked the spinner. The owner disabled the
    theme system-wide on 2027-01-01 (it looked fake) and rejected a hand-drawn
    spinner; the GUI uses native `GtkSpinner` (the interim `ArcSpinner` from commit
    4b43fcd was reverted). If the spinner still looks missing during install, suspect
    the install phase being too short to perceive — measure phase duration before
    blaming rendering.
