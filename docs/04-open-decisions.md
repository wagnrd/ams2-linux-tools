# 04 — Decision Log

Format per entry: **status** (open / deferred / decided / superseded), date, context,
options considered, decision + rationale. Rule I2: nothing is settled except what is
recorded here.

## D1 — Technology stack — **decided: Rust + GTK4/libadwaita** (2026-12-24)

- Context: the project needs a language/GUI/framework choice for the tools themselves.
- History: explicitly deferred by the owner on 2026-12-24 ("not a concern for now");
  decided the same day after a feasibility discussion.
- Decision: **Rust**, with the `gtk4-rs` bindings (crates `gtk4` 0.11.x, `libadwaita`
  0.9.x) for a GTK4 + libadwaita GUI, distributed **Flatpak-first** (D4).
- Rationale:
  - Memory safety eliminates whole bug classes from the risky parts of the app (archive
    extraction from untrusted mod files, path handling, subprocess orchestration) — this
    directly serves invariants P1/P2.
  - The bindings are mature and current (gtk4-rs 0.11.5 shipped Sept 2026; the official
    gtk-rs book has a libadwaita chapter) — see `03-domain-notes.md`.
  - libadwaita supplies ready-made widgets that serve our safety invariants (preferences
    window, about dialog, toasts, inline confirmations for destructive actions).
  - Flatpak (GNOME runtime) removes host GTK/libadwaita version skew from the equation.
- Constraints accepted with this decision:
  - gtk-rs crates stay on 0.x with breaking changes between minors → **pin exact versions**
    in `Cargo.toml`; the Flatpak runtime defines the GTK/libadwaita versions we target.
  - C was considered and rejected: GTK's C API is first-class, but C is unsafe-by-default
    in exactly the code paths our invariants care about.
  - Python/PySide6, Tauri, Electron, C#/Avalonia were candidates earlier; rejected against
    the Linux-native + safety goals (G1/G2).
- Revisit trigger: if the bindings prove inadequate (e.g., binding lag blocks a required
  libadwaita feature), record a superseding decision here — never switch silently.

## D2 — First tool after the baseline — **open**

- Context: owner answered "not yet to decide" (2026-12-24).
- Candidates: ReShade installer (LeShade-like) first, or mod manager (AMS2CM-like) first,
  or both in parallel as subcommands of one app.
- Depends on: research tasks R1–R3 (the mod manager's shape depends on what AMS2 mods
  actually are — "bootfiles", archives, etc.).
- Evidence gathered 2026-12-24 (**does not decide** — owner's call): R1 resolved the
  mod-install mechanics — the game natively scans `UserData/Mods/` ModFiles, so a
  Linux-native mod manager needs no Wine/registry (see `03-domain-notes.md`). The mod
  manager's hardest unknowns are now mapped; the ReShade installer's key unknown (which
  API flavor under Proton) is still open (R2).

## D3 — Repo shape — **decided: cargo workspace** (2026-12-24)

- Decision: one cargo workspace with three crates — `core` (all domain logic, zero GUI
  dependencies), `gui` (gtk4-rs + libadwaita, thin shell), `cli` (later, headless front-end).
- Rationale: the safety-critical logic (P1–P5) lives in `core` and is unit-tested against
  fake prefix fixtures without a display; frontends stay dumb and swappable; the CLI doubles
  as a scripting/CI surface. Mirrors the shape AMS2CM itself uses (Core/GUI/CLI split),
  which is evidence the shape survives contact with a real mod manager.
- Consequence: the source tree layout in `01-project-structure.md` is now binding once the
  scaffold is created.

## D4 — Distribution channels — **decided: Flatpak-first** (2026-12-24)

- Decision: **Flatpak is the primary distribution channel** (GNOME runtime provides
  GTK4/libadwaita, so host distro version skew disappears). Secondary channels (AUR,
  COPR, AppImage, distro repos) may be added later as supplements — they never replace
  the Flatpak.
- Rationale: best fit for a libadwaita app; LeShade proves Flatpak works for this class of
  tool on Linux; solves the "old distro lacks GTK4" problem without us shipping a toolkit.
- Open sub-question (feeds R2/R3): if the ReShade installer turns out to need Wine at
  runtime for some games, the Flatpak must either bundle/require Wine or document it as a
  host dependency — decide when R2 concludes.
- Constraint (2026-12-24): the shipped Flatpak manifest declares only permissions the tool
  truly needs (expect at minimum `filesystem=home` for game/prefix access; network only
  where a feature requires it, per P5) and **never relies on `flatpak-spawn --host` or any
  other host escape**. The app's sandbox permissions are product surface: minimal,
  documented, user-visible. See trap 5 in `02-invariants.md`.

## D5 — License — **decided: MIT** (2026-12-24)

- Context: baseline setup; owner chose MIT (matches both reference projects, maximally
  permissive, easiest for distro packaging).
- Consequence: invariant I4; `LICENSE` file at repo root; third-party code must be
  license-compatible.
