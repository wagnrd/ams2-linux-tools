# design/ — UI wireframe mockups

This folder is the scratchpad for **UI layout proposals**: visual mockups of the
GTK4/libadwaita frontend's layout and placement, made *before* implementing a change
in `gui/`. The workflow was decided 2027-01-01 (decision **D13** in
`docs/04-open-decisions.md`).

## Ground rules

- Mockups are **wireframes, not the shipping UI**. Colors, spacing and fonts only
  loosely approximate libadwaita (Adwaita palette); every mockup is labeled as a mock.
- Mockups are not part of the application build and must not be wired into `gui/` or
  `core/`; they are design artifacts only.
- A layout proposal is reviewed by the owner (in the browser, see below) before it is
  implemented. Implemented layouts are documented in `docs/01-project-structure.md`
  (GUI section).

## Making and showing a mockup

- **Primary format: self-contained HTML/CSS** (`<feature>-proposal.html` for a page
  with several options, `<feature>-<option>.html` for one). Show it to the user live:
  - `tools.browser.tabs.open({ path: "design/<file>.html" })` opens the page in the
    OpenCode desktop app's browser beside the conversation;
  - `tools.browser.screenshot({ tabID })` captures it into the chat;
  - the page must render offline from its own folder — no CDNs or external assets
    (the in-app browser only serves files in the document's folder or below).
- **SVG** (`<feature>-<option>.svg`) when precise vector geometry matters; render to
  PNG on the host with `rsvg-convert -w 1800 <file>.svg -o <file>.png` and commit the
  PNG for quick viewing without a browser (also viewable via `tabs.open({ path })`).
- **Per-frame PNG renders** (`screenshots/multisim-*.png`): produced on the host from the
  mockup HTML with headless Firefox (`firefox --headless --screenshot`, 1420 px wide) plus
  ImageMagick trim/crop per frame; regenerate them after editing the mockup so the
  committed renders stay in sync (host execution rule applies).
- **AI image generation is not usable here** (provider rejected with "Invalid
  credential", tested 2027-01-01) and is a poor fit for precise layout anyway.
- Naming: `<feature>-proposal.html`, `<feature>-optionA.svg`/`.png`, etc.

## Current mockups

| File | Proposes | Status |
| --- | --- | --- |
| `multisim-app-proposal.html` | Multi-sim app shell (GNOME HIG/libadwaita) with game switcher and four sections: ReShade Manager (installed: compact one-time install row + rich-list presets; not-installed: near-empty install-only page), Mod Manager (+ detail), Mod Browser (+ detail/optional embedded page), Game info (read-only game facts); presets, mods and browser results share text-first rich-list rows | proposal (2027-01-01, D14/D15); revised 2027-01-01 after owner feedback (text-first list rows, images optional, chevron navigation, scalable version picker); plan in `docs/06-multisim-ui-plan.md`; GUI-shell implementation brief `plans/01-multisim-ui-shell-redesign.md` (D16) |
| `screenshots/multisim-01-overview-and-shell.png` … `multisim-08-game-info.png` | Per-frame PNG renders (1420 px wide) of `multisim-app-proposal.html` for quick viewing without a browser | regenerated 2027-01-01 after rich-list/version-picker, compact-install/not-installed and Game info revisions |
| `preset-manager-proposal.html` | Two layout options for the preset manager: **A** list + persistent activity sidebar (extends the current shell), **B** master/detail split view with activity in the header | superseded at app-shell level by `multisim-app-proposal.html` (2027-01-01); kept as preset-component reference |
| `preset-manager-optionA.svg` / `.png` | Option A only, precise vector version rendered to PNG | superseded at app-shell level (same as above) |

## When a mockup becomes real

Update `docs/01-project-structure.md` (GUI section) with the shipped layout, and mark
the mockup's status in the table above as implemented or superseded — keep the file
for history.
