# 01 — Multi-sim UI shell redesign (layout & navigation only)

- Status: **planned** (2027-01-01) — not implemented. No code changes have been made for
  this plan yet.
- Canonical decisions referenced: **D11** (initial GUI shell), **D12** (activity sidebar),
  **D13** (mockup workflow), **D14** (multi-sim scope), **D15** (app structure & UI
  direction), **D16** (this phase's scope decisions, `docs/04-open-decisions.md`).
- Design source: [`../design/multisim-app-proposal.html`](../design/multisim-app-proposal.html)
  frames 1–8 (+ `../design/screenshots/multisim-0*.png`). Product plan:
  [`../docs/06-multisim-ui-plan.md`](../docs/06-multisim-ui-plan.md).

## 0. How to use this plan (context-less session)

1. Read `../AGENTS.md` (rules), `../docs/04-open-decisions.md` (D11–D16), this file.
2. Skim the mockup frames 1–8 (`../design/screenshots/`) and `../docs/06-multisim-ui-plan.md`.
3. Implement §9 in order. Every step lists what to change and how to verify it.
4. When done, update the docs listed in §11 **in the same commit** and mark this plan `done`
   (and `../plans/README.md`).

## 1. Goal & scope

**Goal:** redesign the `gui/` shell so its layout/navigation matches the multi-sim mockup:
a persistent left navigation sidebar (game switcher + four sections), centered header-bar
page titles, the activity panel moved to the **right**, a real **Game info** page, and honest
placeholder pages for the not-yet-implemented sections.

**Scope guard (hard limits — D16):**

- **Layout/navigation only.** Every user action must map to an existing `core::Session`
  capability. No new functionality, no `core`/`cli` changes, no new dependencies or feature
  flags (verified below: everything needed is available under the pinned
  `gtk4 = "=0.11.5"` feature `v4_10` + `libadwaita = "=0.9.2"` features `v1_5`,
  `gtk_v4_10` — see §4.2).
- The mockup is a **guideline**: prefer native libadwaita widgets over exact mockup visuals.
  Deviations are deliberate and listed in §6/§13; never apply a deviation silently.
- Existing safety/UX behavior is preserved: P1–P6, P5 download notice, D12 busy button +
  activity model, worker marshalling, error page, placeholder preset semantics (D11).

**In scope:** `gui/src/app.rs`, `gui/src/model.rs`, docs updates (§11).
**Out of scope (§12):** real preset/mod/browser management, multi-game discovery, ACR/AC
profiles, Flatpak packaging, app rename, state schema v2, research items R5–R10.

## 2. Owner decisions locked in (2027-01-01; recorded as D16)

| # | Question | Decision |
| --- | --- | --- |
| 1 | Mod Manager / Mod Browser sidebar entries (no core support yet) | **Placeholder pages.** All four entries visible; the two unimplemented sections open an honest `AdwStatusPage` ("not implemented yet"). |
| 2 | Mockup controls with no core support (preset import/delete, shortcuts, ReShade settings, multi-version picker, "Add game manually…") | **Omit them.** Keep the three placeholder preset rows (D11) restyled in the rich-list pattern; no dead controls. |
| 3 | Game switcher (core discovers only AMS2) | **AMS2-only popover:** Automobilista 2 as the only entry + "Rescan games" mapped to the existing status reload. Omit "Add game manually…". |
| 4 | ReShade version control (core pins 6.9.1) | **Single-entry dropdown** containing only ReShade 6.9.1, with a note that only the pinned version is supported. No fake catalog (R6 stays open). |
| 5 | Game info page contents | **Close to mockup:** existing discovery rows + Steam AppID + derived ProtonDB/SteamDB links with open buttons; **omit game version** (core has no data for it). |
| 6 | Activity surface placement | **Right-hand panel:** keep the D12 activity model/cards/toggle, but open it from the right via an outer `AdwOverlaySplitView` (`sidebar-position = End`). |
| 7 | Existing "Game & Status Details" dialog | **Removed.** The full ReShade status rows move to a "ReShade status" group on the Game info page. |

## 3. Current UI inventory (what exists today)

`gui/src/app.rs` (~1445 lines): `Ui` struct holds all state; `build_ui` constructs the
window; `wire_events` connects signals; mutations run via `gio::spawn_blocking` +
`glib::MainContext::spawn_local`; progress arrives through `std::sync::mpsc` + a 50 ms
`glib::timeout_add_local` poll. `gui/src/model.rs` (~875 lines, 8 unit tests): pure
presentation helpers. Oddity 15 (`LIVE_UI` thread-local strong registry) must stay.

Current widgets/behaviors that the redesign must account for:

| Current element | Location | Fate in the new design |
| --- | --- | --- |
| `AdwApplicationWindow` title "AMS2 Tools" / subtitle "Automobilista 2 mod manager" | `build_ui` | Keep app name "AMS2 Tools" (rename undecided, D14). Sidebar header bar shows it; content header shows the page title. |
| Main `AdwHeaderBar`: activity toggle **start**, menu **end**, `AdwWindowTitle` | `build_ui` | Rebuilt: single content header bar per section page — centered page title, activity toggle + menu at the **end**. |
| `AdwOverlaySplitView` activity sidebar (**left**, 320–420 px, `max-width: 700sp` breakpoint) | `build_ui`, D12 | Same widget/behavior, moved to the **right** (`sidebar-position = End`). |
| `ProgressIndicator` (cairo pie / `GtkSpinner` / idle `folder-download-symbolic`) | `app.rs` | Unchanged; reused for the header toggle and activity rows. |
| ReShade group header: red/green status label + "Install" button (hidden when installed) + spinner | `build_ui`, `update_reshade_header` | Becomes the ReShade Manager page: `AdwBanner` status + install group (§5). Busy behavior (D12) preserved. |
| Three placeholder preset rows (`Cinematic/Natural/Vibrant.ini`, `GtkCheckButton` radios, "Active" badge) | `build_ui`, `model::EXAMPLE_PRESETS` | Kept (D11), restyled as two-line rich-list rows; radio selection semantics unchanged; **no** import/delete (decision 2). |
| Game group rows (`model::game_info_rows`: root, executable, arch, Steam/library roots, prefix, state file) | `build_ui`, `model.rs` | Relocated to the **Game info** page, extended with AppID/ProtonDB/SteamDB (decision 5). |
| Menu: Download and Install / Install from File / Uninstall / Game & Status Details / Refresh Status / About | `build_ui` | Reduced to **Refresh Status + About** (ReShade actions move to the page/banner; details fold into Game info). |
| Error `AdwStatusPage` + "Try Again" (window `gtk::Stack` "main"/"error") | `build_ui`, `show_session_error` | Unchanged. |
| Dialogs: download-confirm (P5 notice), uninstall-confirm (destructive), result messages, install-from-file, details, about | `app.rs` | All kept except the **details** dialog (removed, decision 7). |
| `model.rs` helpers: `reshade_header`, `download_notice`, busy texts, task names, `ActivityList`, summaries, `game_info_rows`, `reshade_status_rows` | `model.rs` | Kept/extended (§8); tests updated, not removed. |

## 4. Target shell architecture

### 4.1 Widget tree

```
AdwApplicationWindow (title "AMS2 Tools"; default size: keep 900×700 or bump — §13)
└── gtk::Stack ("main" | "error")                     [error = existing StatusPage + Try Again]
    └── "main": AdwOverlaySplitView                    [activity panel — D12, moved to END]
        │       sidebar-position = End; show-sidebar = false; min 320 / max 420 px;
        │       gestures on; AdwBreakpoint max-width: 700sp → collapsed = true (keep D12 values)
        ├── content: AdwNavigationSplitView             [navigation shell]
        │   │       sidebar-position = Start (default); sizing: keep libadwaita defaults
        │   │       (25% width, 180–280 sp) or tune to the mockup's 258 px — §13
        │   │       AdwBreakpoint max-width: ~600sp → collapsed = true (new; threshold §13)
        │   ├── sidebar: AdwNavigationPage (title "AMS2 Tools")
        │   │   └── AdwToolbarView
        │   │       ├── top: AdwHeaderBar               [window controls land here; app title]
        │   │       └── content: GtkScrolledWindow → GtkBox (vertical)
        │   │           ├── game switcher: GtkListBox (selection single, 1 row)
        │   │           │   └── AdwActionRow "Automobilista 2" / "Steam · auto-detected"
        │   │           │       (icon-name?, end icon "pan-down-symbolic")
        │   │           │       row-activated → GtkPopoverMenu (gio::Menu:
        │   │           │           section "Games" → "Automobilista 2" (insensitive/current),
        │   │           │           "Rescan games" → win.refresh)
        │   │           ├── section nav: GtkListBox (selection-mode = single)
        │   │           │   └── 4 × AdwActionRow (icon-name + title):
        │   │           │       ReShade Manager · Mod Manager · Mod Browser · Game info
        │   │           │       row-activated → switch section stack (+ show-content when collapsed)
        │   │           └── footer: GtkLabel (.dim-label .caption) — discovery summary (§8)
        │   └── content: AdwNavigationPage (title updated per section)
        │       └── AdwToolbarView
        │           ├── top: AdwHeaderBar               [page title (centered title widget);
        │           │                                     end: activity toggle, menu]
        │           └── content: gtk::Stack              [4 section pages, §5]
        └── sidebar: AdwToolbarView                     [activity panel — unchanged content]
            ├── top: AdwHeaderBar (title "Activity"; window buttons hidden)
            └── content: activity stack (empty | list)   [existing ActivityRowWidgets etc.]
```

Section pages inside the content `gtk::Stack` (names/tags: `reshade`, `mods`, `browser`,
`game-info`):

1. **ReShade Manager** — `AdwClamp` (maximum-size ≈ 700 px) → `AdwPreferencesPage` with:
   status `AdwBanner` (above the page or as its first element), "Install ReShade"/"ReShade
   version" group (single-entry `AdwComboRow` + "Download & Install" suggested + "Install
   from File…"), "Presets" group (3 placeholder rows). Presets group visible **only when
   installed** (mockup frame 3: not-installed page is near-empty — behavior change vs today,
   where placeholders always show; approved by the mockup, flag in commit message).
2. **Mod Manager** — `AdwStatusPage` placeholder ("Mod management is not implemented yet…").
3. **Mod Browser** — `AdwStatusPage` placeholder.
4. **Game info** — `AdwClamp` → `AdwPreferencesPage`: "Automobilista 2" group (game facts +
   open buttons) and "ReShade status" group (`model::reshade_status_rows`).

### 4.2 Feature-gate verification (done 2027-01-01 against the pinned bindings)

All widgets below are available under the **current** features (`gtk4` `v4_10`, `libadwaita`
`v1_5` + `gtk_v4_10`) — **no `Cargo.toml` change is needed**:

| Widget | libadwaita since | binding gate | available? |
| --- | --- | --- | --- |
| `AdwNavigationSplitView` | 1.4 | `gtk_v4_10` | ✅ (`sidebar-position` needs 1.7 — **not needed**, Start is default) |
| `AdwNavigationPage` / `AdwNavigationView` | 1.4 | `gtk_v4_10` | ✅ |
| `AdwBanner` | 1.3 | `gtk_v4_10` | ✅ (`button-style`/`BannerButtonStyle` needs 1.7 — not needed; and it has **no Destructive variant** anyway) |
| `AdwActionRow` (incl. `icon-name`, activatable, `connect_activated`) | 1.0+ | ungated / `gtk_v4_10` | ✅ (current app already uses `connect_activated`) |
| `AdwComboRow` | 1.0+ | `gtk_v4_10` | ✅ |
| `AdwClamp`, `AdwStatusPage`, `AdwPreferencesPage/Group`, `AdwHeaderBar`, `AdwToolbarView`, `AdwBreakpoint`, `AdwOverlaySplitView` (incl. `sidebar-position`) | — | `gtk_v4_10` / ungated | ✅ (already used) |
| `GtkFileLauncher` / `GtkUriLauncher` | GTK 4.10 | ungated structs; `launch()` ungated | ✅ (some methods need 4.12+/4.20 — not needed) |

If implementation discovers a genuinely missing API, **stop and record a decision** (amend
D6/D16) — do not silently bump features.

### 4.3 Header-bar / window-control notes

- `AdwNavigationSplitView` header-bar integration: header bars inside it automatically hide
  window buttons "in the middle"; when collapsed it shows a back button for the content page.
  **Verify on host** which header bar ends up owning the window controls (sidebar vs content)
  and keep exactly one visible set (current app pattern: sidebar header hides its buttons).
- The content header bar's title widget is set manually and updated when the sidebar nav
  selection changes (a single header bar serves all four sections). Also set the content
  `AdwNavigationPage` title to match (accessibility + collapsed-mode titles).
- Keep the activity toggle's tooltip/accessible label; move it from `pack_start` to `pack_end`
  (order vs the menu button: verify visually, adjust if GTK reverses it).

## 5. Current → new mapping (per screen)

### 5.1 Shell / sidebar (mockup frame 1)

- **Added:** persistent navigation sidebar (`AdwNavigationSplitView`), game switcher row +
  popover, section nav list, footer discovery summary.
- **Kept:** app name "AMS2 Tools" (do **not** introduce the mockup's "Racing Sim Manager"
  name — rename is an open item, D14); activity model/toggle/cards (D12), only repositioned.
- **Removed:** nothing from the sidebar (it didn't exist).
- Game switcher popover: AMS2 entry (renders insensitive as "current" — a menu item without
  an action is insensitive; acceptable) + separator + "Rescan games" → `win.refresh`
  (existing `reload_session`). No "Add game manually…" (decision 3).
- Nav rows: `AdwActionRow` with `icon-name` where a suitable themed symbolic icon exists
  (**verify icon names on host**; fallback: text-only rows — mockup icons are custom SVGs,
  not theme icons). Selection highlight comes from `GtkListBox` single selection.
- Footer text: honest, derived from reality — e.g. "Auto-discovery · 1 game detected"
  (helper in §8). Do not hardcode the mockup's "2 installed · 3 profiles known".

### 5.2 ReShade Manager (mockup frames 2 & 3)

- **Replaced:** the group-header status label (`model::reshade_header` text + `.error`/
  `.success` class) → `AdwBanner` (title carries the status text; banner is neutral-styled —
  owner-approved deviation, 2027-01-01, see §6/§13). The banner's button ("Uninstall…", wired via
  `button-clicked`) replaces the menu's Uninstall item; installed state shows it, not-installed
  hides it. The confirmation dialog keeps its Destructive response (that's where the
  destructive affordance lives — banner buttons have no destructive style).
- **Replaced:** header "Install" button → in-page install group: single-entry `AdwComboRow`
  ("ReShade 6.9.1", one-item `gio::StringList`, group description notes only the pinned
  version is supported) + "Download & Install" (`.suggested-action`) + "Install from File…".
  Per the mockup the install group is present in **both** states (today the button hides when
  installed — behavior change, mockup-driven).
- **Kept:** P5 confirmation dialog (`model::download_notice`), local-file dialog, D12 busy
  behavior (Download & Install stays visible, insensitive, labeled "Installing" while a
  download/install runs; menu actions disabled), uninstall confirmation, result dialogs,
  activity rows/progress.
- **Kept (restyled):** three placeholder preset rows as two-line rich-list rows (`AdwActionRow`
  title + subtitle, radio prefix, "Active" indicator). Radio semantics unchanged (in-memory
  `PresetList`). **No** Import/Delete/Shortcuts/ReShade-settings controls (decision 2).
- **Behavior change:** presets group only visible when installed (frame 3 is near-empty).

### 5.3 Mod Manager / Mod Browser (mockup frames 4–7)

- **Added:** sidebar entries opening honest `AdwStatusPage` placeholders (decision 1). Suggested
  text: title = section name; description = "Mod management is not implemented yet. …" /
  "Mod browsing is not implemented yet. …" — honest, no fake rows, no fake buttons. No header
  primary action ("Import Mods…") in this phase (it would be a dead control).
- When real mod management lands (future phase), these pages get the rich-list treatment per
  `docs/06` §3.2/3.3 — out of scope here.

### 5.4 Game info (mockup frame 8) — replaces the details dialog

- **Added page** with an "Automobilista 2" group:
  - Game name — "Automobilista 2" (presentation constant; no core constant exists).
  - ~~Game version~~ — **omitted** (decision 5; core has no data — never invent).
  - Steam AppID — `core::AMS2_APP_ID` (1066890). (Mockup shows a fictional 987840 — use the
    real constant.)
  - Game install path — `game.game_root` + open-folder button.
  - Proton prefix path — `game.prefix` + open-folder button; **row omitted when `None`**
    (mockup note: never show a fake path).
  - ProtonDB — `https://www.protondb.com/app/1066890` + open-link button.
  - SteamDB — `https://steamdb.info/app/1066890/` + open-link button.
  - Remaining existing discovery rows (no information loss): Executable, Architecture, Steam
    root, Steam library, State file (from `model::game_info_rows`).
- **Added group** "ReShade status": existing `model::reshade_status_rows` (installed, payload
  source/SHA-256, proxy DLL, managed files, shader dirs, unmanaged paths).
- **Open buttons:** folders via `GtkFileLauncher` (launch the directory `gio::File` — verify
  it opens the file manager; else adjust), links via `GtkUriLauncher`. Frontend-only behavior,
  no core API, no new permissions (portals; Flatpak note §13). Errors → existing alert dialog.
- **Removed:** the "Game & Status Details" dialog + its menu action (decision 7).

### 5.5 Activity panel (D12) — relocated, not redesignated

- Outer `AdwOverlaySplitView` switches `sidebar-position` Start → **End**; everything else
  (toggle, indicator states, 50 ms poll, cards, empty state, 700 sp breakpoint, 320/420 px,
  no close button/overview card) stays exactly as D12 decided.
- Edge case to note (not a bug to fix now): when the navigation split view is collapsed and
  showing the sidebar root, the activity toggle (in the content header bar) is not visible;
  activity is reachable once a section is open.

### 5.6 Menu & error page

- Overflow menu reduced to: **Refresh Status** (`win.refresh`) + **About AMS2 Tools**
  (`win.about`). (Rescan games in the game-switcher popover calls the same action; the
  duplication is harmless.)
- Error page (`AdwStatusPage` + Try Again) unchanged; discovery failure still replaces the
  window content via the outer `gtk::Stack`.

## 6. Mockup element → native widget mapping

| Mockup element | Native widget(s) | Notes / deviations |
| --- | --- | --- |
| Sidebar frame (`.sidebar`, 258 px) | `AdwNavigationSplitView` sidebar page + `AdwToolbarView`/`AdwHeaderBar` | Keep libadwaita default sizing (25%, 180–280 sp) or tune; §13. |
| Game switcher tile ("A2") | `AdwActionRow` (title/subtitle) in a `GtkListBox`; optional `icon-name` prefix | Mockup's text tile is custom; use a themed icon if one fits, else text-only. Deviation: no "A2" tile. |
| Game menu popover | `GtkPopoverMenu` from `gio::Menu` | "Current" pill → insensitive entry (deviation: no pill). |
| Nav items (`.nav-item`, active accent) | `GtkListBox` (selection single) + `AdwActionRow` rows | Theme provides the selection highlight; no custom CSS. |
| Sidebar footer | `GtkLabel` (`.dim-label .caption`) | Honest derived text. |
| Header bar (centered title, activity, ⋯) | `AdwHeaderBar` (title widget + `pack_end` toggle/menu) | Single header bar for all sections; title updated on nav switch. |
| Status banner (green/red card) | `AdwBanner` | **Deviation, owner-approved (2027-01-01):** libadwaita banners are neutral (no success/error tint, single-line title, no pill); the red/green status classes from D11 are not reproduced — the banner title text carries the status. |
| Banner "Uninstall…" (destructive-text) | `AdwBanner` button (`button-label` + `button-clicked`) | **Deviation:** banner buttons have no destructive style (even at 1.7); the confirmation dialog carries `ResponseAppearance::Destructive`. |
| Version dropdown (searchable, 1184 releases) | `AdwComboRow` with one-item model | **Decision 4:** single entry "ReShade 6.9.1" + description note. No search/filter pills (that study was design-only, R6 open). |
| "Download & Install" / "Install from File…" | `GtkButton` (`.suggested-action` / plain) | Busy state per D12. |
| Preset rich-list rows | `AdwActionRow` (title + subtitle) + radio prefix + "Active" indicator | No import/delete (decision 2). "Active" pill → keep today's `.accent .caption` label or `.pill` class (verify `.pill` renders; it's already used by the retry button). |
| Shortcuts / ReShade settings groups | — | **Omitted** (decision 2; R7 open). |
| Mod Manager / Mod Browser lists & detail pages | `AdwStatusPage` placeholders | Real lists come with future phases. |
| Game info boxed rows + open buttons | `AdwActionRow` (selectable subtitle) + suffix `GtkButton`s → `GtkFileLauncher`/`GtkUriLauncher` | Game version omitted; AppID from core constant. |
| Activity pie/percentage in header | existing `ProgressIndicator` | Unchanged (no percentage label added — keep D12 widget as-is). |

