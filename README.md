# ams2-tools

Tools for **Automobilista 2 on Linux**: a ReShade installer plus a mod-manager-style
GUI, in the spirit of [AMS2CM](https://github.com/OpenSimTools/AMS2CM) and
[LeShade](https://github.com/Ishidawg/LeShade).

**Status: Phase 2 core + CLI + GUI with activity sidebar landed, including pinned
ReShade auto-download (2026-12-25).** `core` implements the ReShade installer end to
end — Steam/AMS2 discovery, pinned checksum-verified ReShade 6.9.1 download when no
local payload is given, ReShade setup-exe payload extraction (no Wine), versioned state,
transactional install/uninstall, status inspection, the `Session` facade, and
download/install progress callbacks (69 unit tests). `cli/` provides the headless
`ams2-tools` binary over `core` (12 unit tests). `gui/` is a GTK4/libadwaita
mod-manager-style shell over `core::Session` (8 unit tests): startup ReShade status,
install/uninstall/local-payload flows, details, placeholder preset rows with radio
selection, and a GNOME-style activity sidebar with a header progress button and
per-download/install progress cards. Real ReShade preset/shader management and the full
mod manager still follow in Phase 3. The technology stack is decided (Rust +
GTK4/libadwaita via gtk4-rs, Flatpak-first — decisions D1–D12 in
`docs/04-open-decisions.md`); research tasks R1/R2 are largely answered, with real
in-game ReShade verification still pending — see `docs/03-domain-notes.md`. Remaining
ReShade gaps vs. LeShade are tracked in `docs/05-reshade-parity.md`. Frontend policy
(D10): the GUI exposes all current functionality; the CLI covers the basic headless
operations (install/uninstall/status/locate), while fine editing and multi-step
workflows are GUI-only.

## Start here

1. [`AGENTS.md`](AGENTS.md) — rules for coding agents (and the documentation discipline
   everyone follows).
2. [`docs/README.md`](docs/README.md) — documentation index and reading order.

## CLI

The CLI is a thin headless wrapper over `core`; all network/validation/install logic
lives in `core`:

```sh
# From the workspace (binary name is `ams2-tools`)
cargo run -p ams2-tools-cli -- locate
cargo run -p ams2-tools-cli -- reshade status

# No --payload: downloads pinned ReShade 6.9.1 over HTTPS, verifies SHA-256, installs
cargo run -p ams2-tools-cli -- reshade install [--hlsl-compiler /path/to/d3dcompiler_47.dll]

# Explicit --payload: local setup .exe or DLL; never touches the network
cargo run -p ams2-tools-cli -- reshade install \
    --payload /path/to/ReShade_Setup_6.9.1.exe \
    [--hlsl-compiler /path/to/d3dcompiler_47.dll]

cargo run -p ams2-tools-cli -- reshade uninstall
```

- `locate`: game root, executable/architecture, Steam/library roots, Proton prefix and
  state-file path.
- `reshade status`: recorded installation, payload hash/source, managed-file health
  (`intact`/`modified`/`missing`/`not_regular_file`), shader dirs, unmanaged target
  paths.
- `reshade install`: validates and installs/updates ReShade; re-running with the same
  payload is an idempotent no-op; conflicts fail before any write. Without `--payload`
  it downloads pinned ReShade 6.9.1 from
  `https://reshade.me/downloads/ReShade_Setup_6.9.1.exe` (BSD-3-Clause-style license),
  verifies the setup SHA-256, and records `payload_source` as that URL + `#ReShade64.dll`;
  the CLI prints URL/version/license/checksum to stderr before downloading. With
  `--payload`, downloading is skipped entirely. `--hlsl-compiler` is always a local
  user-supplied file (never downloaded).
- `reshade uninstall`: inverse of install; removes only intact managed files and empty
  managed dirs, preserves modified/user files, and is an idempotent no-op when not
  installed.
- Exit codes: `0` success, `1` runtime/core error, `2` usage error. `--help` (and
  per-command `--help`) and `--version` are available.

## GUI

```sh
cargo run -p ams2-tools-gui
```

The GTK4/libadwaita app is a thin shell over `core::Session` (it inherits all
validation/conflict/state behavior from `core`):

- The **ReShade** section sits at the top, styled for mod management. On startup it
  checks status: if ReShade is absent it shows a red warning next to the section header
  and an **Install** button; if installed the button disappears and green text shows
  `Installed version 6.9.1`.
- **Install** downloads the pinned ReShade setup (after a confirmation dialog showing
  the URL/version/license/SHA-256 notice required by P5). The main menu also offers
  `Download and Install ReShade…` (re-run/repair), `Install ReShade from File…` (local
  setup `.exe` or ReShade DLL + optional `d3dcompiler_47.dll`; never downloads),
  `Uninstall ReShade…` (confirmation; preserves modified/user files), `Game & Status
  Details` (discovery + full status), `Refresh Status`, and `About AMS2 Tools`. Install
  and uninstall run off the UI thread and report structured outcomes/errors.
- Three **placeholder preset rows** (`Cinematic.ini`, `Natural.ini`, `Vibrant.ini`) are
  shown with mutually exclusive radio buttons and an `Active` badge until preset
  add/remove/edit lands in `core`; selection is presentation-only and touches no files.
- Build requirements: Rust 1.92+ (workspace MSRV set by `gtk4` 0.11.5) and GTK4 >= 4.10
  + libadwaita >= 1.5 development packages (`pkg-config`). The current host has them
  installed (`gtk4-devel` 4.24.2, `libadwaita-devel` 1.10.0, 2026-12-25), so a plain
  `cargo run -p ams2-tools-gui` works there with no extra env vars; other machines need
  the equivalent dev packages — see `docs/03-domain-notes.md` ("Dev environment").
- Current limitation: the green installed-version label uses `core`'s pinned
  `RESHADE_VERSION` because state schema v1 does not record a payload version (correct
  for the automatic pinned download; see `docs/02-invariants.md` oddity 13).

## Layout

```
AGENTS.md       # agent rules + docs map
Cargo.toml      # cargo workspace root (core, cli, gui)
core/           # crate: all domain logic (zero GUI deps) — P1–P6 live + tested here
cli/            # crate: headless `ams2-tools` CLI over core::Session
gui/            # crate: GTK4/libadwaita mod-manager-style GUI over core::Session
docs/           # project memory: vision, structure, invariants, domain notes, decisions, parity
design/         # UI wireframe mockups (proposals only, not shipped UI)
plans/          # detailed implementation plans (numbered work briefs)
LICENSE         # MIT
```

## License

MIT — see [LICENSE](LICENSE).
