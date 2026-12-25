# ams2-tools

Tools for **Automobilista 2 on Linux** — planned: a ReShade installer and a mod manager,
in the spirit of [AMS2CM](https://github.com/OpenSimTools/AMS2CM) and
[LeShade](https://github.com/Ishidawg/LeShade).

**Status: Phase 2 core + CLI landed, including pinned ReShade auto-download
(2026-12-25).** `core` implements the ReShade installer end to end — Steam/AMS2
discovery, pinned checksum-verified ReShade 6.9.1 download when no local payload is
given, ReShade setup-exe payload extraction (no Wine), versioned state, transactional
install/uninstall, status inspection, and the `Session` facade (67 unit tests). `cli/`
provides the headless `ams2-tools` binary over `core` (12 unit tests). `gui/` is still a
placeholder; the mod manager and GUI follow in Phase 3. The technology stack is decided
(Rust + GTK4/libadwaita via gtk4-rs, Flatpak-first — decisions D1–D10 in
`docs/04-open-decisions.md`); research tasks R1/R2 are largely answered, with real
in-game ReShade verification still pending — see `docs/03-domain-notes.md`. Remaining
ReShade gaps vs. LeShade are tracked in `docs/05-reshade-parity.md`. Frontend policy
(D10): the GUI will expose all functionality; the CLI covers the basic headless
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

## Layout

```
AGENTS.md       # agent rules + docs map
Cargo.toml      # cargo workspace root (core, cli, gui)
core/           # crate: all domain logic (zero GUI deps) — P1–P6 live + tested here
cli/            # crate: headless `ams2-tools` CLI over core::Session
gui/            # crate: GTK4/libadwaita frontend (stub for now)
docs/           # project memory: vision, structure, invariants, domain notes, decisions, parity
LICENSE         # MIT
```

## License

MIT — see [LICENSE](LICENSE).
