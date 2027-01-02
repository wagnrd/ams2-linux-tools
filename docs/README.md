# docs/ — project documentation

This folder is the project's memory. It exists so that any future prompt (human or agent)
can orient itself from scratch: what the project is, how it is laid out, what must not
break, and what is still undecided.

**The rules that govern this folder live in [`../AGENTS.md`](../AGENTS.md).** Read that
first; it defines the Documentation Discipline (update docs in the same change as code,
no silent decisions, tag domain facts, keep the index below honest).

## Index

| File | Contents | Update when… |
| --- | --- | --- |
| [`00-vision.md`](00-vision.md) | Problem, vision, goals, non-goals, commitments, roadmap, reference projects | scope, goals, or audience changes |
| [`01-project-structure.md`](01-project-structure.md) | Current repo layout, planned layout, naming conventions | structure or modules change |
| [`02-invariants.md`](02-invariants.md) | Harness invariants (I1–I5), product safety invariants (P1–P6), known traps | a new invariant or oddity is discovered |
| [`03-domain-notes.md`](03-domain-notes.md) | AMS2 / Steam / Proton / Wine / ReShade facts (tagged), reference-implementation notes, research backlog | a domain fact is learned or an assumption is confirmed/refuted |
| [`04-open-decisions.md`](04-open-decisions.md) | Decision log: decided, deferred, and open questions | any decision is made or deferred |
| [`05-reshade-parity.md`](05-reshade-parity.md) | Remaining ReShade features/gaps vs. LeShade, with reasons for intentional omissions | a gap is closed, added, or its status/reason changes |
| [`06-multisim-ui-plan.md`](06-multisim-ui-plan.md) | Multi-sim scope, multi-section UI plan (ReShade Manager / Mod Manager / Mod Browser / Game info), scaling model, open questions (D14/D15) | the multi-sim design/plan advances or an open question is settled |
| [`../design/README.md`](../design/README.md) | UI wireframe mockups (`design/` folder): workflow, formats, current proposals (D13) | a mockup is added, implemented, or superseded |
| [`../plans/README.md`](../plans/README.md) | Detailed implementation plans (`plans/` folder): numbered work briefs written before a change (e.g. `01-multisim-ui-shell-redesign.md`, D16) | a plan is added, implemented, or superseded |

## Reading order for a fresh prompt

1. `../AGENTS.md` — the rules of engagement.
2. `00-vision.md` — what we are building and why.
3. `04-open-decisions.md` — what is settled and what is not (never re-litigate a decided
   item without recording a superseding decision).
4. `02-invariants.md` — what must never break.
5. `03-domain-notes.md` — what we believe about the domain, and what we still need to verify.
6. `01-project-structure.md` — where things live.
7. `05-reshade-parity.md` — what the ReShade feature covers vs. LeShade and why gaps exist.
8. `06-multisim-ui-plan.md` — multi-sim scope, multi-section UI plan (… + Game info), open questions (D14/D15).