## 7. Behavior parity requirements (must not regress)

1. **D12 busy install:** during a download/install the Download & Install button stays visible,
   insensitive, labeled "Installing"; menu actions disabled; banner/busy text shows
   `model::installing_status_text()`; uninstall path keeps its current behavior.
2. **P5:** download confirmation dialog unchanged (`model::download_notice`).
3. **P1/P6:** uninstall confirmation (destructive response) unchanged; no new mutation paths.
4. **Activity model:** `ActivityList`/`ProgressIndicator`/50 ms poll/late-event ignoring
   unchanged; only the panel side flips to End.
5. **Worker marshalling:** `gio::spawn_blocking` + `spawn_local` + `LIVE_UI` registry (oddity
   15) unchanged.
6. **Error page:** discovery failure → `AdwStatusPage` + Try Again unchanged.
7. **Offline:** no new network paths; the only network use remains the existing D8 pinned
   download.
8. **Placeholder presets:** selection stays in-memory (`PresetList`), touches no files/state.
9. **CLI parity (D10):** no CLI changes; GUI keeps exposing all current operations (they just
   live in different places now).

## 8. `model.rs` changes (pure, unit-tested)

- `reshade_header` → adapt or replace with a banner-title helper (e.g.
  `reshade_banner_title(status) -> String`: "ReShade is not installed" /
  "ReShade {RESHADE_VERSION} is installed"); keep `STATUS_*_CLASS` constants only if still
  used (banner is neutral — likely unused; remove if so, with test updates).
