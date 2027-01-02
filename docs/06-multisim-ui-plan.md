# 06 — Multi-sim App & UI Plan

- Status: **design plan / proposal (2027-01-01)** — no implementation yet. Canonical
  decisions: **D14** (multi-sim scope) and **D15** (multi-section app & UI direction) in
  `04-open-decisions.md`. Wireframe: [`../design/multisim-app-proposal.html`](../design/multisim-app-proposal.html)
  (see `design/README.md`, D13). The GUI-shell implementation brief (layout/navigation
  only phase, D16) is [`../plans/01-multisim-ui-shell-redesign.md`](../plans/01-multisim-ui-shell-redesign.md).
- Purpose: preserve the layout, scope and UX decisions discussed on 2027-01-01 so the
  multi-sim redesign can be implemented later without losing intent. This file is the
  working plan; settled decisions belong in `04-open-decisions.md` and shared domain
  facts in `03-domain-notes.md`.

## 1. Scope & targets (D14)

- The app becomes a **general-purpose Linux mod and ReShade manager for racing sims**,
  with **auto-discovery of installed games** and **per-game specifics** for mods and
  ReShade. The number of supported sims is unbounded: adding a sim is a new game
  profile/adapter, not a new layout or module split.
- First design targets: **Automobilista 2 (AMS2)** and **Assetto Corsa Rally (ACR)**.
  **Assetto Corsa (AC)** is the next planned target because of its modding ecosystem.
- Implementation reality today: `core`, `cli/`, and `gui/` are still AMS2-only and only
  the ReShade installer is implemented. This plan changes scope/design, not code yet.
- Existing safety rules still bind: P1–P6 (`02-invariants.md`), core-first / thin
  frontends (D9), GUI-full / CLI-basic (D10), D12 activity model, D13 mockup workflow.

## 2. Information architecture (D15)

Three top-level sections inside one libadwaita shell, always evaluated in the context of
the selected game:

| Section | Purpose | Core user jobs |
| --- | --- | --- |
| **ReShade Manager** | Per-game ReShade installation & configuration | Auto-download with searchable version picker (recommended preselected), installed indicator, uninstall, presets (show/import/delete/activate as rich list rows), shortcut editing, other ReShade settings |
| **Mod Manager** | Per-game installed mods | Import, delete, show all installed mods as rich list rows (no cards / no spreadsheet table), activate/deactivate mods, detail page with metadata and source link when known |
| **Mod Browser** | Discover/download mods from external hubs | Browse multiple hubs (Overtake.gg first), app-native search/filters based on hub capabilities, rich result rows with Download button, detail page with hub info (+ optional embedded page) and Download button |
| **Game info** | Read-only overview of the selected game | See game name/version, Steam AppID, install and Proton prefix paths, ProtonDB/SteamDB links; buttons open paths in the file manager and links in the internet browser |

### Shell

- **`AdwNavigationSplitView`** with a persistent left sidebar:
  - **Game switcher** at the top of the sidebar: current game, source/detection
    status, and a popover listing all auto-discovered games, plus `Rescan games` and
    `Add game manually…`. Game context applies to all sections.
  - **Sidebar navigation** for the three manager sections plus the informational
    **Game info** page (boxed list style, selected row uses the accent highlight).
  - Sidebar footer shows discovery summary (e.g. detected/profiles known).
- **Main header bar** (`AdwHeaderBar`): centered page title, back button on pushed
  detail pages, activity indicator on the right, contextual primary action (e.g.
  `Import Mods…`) and overflow menu.
- **Activity** stays a single global surface using the existing D12 model (progress
  pie/spinner in the header; activity cards). The mockup keeps the header activity
  button; exact widget placement (overlay drawer vs. sidebar) is an implementation
  detail to settle when built. All long-running downloads/installs still report
  progress through core callbacks.
- **Dialogs**: important/destructive confirmation dialogs use libadwaita alert dialog
  style; destructive buttons use `destructive-action` styling.

### Visual / HIG conventions in the mockup

- Adwaita light palette, libadwaita spacing, rounded cards (12 px) for detail panels
  and boxed lists (`AdwPreferencesGroup`/`AdwActionRow`) for settings-like surfaces.
  Presets, installed mods and Mod Browser results share one **rich-list row**
  pattern — two text lines (line 1: title + tags, line 2: metadata) plus
  trailing controls; text-first, images optional and never integral, no card
  grids and no spreadsheet columns. Row navigation uses the standard trailing
  go-next chevron, not a “Details” text link; list rows carry no “Active/
  Inactive” text (the switch alone conveys state; the label lives on the
  detail page).
- ReShade Manager uses a centered preferences-page clamp; Mod Manager and Mod Browser
  use the full content width for their rich list rows.
