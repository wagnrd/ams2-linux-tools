# 04 — Decision Log

Format per entry: **status** (open / deferred / decided / superseded), date, context,
options considered, decision + rationale. Rule I2: nothing is settled except what is
recorded here.

## D1 — Technology stack — **deferred** (2026-12-24)

- Context: the project needs a language/GUI/framework choice for the tools themselves.
- Owner direction (2026-12-24): *"The tech stack is not a concern for now. I don't want to
  settle on technologies just yet."* — explicitly deferred until the harness and docs are
  in place and Phase 1 research is done.
- Candidates on the table (do not treat as commitments):
  - Python + PySide6 (LeShade's proven pattern for exactly this problem on Linux)
  - Tauri (Rust + web UI)
  - Electron (web UI, heavy)
  - C# + Avalonia (cross-platform .NET; AMS2CM is C#/.NET but Windows-oriented)
- Decision criteria when revisiting: Linux packaging story (D4), Wine/Proton plumbing
  ergonomics, contributor pool, single-repo multi-tool layout (D3).

## D2 — First tool after the baseline — **open**

- Context: owner answered "not yet to decide" (2026-12-24).
- Candidates: ReShade installer (LeShade-like) first, or mod manager (AMS2CM-like) first,
  or both in parallel as subcommands of one app.
- Depends on: D1, D3, and research tasks R1–R3.

## D3 — Repo shape: one app with subcommands vs. multiple packages — **open**

- Context: vision says "one repository hosting multiple tools sharing a core" (G3); the
  exact module/package boundary is unsettled and depends on D1.
- Must be resolved before the source tree is created (see `01-project-structure.md`).

## D4 — Distribution channels — **open**

- Context: goal G4. Candidates observed in the reference projects: AppImage, Flatpak,
  AUR, Fedora COPR, Gentoo GURU (LeShade uses all of these).
- Depends on: D1, R4.

## D5 — License — **decided: MIT** (2026-12-24)

- Context: baseline setup; owner chose MIT (matches both reference projects, maximally
  permissive, easiest for distro packaging).
- Consequence: invariant I4; `LICENSE` file at repo root; third-party code must be
  license-compatible.