- New: `protondb_url(app_id) -> String`, `steamdb_url(app_id) -> String` (presentation
  constants derived from `AMS2_APP_ID`), `game_name() -> &'static str`.
- `game_info_rows` → rework into the Game info page row set (§5.4): keep existing entries,
  add AppID/ProtonDB/SteamDB, order per mockup, omit version. Decide whether open-button
  metadata (path vs URL) is returned alongside (e.g. an enum/struct per row) — keep it pure
  and testable.
- New: `discovery_summary() -> String` for the sidebar footer (honest: 1 game detected).
- Keep: `download_notice`, busy texts, task names, `format_bytes`, `ActivityList`,
  `install_summary`, `uninstall_summary`, `reshade_status_rows`, `EXAMPLE_PRESETS`,
  `PresetList`. Update/add unit tests for every changed helper (target: keep the suite green
  and grow it — currently 8 GUI tests).

## 9. Implementation steps (ordered)

Each step ends with a host verification (owner rule: run builds/tests via
`flatpak-spawn --host`; never in the sandbox).

1. **Shell skeleton.** Replace the window content wiring: outer `AdwOverlaySplitView`
   (`sidebar-position = End`) → `AdwNavigationSplitView` → sidebar page (header bar + empty
   body) + content page (`AdwToolbarView` + header bar + empty `gtk::Stack`). Keep the error
   stack. Verify: window opens, window controls appear once, nav split collapses at the
   breakpoint.
