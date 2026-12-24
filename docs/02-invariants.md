# 02 — Invariants & Oddities

Things that are true about this project but **not strictly apparent from code and tests**
(there is no code yet — these are binding commitments for when there is). Violating an
invariant is a bug, even if tests pass.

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

## Known traps / oddities (discovered so far)

These are recorded as `[needs-verification]` until proven — see `03-domain-notes.md`:

1. **Game updates silently clobber mods.** Steam/Proton updates replace game-directory
   files; a mod manager must detect game-version changes and re-apply or warn. (Not yet
   verified how AMS2's own updater interacts with manually installed files.)
2. **ReShade proxy DLLs vs. DXVK/Wine DLL overrides.** Injecting ReShade can collide with
   `WINEDLLOVERRIDES` / DXVK's own DLL handling; LeShade documents env-var requirements
   for D8/Vulkan titles. AMS2's exact interaction is unverified (research task R2).
3. **Prefix location varies by launcher.** Steam Proton prefixes live under
   `compatdata/<appid>`; Lutris/Heroic keep their own prefixes. Path assumptions that
   hold for one break for the others (invariant P3 exists because of this).
4. **LeShade requires Wine installed even on a "Linux-native" tool** — it shells out to
   Wine for registry edits. If we end up in a similar position, that dependency must be a
   documented, checked-for requirement, not an implicit crash.
5. **The dev agent runs inside a Flatpak sandbox — and so will the shipped app.** `[verified
   2026-12-24]` OpenCode's sandbox (`ai.opencode.opencode`) shares `$HOME` read/write and
   allows network, so research can observe the real Steam/AMS2 install directly;
   `flatpak-spawn --host` can additionally escape to the host (details in
   `03-domain-notes.md`, "Dev environment"). Two rules follow:
   - *Research:* prefer the shared-home paths; use the host escape only for host-side facts,
     sparingly and read-only where possible.
   - *Shipped product:* ams2-tools code must **never depend on any host escape**. The
     sandbox permissions the product's manifest declares (expect at minimum
     `filesystem=home` for game/prefix access) are user-facing product surface: minimal,
     documented, and treated with the same care as any requirement (network per P5). The
     sandbox will confine the shipped tool exactly as it confines the agent.
