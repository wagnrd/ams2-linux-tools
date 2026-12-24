# ams2-tools

Tools for **Automobilista 2 on Linux** — planned: a ReShade installer and a mod manager,
in the spirit of [AMS2CM](https://github.com/OpenSimTools/AMS2CM) and
[LeShade](https://github.com/Ishidawg/LeShade).

**Status: foundation phase.** No application code yet. The technology stack is decided
(Rust + GTK4/libadwaita via gtk4-rs, Flatpak-first — see `docs/04-open-decisions.md`);
the cargo workspace scaffold and research tasks R1–R4 are next.

## Start here

1. [`AGENTS.md`](AGENTS.md) — rules for coding agents (and the documentation discipline
   everyone follows).
2. [`docs/README.md`](docs/README.md) — documentation index and reading order.

## Layout

```
AGENTS.md   # agent rules + docs map
docs/       # project memory: vision, structure, invariants, domain notes, decisions
LICENSE     # MIT
```

## License

MIT — see [LICENSE](LICENSE).