2. **Sidebar.** Game switcher listbox + popover (Rescan → `win.refresh`), nav listbox (4
   rows, icons verified on host), footer label. Wire nav selection → section stack +
   header title + `show-content` when collapsed. Verify: selection highlight, collapsed-mode
   back button, popover actions.
3. **Content header.** Title widget updated per section; activity toggle moved to `pack_end`;
   menu reduced to Refresh Status + About. Verify: titles, toggle sync with the split view
   (`show-sidebar` notify), menu actions.
4. **ReShade Manager page.** Banner + install group (combo row, buttons) + preset rows;
   installed/not-installed switching (incl. presets group visibility); busy behavior; P5 +
   confirmations; uninstall via banner button. Remove the old header-suffix status label /
   install button. Verify full install → status → reinstall → uninstall cycle in the GUI
   (P6), including the busy button and activity rows.
5. **Placeholder pages.** Mod Manager + Mod Browser `AdwStatusPage`s. Verify navigation.
6. **Game info page.** Rows + open buttons (`GtkFileLauncher`/`GtkUriLauncher`) + ReShade
   status group; remove the details dialog + action. Verify open-folder/open-link behavior
   (host + note Flatpak portal behavior for later).
7. **Activity panel relocation.** Flip to End; verify wide (push) and narrow (overlay) modes,
   breakpoint 700 sp, indicator states, late-progress ignoring.
