# ams2-tools

Tools for **Automobilista 2 on Linux** — planned: a ReShade installer and a mod manager,
in the spirit of [AMS2CM](https://github.com/OpenSimTools/AMS2CM) and
[LeShade](https://github.com/Ishidawg/LeShade).

**Status: Phase 2 core landed (2026-12-24).** `core` implements the ReShade installer
end to end — Steam/AMS2 discovery, ReShade setup-exe payload extraction (no Wine),
versioned state, transactional install/uninstall with safety tests (54 unit tests pass).
`gui/` is still a placeholder; the mod manager and GUI follow in Phase 3. The technology
stack is decided (Rust + GTK4/libadwaita via gtk4-rs, Flatpak-first — decisions D1–D8
in `docs/04-open-decisions.md`); research tasks R1/R2 are largely answered, with
real in-game ReShade verification still pending — see `docs/03-domain-notes.md`.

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
