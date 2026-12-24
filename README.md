# ams2-tools

Tools for **Automobilista 2 on Linux** — planned: a ReShade installer and a mod manager,
in the spirit of [AMS2CM](https://github.com/OpenSimTools/AMS2CM) and
[LeShade](https://github.com/Ishidawg/LeShade).

**Status: scaffold phase.** The cargo workspace (`core`/`gui`; `cli` later) exists with
stubs — no real application code yet. The technology stack is decided (Rust +
GTK4/libadwaita via gtk4-rs, Flatpak-first — see `docs/04-open-decisions.md`); research
tasks R1–R4 are underway (R1 largely answered — see `docs/03-domain-notes.md`).

## Start here

1. [`AGENTS.md`](AGENTS.md) — rules for coding agents (and the documentation discipline
   everyone follows).
2. [`docs/README.md`](docs/README.md) — documentation index and reading order.

## Layout

```
AGENTS.md       # agent rules + docs map
Cargo.toml      # cargo workspace root
core/           # crate: all domain logic (zero GUI deps) — P1–P5 live + tested here
gui/            # crate: GTK4/libadwaita frontend (stub for now)
docs/           # project memory: vision, structure, invariants, domain notes, decisions
LICENSE         # MIT
```

## License

MIT — see [LICENSE](LICENSE).