8. **Model + tests.** §8 changes; `cargo test` green (core 69 + cli 12 + gui ≥ 8).
9. **Cleanup.** Remove dead code (details dialog, game group, unused helpers/fields);
   `cargo clippy`/build warnings clean if the project lints allow.
10. **Docs + plan status.** §11 updates in the same commit; mark this plan and
    `plans/README.md` done; update `design/README.md` mockup status row.

## 10. Testing & verification

- **Unit:** `model.rs` helpers (§8) — extend the existing test module; no GTK needed.
- **Host build/test (owner rule):** `flatpak-spawn --host cargo test` (and `cargo build`)
  from the repo root; do not run builds in the sandbox.
- **Manual checklist (host, real window):**
  - wide window: sidebar + content side by side; narrow: nav collapses, back button works;
  - activity panel opens from the **right**, push at wide widths / overlay at narrow
    (700 sp), pie/spinner/idle states correct during download & install;
  - install (download + local file), reinstall (idempotent), uninstall, busy button label,
    P5 dialog, result dialogs, error page + Try Again;
  - game switcher popover (AMS2 entry, Rescan = reload), footer summary honest;
  - Game info: rows correct (AppID 1066890), prefix row omitted when no prefix, open
    folder/link buttons work, ReShade status group matches CLI `reshade status`;
  - preset radios: exclusive selection, "Active" indicator follows;
  - no custom CSS added; no new dependencies (`cargo tree` unchanged).

