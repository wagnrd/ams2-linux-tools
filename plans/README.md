# plans/ — implementation plans

This folder holds **detailed implementation plans** written before a change is made. A plan
is a self-contained brief: it must let a future session (human or agent) implement the change
without any conversation context. Plans are numbered `NN-<topic>.md` and are indexed below.

## Rules

- A plan is written **before** the implementation it describes and states its status
  (`planned` / `in progress` / `done`). When the implementation lands, mark the plan `done`
  in the same commit and update the living docs (`docs/01-project-structure.md`,
  `docs/04-open-decisions.md`, `docs/06-multisim-ui-plan.md`, `design/README.md`) per the
  documentation discipline in `../AGENTS.md`.
- Plans record **decisions** (owner answers, scope guardrails) — but the canonical decision
  log stays `docs/04-open-decisions.md`. When a plan settles a decision, add the matching
  entry there in the same commit (rule I2/I5: no silent decisions, keep indexes honest).
- Plans do not replace the docs; they are the work brief. Facts about the domain still live
  in `docs/03-domain-notes.md`, structure in `docs/01-project-structure.md`.

## Index

| Plan | Topic | Status |
| --- | --- | --- |
| [`01-multisim-ui-shell-redesign.md`](01-multisim-ui-shell-redesign.md) | Redesign the GTK4/libadwaita GUI shell to the multi-sim mockup (layout/navigation only): navigation sidebar, game switcher, four sections, activity panel to the right, Game info page | planned (2027-01-01) |