- The ReShade version picker is a searchable, keyboard-navigable, virtualised
  scrollable popover list that scales to hundreds of releases (not a fixed short
  radio list).
- Pills tag state (Recommended/Installed/Active/Imported) and evidence status;
  radio controls select the active preset and version-picker entry; switches toggle
  active mods; menu buttons hold overflow actions. No custom CSS beyond what
  libadwaita offers, except the existing progress drawing if retained.
- Owner feedback (2027-01-01): cards were rejected and the mod rows must keep the
  same capabilities as cards (provenance, navigation, switch, delete) in list form;
  the version picker must cover the full history of hundreds of releases. Follow-up:
  rows are text-first with images optional (never integral), and row navigation uses
  the trailing go-next chevron rather than a “Details” link.
- Every mockup frame is a wireframe, not final spacing/typography.

## 3. Section requirements

### 3.1 ReShade Manager (per selected game)

1. **Status**: clear installed/not-installed indicator for the current game (banner +
   status pill), with installed version and managed proxy DLL; uninstall action is
   explicit and requires confirmation (P1/P6). The not-installed page is near-empty:
   only the installation option (version dropdown + Download &amp; Install / Install
   from File) is active; presets/shortcuts/settings appear only after install. The
   installed page keeps the one-time install as a single compact row.
2. **Auto-download & version picker**: searchable, scrollable popover list of available
   ReShade releases that scales to hundreds of versions; preselect the **recommended**
   version for the game profile; download/install via `core` with progress in Activity;
   keep local file install as a separate action.
   - Design level only: this expands D8’s single pinned version into a version picker.
     Implementation still uses pinned 6.9.1 until a later decision defines the version
     catalog, checksum/trust policy and update policy (R6).
3. **Presets**: show all existing presets for the game as rich list rows shared with
   Mod Manager / Mod Browser (name, shader count/state, provenance, radio selection,
   delete action; no image required); allow importing and deleting (with confirmation)
   and selecting the active preset via radio selection.
4. **Shortcuts**: list ReShade shortcuts and allow editing via key-capture dialog.
5. **Other ReShade settings**: surface per-game settings (e.g. ReShade.ini options,
   shader search folders, proxy DLL) via boxed action rows; the complete safe list is
   research (R7). Do not invent settings.

### 3.2 Mod Manager (per selected game)

1. **Rich list rows, not cards or a spreadsheet**: show every installed mod as a
   text-first row (title, category, version/size, provenance tags) with an
   active/inactive **switch**, a `⋯` menu and a trailing go-next chevron for the
   detail page; keep every capability of the earlier card design in list form.
   Images/artwork are optional and never required for the row layout. Rows use the
   same visual language as ReShade presets and Mod Browser results; no card grids
   and no dense table columns.
2. **Import**: header-bar primary action (`Import Mods…`, file chooser; drag-and-drop
   as an optional shortcut). Core validates/extracts safely (P1/P2) and records state.
3. **Activate/deactivate**: switch directly on the row and on the detail page;
   reversible state change in `core` (P6).
4. **Delete**: available from the row menu (`⋯`) and the detail page, always with
   confirmation (P1/P6).
5. **Detail page**: pushed navigation page showing description, metadata, active toggle
   and Delete. If the mod was downloaded via Mod Browser, show a link to the **original
   webpage** (and hub badge); otherwise show “No source link recorded” — never fabricate
   source info. External links open in the system browser.
6. **Game specifics**: categories and enable/disable semantics come from the game
   profile (R10).

### 3.3 Mod Browser (multi-hub)

1. **Hub selection**: multiple hubs via adapters; **Overtake.gg** is the first target.
   Hub selector shown in the browser controls.
2. **App-native list UI**: search bar and filters/sorting rendered in the app (not an
   embedded site page), driven by the hub adapter’s capability matrix — only controls the
   hub actually supports are shown; unsupported ones are hidden.
3. **Result rows**: title, author, stats, hub badge, category tags in the shared
   rich-list row pattern; **Download button visible on every row**. Clicking the row
   opens the detail page.
4. **Detail page**: website information/metadata, provenance/hub badge, **Download
   button** (primary action visible on the page), and an `Open on Website` action.
   Optionally show the whole website page embedded (D15 says “maybe even showing the
   whole page itself”); embedding is an open dependency/security question (R9), with
   `Open on Website` and native metadata as fallback.
5. **Download flow**: explicit user action (P5), progress in Activity, result lands in
   Mod Manager with provenance URL recorded so the Mod Manager detail link works.
   Hub download URLs, verification/scanning and terms are open (R8/R10).

## 4. Scaling model (design-level, not code)

To keep the app general-purpose without hardcoding per-sim behavior:

- **Game profile / adapter (one per sim)**: auto-discovery rules and install/prefix
  locations (P3), executable/architecture info, mod category set and
  install/enable/disable semantics, ReShade configuration specifics (proxy DLL, API,
  version recommendation), and game-specific metadata/UI hints. AMS2 is profile #1;
  ACR is profile #2; AC later.
- **Mod hub adapter (one per site)**: capability discovery (search/filter/sort
  support), query mapping, result metadata, download resolution, page URL/provenance,
  and rate-limit/terms handling. Overtake.gg is adapter #1.
- **Provenance record**: stored per mod when downloaded through Mod Browser (hub id,
  source page URL, download URL/id); optional for local imports. Feeds the Mod Manager
  source link and future update checks.
- **Game context**: active game id selected in the shell; all sections read it.
- **State schema**: multi-game mod/preset/provenance data will require a state-schema
  decision (schema version bump / migration rules) before implementation; state
  remains core-owned and validated like today’s `state.json`.
- **Network ownership**: all hub HTTP and mod downloads live in `core` with injectable
  transports and unit tests; frontends stay thin (D9). Flatpak already needs network
  permission for ReShade auto-download (D4/D8).

## 5. Open questions / research items

Detailed research items live in `03-domain-notes.md` research backlog (R5–R10):

- **R5 — Assetto Corsa Rally ground truth**: Steam/Proton discovery paths, game layout,
  mod format/locations and enable semantics, ReShade API/proxy compatibility.
- **R6 — ReShade version catalog & trust**: where the version list comes from,
  checksum/signature trust, recommendation policy per game, update checks (amendment
  to D8 will be needed).
- **R7 — ReShade presets/shortcuts/settings model**: preset storage/activation and
  import/delete semantics per game; shortcut storage/behaviour; complete list of safe
  ReShade.ini settings to expose.
- **R8 — Mod hub integration (Overtake.gg first)**: API vs. scraping, terms of
  service/licensing, capability matrix (search/filters/sort), rate limits, download
  URL resolution, authentication (propose no accounts in v1, owner to confirm),
  verification/scanning of downloaded archives.
- **R9 — Embedded web page**: WebKitGTK dependency/licensing/Flatpak implications and
  security sandboxing; decide whether to embed the whole page or stick to native
  metadata + `Open on Website`.
- **R10 — Per-game mod semantics**: how activation/deactivation and deletion work for
  AMS2 and ACR, conflict detection, backup/rollback, import/export formats; AC later.
- **Product identity**: project/app name and app id are still AMS2-specific
  (`ams2-tools`, `Ams2Tools`); rename/identity is undecided.
- **State schema v2** for multi-game mods/presets/provenance (see §4).
- **Pluralistic settings**: per-game ReShade profiles for future sims with Vulkan/DX12
  paths may need different proxy/layer strategies (D7 revisit trigger).

## 6. Implementation outline (proposed order, not committed)

1. **Core game-profile groundwork**: define profile interface + AMS2 profile, extend
   discovery/state design, keep current tests passing; update D8/D7 notes only as
   decisions are made.
2. **Multi-game shell & ReShade Manager**: sidebar/game switcher, real ReShade
   version picker/presets/shortcuts after R6/R7 and core APIs with inverses + tests.
3. **Mod Manager**: core mod install/enable/delete with provenance and state schema;
   rich-list GUI + detail page.
4. **Mod Browser**: hub adapter interface + Overtake.gg adapter after R8; download
   flow + provenance; optional embedded page (R9).
5. **Assetto Corsa Rally profile** (R5), then **Assetto Corsa** later.
6. Packaging updates (Flatpak network permission for browser/downloads; final app id).

Every mutating feature lands in `core` first with its inverse and tests (P6, D9/D10),
then GUI (always) and CLI only for basic operations (flagged in
`01-project-structure.md` if omitted).

## 7. Mockup index

- [`design/multisim-app-proposal.html`](../design/multisim-app-proposal.html) — frames:
  1. Shell sidebar + game switcher / auto-discovery;
  2. ReShade Manager, installed (compact one-time install row + rich-list presets;
     version-dropdown open state studied in the same frame);
  3. ReShade Manager, not installed (near-empty page with just the install option);
  4. Mod Manager rich list;
  5. Mod detail page;
  6. Mod Browser rich result list;
  7. Mod Browser detail + optional embedded page;
  8. Game info (read-only game facts with open-path/open-link buttons).
- Per-frame PNG renders (1420 px wide) for quick viewing:
  [`design/screenshots/`](../design/screenshots/) (`multisim-01-overview-and-shell.png` …
  `multisim-08-game-info.png`).
- Earlier `preset-manager-proposal.html` / `preset-manager-optionA.svg` remain reference
  for the preset-list component; the app-shell direction here supersedes that shell
  proposal.