## 11. Documentation updates required in the implementation commit

- `docs/01-project-structure.md`: GUI section rewritten for the new shell; layout tree gets
  `plans/`; status line updated.
- `docs/04-open-decisions.md`: D16 (added by the plan commit — verify it reads correctly);
  any new decision discovered during implementation gets its own entry.
- `docs/06-multisim-ui-plan.md`: mark the shell/ReShade-Manager/Game-info parts implemented;
  keep research items open.
- `design/README.md`: mark `multisim-app-proposal.html` frames 1–3 + 8 as implemented
  (layout-wise), frames 4–7 pending real features.
- `../AGENTS.md` + `../README.md`: phase line / layout tree mention `plans/`.
- `docs/README.md` + `plans/README.md`: indexes already list the plan (keep honest).

## 12. Out of scope (do not implement here)

Real preset/shader management, mod import/activate/delete, hub browsing/downloads, embedded
web pages, multi-game discovery/switching, ACR/AC profiles, game version detection, Flatpak
packaging (D4), app rename/app-id, state schema v2, research items R5–R10, CLI changes.

## 13. Risks / verify-on-host list

1. ~~**Banner styling deviation**~~ — **resolved:** owner approved the neutral `AdwBanner`
   styling (2027-01-01, D16); the D11 red/green status classes are not reproduced.
2. **Window-control placement** with two header bars (sidebar vs content): libadwaita's
   header-bar integration should handle it; verify and keep exactly one visible set.
3. **Collapse threshold** for `AdwNavigationSplitView` (~600 sp suggested; activity overlay
   keeps 700 sp): tune after seeing it live.
4. **Sidebar sizing:** libadwaita defaults (25%, 180–280 sp) vs mockup 258 px — keep defaults
   unless the owner wants the tighter look.
5. **Icon names** for nav rows / game switcher: verify themed symbolic icons exist on host;
   fallback text-only.
6. **`GtkFileLauncher` on a directory** (open folder): verify it opens the file manager;
   Flatpak portal behavior noted for the packaging phase.
7. **`.pill` style class** rendering (already used today by the retry button): verify.
8. **Presets group hidden when not installed** is a behavior change vs today (mockup-driven):
   mention in the commit message; revert if the owner prefers always-visible placeholders.
9. **Activity toggle hidden while the collapsed sidebar root is showing** (§5.5): acceptable
   for now; revisit if the owner objects.
