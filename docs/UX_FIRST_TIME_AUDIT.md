# First-Time User UX Usability Audit

Audit of Torrent Video Player from the perspective of a completely new user.
Performed against `master` at commit `949a29f` (2026-12-22).

## Method, evidence and limitations

- **Methods:** offscreen renders of the real UI at the current commit
  (`cargo test --test ui_screenshots -- --ignored --nocapture`, PNGs under
  `target/ui-screens/01-home.png` … `10-discover-compact.png`), the real UI
  source (`src/ui/*`, `src/app.rs`), and existing automated UI tests.
- **No application code was changed during the audit.**
- **Not exercised:** live GUI interaction, file-picker dialogs, drag and drop,
  network plugin installs, real playback pixels (headless player renders a
  black canvas), macOS/Windows packaging, Wayland/X11 window embedding.
  Findings that come from source reading only are marked **[code-verified]**.
- **Observed** findings were seen in rendered screenshots of the real UI.

---

## Findings

### A. Navigation and global chrome

**F1 — History is hidden inside an avatar menu** — Severity: High.
- Location: Top navigation bar → person icon ("Local profile") menu; History
  screen.
- Problem: primary nav is Home, Discover, Library, Downloads, Plugins,
  Settings. History is only reachable from the avatar dropdown ("Local
  profile · Local · no account needed") or the Home "View history" link (only
  shown when a hero exists). The compact hamburger menu does list History, so
  the two navigation models disagree. **[observed 01-home, 09/10-compact;
  code-verified shell.rs:398–480]**
- User impact: users looking for previously watched videos have no reason to
  click an avatar labelled "profile"; profiles imply accounts, so they assume
  it is optional identity settings.
- Recommendation: put History in the main nav (or stop hiding it behind an
  account-looking icon), keep compact and desktop menus identical.
- Example: "I watched half a movie yesterday, where do I resume it? I tried
  Library. I tried Home. I'm not signing in, so I never click the person icon."

**F2 — Two navigation models and inconsistent names** — Severity: Medium.
- Location: Top nav, profile menu, Settings → Search; page headings.
- Problem: "Plugins" (nav) vs "Search plugins" (profile menu, Settings row);
  "Settings" appears twice; "Discover" (nav) and a magnifier icon that opens
  Discover (not global search); heading "Your Library" vs nav "Library";
  History page heading "Recently watched" vs menu "History". **[observed 01/02;
  code-verified shell.rs, history.rs:45, library.rs:325]**
- User impact: different labels for one destination look like different
  features; a magnifier that only searches one page misleads.
- Recommendation: one noun per concept (Library, History, Search plugins or
  Plugins); make the magnifier tooltip/behaviour match "Open Discover search".
- Example: "I clicked the magnifier expecting to search my downloads and
  landed in Discover with a plugin wall."

**F3 — Compact layout hides all navigation behind a hamburger** — Severity:
Medium.
- Location: viewport < 720 px (`shell.rs:19–180`; observed 09/10-compact).
- Problem: all six destinations disappear into a hamburger; "Add Video"
  becomes an unlabeled blue "+"; the compact menu order differs from desktop
  (History included inline). The hamburger is the last of five icon buttons.
  **[observed 09/10-compact]**
- User impact: on a small window new users cannot see Home/Discover/Library,
  and "+" alone does not say "Add Video".
- Recommendation: keep a compact labelled nav rail/menu, add a visible cue
  for Add Video on narrow widths.
- Example: "The window opened narrow; I saw 'TVP' and five symbols and did not
  know this was a video app with a Library."

**F4 — The notification banner covers page content** — Severity: High.
- Location: every screen; `render_notification` (`app.rs:2121–2180`):
  absolute, fixed `w(420)`, `right(20)`, `top = nav + 12`.
- Problem: toasts are drawn over the page instead of reserving space. In
  Discover they cover the search field's right end and the Search button; on
  compact they cover the "Find something worth watching." tagline mid-word.
  **[observed 05-discover, 10-discover-compact; code-verified app.rs:2121]**
- User impact: the most important control on Discover is obscured right after
  installing a plugin — the moment a new user needs it.
- Recommendation: render notifications in a reserved band (or bottom-centre)
  with width clamped to the viewport; never overlap primary actions.
- Example: "'Installed …' appeared and I couldn't see or click the Search
  button until I dismissed it."

### B. Discover (search)

**F5 — Discover is dead on arrival: no sources and no path to get one** —
Severity: Critical.
- Location: Discover "No sources connected" → "Install search plugins" →
  Plugins page.
- Problem: the app ships no search source. Copy says install a
  "qBittorrent-compatible .py engine" from a URL or file, but there is no
  catalogue, no example URL, and no link to the qBittorrent plugin list (no
  `https://` string exists anywhere in the UI outside tests). **[observed;
  code-verified search.rs:1210–1219, search_plugins.rs:797–880]**
- User impact: the primary value proposition cannot be completed without
  prior knowledge of the qBittorrent plugin ecosystem.
- Recommendation: minimum — a "Where to get plugins" link and one example URL
  on the empty state and install panel; better — bundle/curate default
  sources with one-click install behind the trust dialog.
- Example: "I opened Discover, it said no sources. I don't know what a '.py
  search plugin' is or where to download one. I closed the app."

**F6 — Python 3.13+ requirement shows as a raw technical error** — Severity:
High.
- Location: Discover red alert, Plugins runtime error block;
  `nova.rs:142–175`.
- Problem: failure text is `no Python 3.13+ interpreter found; install
  python3.13 or newer, or set TVP_PYTHON`, with no install command, no link,
  and no way to re-check without restarting. **[code-verified]**
- User impact: the user cannot act on the message; Discover looks broken.
- Recommendation: friendly explanation, copyable install hint, link, and a
  "Re-check" button.
- Example: "'Search plugins are unavailable: no Python 3.13+ interpreter
  found…' — am I supposed to compile something?"

**F7 — Developer-flavoured, sometimes self-contradictory summary line** —
Severity: Medium-Low.
- Location: Discover results summary (`search.rs:1294–1345`).
- Problem: e.g. `2 confirmed video torrents from 0 sources in 0 ms` and
  `1 of 1 source enabled`. **[observed 05, 10]**
- User impact: erodes trust ("why 0 sources?") and does not say whether the
  search worked.
- Recommendation: plain phrasing, omit milliseconds, never show a source
  count that contradicts the toolbar.
- Example: "It says 2 from 0 sources — is that a bug?"

**F8 — Ambiguous result-card controls and badges** — Severity: Medium.
- Location: Discover result card (`discover_card.rs:29–52, 325–365,
  420–430, 700–780`).
- Problem: duplicate badge reads "×2" with no visible label or tooltip; poster
  ⓘ and ↗ buttons have no hover tooltip (unlike other icon buttons); "Stream"
  vs "Add" unexplained ("Add" starts downloading without playing); "Seeds" /
  "Leech" jargon. **[observed 05, 10; code-verified no tooltip on
  image_action]**
- Recommendation: label/tooltip the duplicate badge, tooltips on all poster
  actions, clarify buttons ("Play now" / "Add to library") with a hint.
- Example: "What is ×2? Two files? Two downloads? Does Add put it on a
  watchlist or download 2 GB?"

**F9 — Filters and two different "more results" mechanisms** — Severity:
Medium.
- Location: Discover → Filters drawer and result footer
  (`search.rs:630–830, 1370–1410, 1550–1580`).
- Problem: "Video torrents only" (on by default) is described as hiding
  "not-yet-checked results", yet the summary reports "N not checked yet" and
  offers "Check next results" while the footer offers "Show more results".
  **[observed summary in 05; code-verified]**
- Recommendation: unify the reveal model, make filter wording match behaviour.
- Example: "It says 0 results, but also '12 not checked yet'. So are there
  results or not?"

### C. Torrent selection and downloads

**F10 — Multi-file torrents land in a dead end ("Awaiting selection")** —
Severity: High.
- Location: Torrent details after metadata resolves
  (`torrent_details.rs:186–380`; `coordinator.rs:2775–2825`).
- Problem: a new multi-video torrent arrives with zero files selected, status
  `Awaiting selection` (jargon), and no primary action — "Play" and "Download
  selected" only appear after a file is selected. "Deselect all" is visible
  even when nothing is selected. Nothing tells the user to choose files.
  **[code-verified; UI test debug_ui.rs:303–345 confirms the two-step path]**
- User impact: the most common real torrent (a season pack) stops here for a
  first-timer.
- Recommendation: instruction line in this state, pre-select all videos or a
  primary "Download all videos" action, hide "Deselect all" when empty.
- Example: "It found 10 episodes. I see 'Select videos (10)' and 'Select all
  videos' but nothing happens. Is it downloading?"

**F11 — Selection affordances are unclear** — Severity: Medium.
- Location: Torrent details file rows (`torrent_details.rs:700–820`).
- Problem: no checkboxes; selection is a tinted row plus Select/Deselect
  button text; "UP NEXT" badge unexplained; header meta
  `3 videos • 3 selected (3.0 MB) • 4.0 MB`. **[observed 04]**
- Recommendation: checkboxes per row and folder, plain count sentence,
  explain "Up next".
- Example: "Did I pick season 1 or the whole thing? Only the blue tint
  tells me."

**F12 — "Play" vs "Download selected" vs per-row Play** — Severity: Medium.
- Location: Torrent details header actions and per-file rows.
- Problem: simultaneous Play / Download selected / per-row Play with no
  explanation of how they differ. **[observed 04]**
- Recommendation: explain with labels and keep one primary action per
  context.
- Example: "I clicked Play next to episode 1 expecting to select it; the
  video started and something began downloading."

**F13 — Torrent details has no way back and no active nav state** — Severity:
Medium-Low.
- Location: Torrent details screen; `Screen::TorrentDetails` is not in
  `nav_items` (`shell.rs:24–60`).
- Problem: no back button, no breadcrumb, no highlighted nav link.
  **[observed 04]**
- Recommendation: add a back affordance or map the screen under Downloads.
- Example: "I added a magnet and suddenly I'm on a page called
  'My.Show.S01'. How do I go back?"

**F14 — Downloads "More" exposes raw internals, with a mislabeled metric** —
Severity: Medium.
- Location: Downloads row → "More" (`downloads.rs:1047–1160`).
- Problem: a plain-text "More" link opens developer data: `state
  downloading`, `uploaded 1.0 GB` (this is `progress_bytes`, i.e. downloaded
  bytes, mislabeled), `peers 0`, `priority 0/9`, a 0–9 priority stepper only
  explained in tooltips, and an unexplained "Demo Engine" pill. **[observed
  03; code-verified downloads.rs:1110–1115]**
- Recommendation: fix the label, put raw stats behind a clearly titled
  "Technical" disclosure, explain queue priority, add a chevron to "More".
- Example: "It says uploaded 1.0 GB — I never uploaded anything."

**F15 — Downloads toolbar/filter wording doesn't match rows** — Severity:
Low-Medium.
- Location: Downloads header (`downloads.rs:396–410, 36–50`).
- Problem: `0 / 3 downloading at once` numerator includes queued torrents;
  "Queued" tab also matches `Awaiting selection` and `Resolving metadata`
  rows whose badges show different text. **[observed 03; code-verified]**
- Recommendation: "Max 3 at once" / "1 of 3 slots used"; align filter grouping
  with visible status labels.
- Example: "It says '3 / 3 downloading at once' but nothing is downloading."

### D. Add Video (entry point)

**F16 — Invalid input closes the dialog, wipes the text, shows a 4-second
toast** — Severity: High.
- Location: Add Video dialog → Add (`app.rs:1161–1178`,
  `coordinator.rs:830–836`).
- Problem: `submit_torrent_input` clears the field and closes the dialog
  before `parse_torrent_input` validates. Errors appear only in the top-right
  toast; the pasted text is lost. **[code-verified]**
- Recommendation: validate in the dialog, keep it open with an inline error
  and the text preserved.
- Example: "I pasted a magnet with a missing character. The window closed and
  flashed an error; I couldn't recover the link."

**F17 — Dialog is torrent-first even for local files** — Severity:
Medium-Low.
- Location: Add Video dialog (`app.rs:1477–1620`); Home empty state.
- Problem: copy leads with magnet/.torrent/URL; "Open video file…" is
  secondary and, once there is content, only exists inside the dialog.
  **[code-verified]**
- Recommendation: make "Open local file" first-class in the dialog or keep it
  available from Home/Library.
- Example: "I wanted to watch a movie from my hard drive; 'Add Video' sounded
  like a torrent thing."

### E. Library, Home, History

**F18 — Library mixes two taxonomies and shows the same thing twice** —
Severity: High.
- Location: Library tabs and sections (`library.rs:40–90, 1630–1720`).
- Problem: one tab row mixes media kinds (Movies, TV Shows, Anime, Other)
  with source kinds (Torrents, Local). Choosing "Movies" removes the
  Torrent/Local sections. In "All", each torrent appears both as a Media card
  and in "Torrent library". **[observed 02; code-verified]**
- Recommendation: separate the axes (media tabs + source filter), show each
  item once, keep raw torrent rows behind a disclosure.
- Example: "I see 'Another.Movie' under Media and again under Torrent
  library. Which one do I press?"

**F19 — First-run Library shows three stacked empty states and two duplicate
CTAs** — Severity: Medium.
- Location: Library with no content (`library.rs:1638–1726`).
- Problem: "No media in your library yet" (Add Video + Browse Discover),
  then "No torrents in the library." (points to Home), then "No local files
  opened yet." **[observed 09/02; code-verified]**
- Recommendation: one empty state with the CTAs; render Torrent/Local
  sections only when they have items or are filtered to.
- Example: "'Add a magnet link … from Home' — I'm already here and there's an
  Add Video button right above it?"

**F20 — Home shelf naming is easy to confuse** — Severity: Medium-Low.
- Location: Home sections (`home.rs:150–350`).
- Problem: "Recently watched" (history) sits above "Recently added"
  (library), while History's heading is "Recently watched" and its list
  heading is "Continue watching" (also Home's hero label). **[observed 01;
  code-verified history.rs:45,114]**
- Recommendation: rename Home's library shelf ("In your library" /
  "Recently added to library") and keep "Continue watching" for one thing.
- Example: "I clicked 'Recently added' looking for the film I watched last
  night."

**F21 — Hero shows raw torrent filenames when metadata is missing** —
Severity: Low.
- Location: Home continue-watching hero (`01-home.png`), History cards.
- Problem: titles render as `Another.Movie.2021.1080p.mkv` with
  `00:30 / 23:20 · Last played 2026-12-22`; "CONTINUE WATCHING" is low
  contrast on the lighter gradient area. **[observed 01]**
- Recommendation: cleaned title when available with filename secondary;
  human date format.
- Example: "The big banner says 'Another.Movie.2021.1080p.mkv' — that's a
  file name, not a movie title."

### F. Settings

**F22 — Default search category offers options Discover does not have** —
Severity: High.
- Location: Settings → Search (`settings.rs:597–628`); Discover tabs
  (`search.rs:19–25`); `AppState::new` (`state.rs:795–802`).
- Problem: Settings offers All/Anime/Books/Games/Movies/Music/Pictures/
  Software/TV while Discover only has All/Anime/Movies/TV Shows/Music.
  Non-video choices are silently ignored on startup (fallback to "all").
  **[code-verified]**
- Recommendation: drive both lists from `DISCOVER_CATEGORIES` with one label
  set ("TV Shows"); drop non-video options.
- Example: "I set my default category to Books, restarted, and Discover
  still shows All with no Books tab."

**F23 — Unsaved-changes indicator ignores all text-field settings; errors are
toast-only** — Severity: High.
- Location: Settings (`settings.rs:1055–1085`; `app.rs:2004–2105`).
- Problem: `dirty = settings_draft != saved settings` only sees toggles and
  chips. Edits to Download folder, Simultaneous downloads, speed limits, Video
  extensions and Region never trigger "Unsaved changes"; Save is always
  enabled; validation errors only appear as top-right toasts with no field
  highlighting. **[code-verified]**
- Recommendation: derive dirty from actual inputs (or autosave/undo); show
  inline errors and focus the invalid field; disable Save when clean.
- Example: "I changed my download folder and clicked Library. Later I hit
  Save for a toggle; the folder was still the old one — my change had
  silently vanished."

**F24 — Settings IA and copy inconsistencies** — Severity: Low.
- Location: Settings tabs vs section headings; Auto-disable description
  (`settings.rs:597, 645–660`).
- Problem: tab "Services" vs heading "Third-Party Services"; "About" holds
  version/license/privacy while "Data" is backup/restore; auto-disable is
  described as acting after "5 failed-search samples" while the real rule is 5
  completed samples. **[code-verified]**
- Recommendation: align names; make the description match behaviour.
- Example: "It says '5 failed-search samples' but it disabled my plugin after
  5 searches, only 4 of which failed."

### G. Player

**F25 — "Back" stops playback and jumps to Home instead of the previous
screen** — Severity: High.
- Location: Player top-left chevron (`player/chrome.rs:261–271`;
  `PlayerAction::Back` → `Command::StopPlayback`, `player/mod.rs:624`;
  `coordinator.rs:1042–1052`).
- Problem: the control is labelled "Back" but stops the stream, restores
  downloads and sends the user to Home regardless of where they came from.
  Escape only exits fullscreen; `s` stops instantly. **[code-verified;
  observed 06/07/08 chrome]**
- User impact: a user peeking at the library or queue loses playback and
  lands on a different screen, having to find the item and restart.
- Recommendation: split "Back" (return to originating screen; keep the
  stream/position available, or pause) from "Stop playback"; remember the
  origin screen.
- Example: "I opened the player from Downloads, pressed Back to check the
  next episode, and the video stopped and Home appeared."

**F26 — Player controls and shortcuts are not self-explanatory** — Severity:
Medium.
- Location: Player bottom bar, top bar, More menu (`player/controls.rs`,
  `chrome.rs`, `menus.rs`). **[observed 06/07/08]**
- Problem: icon-only bottom bar (two similar subtitle/audio icons, "1x"
  speed, sliders settings); stats pills "0/0" and "0 B/s" unlabelled;
  shortcuts (Space, ←/→, ↑/↓, f, s, m, c, n, p) never listed in UI or
  tooltips; "Diagnostics" buried under More. **[code-verified keybindings
  app.rs:73–88]**
- Recommendation: shortcut hints in tooltips/menus plus a "?" overlay; label
  the stats pill.
- Example: "Which of these two icons is subtitles? What does 0/0 mean?"

### H. Plugins page

**F27 — Plugins page is dense and its wording doesn't say what plugins are
for** — Severity: Medium.
- Location: Plugins screen (`search_plugins.rs:675–1010`).
- Problem: subtitle "Extend your application with additional providers and
  integrations." never says Discover/search sources. "Check plugins" and
  "Check for updates" sound identical. The page stacks runtime status, a
  third-party-code warning, install panel, progress, sort, filters, bulk
  selection, and per-row reliability telemetry. **[observed structure;
  code-verified strings]**
- Recommendation: lead with "These plugins supply search results for
  Discover"; add a 3-step setup hint when empty; rename the two check buttons;
  collapse reliability telemetry.
- Example: "Check plugins or Check for updates — which one do I press after
  pasting a URL?"

---

## The 10 biggest usability problems

1. Discover cannot work until the user finds and installs a third-party plugin
   on their own, with no link, catalogue or example anywhere in the app (F5),
   plus a raw Python 3.13+ error (F6). — **Critical**
2. Notification toasts overlay content, covering Discover's search field and
   button and the compact tagline (F4). — **High**
3. Multi-file torrents dead-end in "Awaiting selection" with no primary action
   and no instruction (F10). — **High**
4. History is hidden behind an avatar menu labelled "Local profile" and is
   inconsistent between desktop and compact nav (F1). — **High**
5. Player "Back" stops playback and goes Home instead of returning to the
   previous screen (F25). — **High**
6. Add Video closes and clears the input before validation, losing the pasted
   link and showing only a transient toast (F16). — **High**
7. Settings offers search categories Discover doesn't have and silently
   ignores non-video defaults (F22). — **High**
8. Settings' unsaved-changes indicator ignores every text-field edit and
   validation errors are toast-only (F23). — **High**
9. Library mixes media kinds and source kinds in one tab row, duplicates items
   in two sections, and shows three empty states to new users (F18, F19). —
   **High**
10. Discover result cards have cryptic controls: unexplained "×2",
    untooltipped ⓘ/↗, ambiguous Stream vs Add, developer-style summary line
    (F7, F8). — **Medium/High**

Runners-up: compact navigation hidden in a hamburger (F3), Downloads'
mislabeled "uploaded" stat and raw 0–9 priority (F14), inconsistent naming
across nav/pages (F2, F20).

## Screens where users are most likely to get lost

1. **Discover** — empty plugin wall, Python error, overlay toast, hidden-result
   filters.
2. **Torrent details** — no back/active nav, "Awaiting selection" dead end,
   competing Play/Download/Select controls.
3. **Library** — two taxonomies, duplicated items, three stacked empty states,
   "Your Library" naming.
4. **Plugins** — dense, no priority, two near-identical "Check" buttons,
   unexplained telemetry.
5. **Settings** — "unsaved changes" that misses text fields, tabs vs section
   naming, categories that do not exist elsewhere.
6. **Player** — no nav, icon-only chrome, "Back" has a destructive meaning.
7. **Any screen at < 720 px** — navigation hidden behind an unlabeled
   hamburger / "+".

## Features that are difficult to discover

- History (avatar menu / Home hero link only) — F1.
- Where to obtain search plugins (nothing in the UI) — F5.
- Opening a local video file (only inside the "Add Video" dialog; not on Home
  once content exists) — F17.
- Torrent details screen (only via Downloads → Details or the automatic jump)
  — F13.
- Settings search and category tabs (long page; search field left of the
  tabs).
- Episode list in the player (icon-only, tooltip "Episodes") and "Up next"
  (only at end).
- Player keyboard shortcuts (never displayed) and Diagnostics (inside More).
- Manage plugins shortcut from Discover (small muted text next to "1 of 1
  source enabled").
- Card Details/Description icons on Discover posters (no tooltips) — F8.
- Theme toggle and top-bar search (icon-only, tooltips only).
- Where downloads are saved (only in Settings, never shown at add time).
- Technical details / cancel a stuck add on Torrent details (behind the
  collapsed "Technical details" disclosure).

## User journeys that are unnecessarily complicated

1. **Find and watch something new:** Discover → empty → Plugins → must know a
   plugin URL from outside the app → trust dialog → back to Discover → search
   → wait for content checks → result card → Stream. (Two dead ends and an
   outside-app research step.)
2. **Open a local file:** Add Video (torrent-worded dialog) → Open video
   file… (or drag-drop with no persistent affordance) → player.
3. **Watch one episode from a season pack:** Add Video → Torrent details →
   infer selection → Select episode → Play; or Select all + Download selected
   → wait → Play.
4. **Resume something watched earlier:** Home hero (latest item only) or
   avatar (≠ menu affordance) → History → Continue; Back from player always
   resets to Home.
5. **Change my download folder:** Settings → Downloads tab or search → edit
   text field (no dirty indicator) → Save changes (must remember) → possible
   toast error not tied to the field.
6. **Leave the player to check my library, keep watching:** not possible
   without stopping playback and being sent Home, then re-opening the item.
7. **Cancel a torrent stuck resolving:** Torrent details → expand Technical
   details → Remove (keep files) → confirm dialog.

## Prioritized improvement plan

### P0 — Blocks first-time success

1. **Fix Discover onboarding (F5, F6):** add a "Where to get plugins" link +
   clickable example URL (or bundle a default source); replace the raw Python
   error with an actionable panel (install command, link, "Re-check").
2. **Fix notification placement (F4):** reserve space / never overlay primary
   content; clamp width to the viewport.
3. **Fix the multi-file torrent dead end (F10):** explicit instruction +
   primary "Download all videos" (or pre-select all videos); hide "Deselect
   all" when nothing is selected.
4. **Fix Add Video validation (F16):** keep the dialog and the text on error,
   show inline validation.
5. **Fix Player "Back" (F25):** return to the originating screen, pause and
   keep the stream/position available, keep "Stop playback" separate.

### P1 — High-impact clarity and consistency

6. Expose History in the main navigation (F1) and align compact and desktop
   menus (F3).
7. Align Settings and Discover categories from one list (F22), one label
   ("TV Shows"), drop non-video options.
8. Make Settings dirty-tracking cover every field and show inline errors
   (F23).
9. Simplify Library IA (F18, F19): one axis for tabs, one empty state,
   deduplicate items across Media/Torrent sections.
10. Discover card clarity (F7, F8): label the duplicate badge, add tooltips to
    poster icon buttons, rename Stream/Add with help text, reword the status
    line.
11. Torrent details wayfinding (F11–F13): back affordance/active nav state,
    checkboxes, plain-language selection summary, explain "Up next".
12. Terminology pass (F2, F20, F24): one name per concept; fix the auto-disable
    description.

### P2 — Polish and depth

13. Downloads cleanup (F14, F15): fix "uploaded" → "downloaded", tuck raw
    stats behind "Technical", clarify priority and the "downloading at once"
    counter.
14. Plugins page clarity (F27): explain purpose, rename the two "Check"
    buttons, collapse reliability telemetry, 3-step setup hint when empty.
15. Player discoverability (F26): shortcut hints in tooltips/menus + "?" cheat
    sheet, label stats pill, clearer subtitles/audio icons.
16. Home/History copy and titles (F21): clean titles over raw filenames, human
    date format, higher-contrast "CONTINUE WATCHING" label.
17. Resolving screen copy: remove the promise "playback starts as soon as the
    video is ready" when it only holds for single-video torrents, and offer a
    visible Cancel action.

## What already works well

- Destructive-action confirmations explain consequences precisely and require
  typed confirmation for permanent ones.
- Most icon buttons carry hover tooltips and ARIA labels.
- Empty states exist on every screen.
- Discover skeleton grid and per-result inspection states (Queued / Checking /
  Confirmed / No video) communicate progress well.
- The "Up next" end card with countdown is clear.
- The plugin trust dialog is honest about what runs.

## Implementation status

- **P0 (F5+F6, F4, F10, F16, F25):** planned in
  [`.scratch/first-time-ux-p0/spec.md`](../.scratch/first-time-ux-p0/spec.md)
  and implemented together with automated UI tests. Discover stays plugin-free
  by default: no plugin is bundled, preconfigured, recommended or linked.
- **P1 item 6 (F1, F3):** planned in
  [`.scratch/history-navigation/spec.md`](../.scratch/history-navigation/spec.md)
  and implemented: History is a primary link in the desktop top bar and the
  compact menu, both layouts share the same seven destinations, order and
  `nav.*` ids, selection state is the current screen only, and the Local
  profile menu no longer duplicates History. The compact breakpoint is 1280 px
  so the seven-link top bar never clips the right-side actions.
- **P1 item 7 (F22):** planned in
  [`.scratch/discover-category-consistency/spec.md`](../.scratch/discover-category-consistency/spec.md)
  and implemented: Settings → Search and Discover both render one shared
  `DISCOVER_CATEGORIES` definition (All, Anime, Movies, TV Shows, Music) with
  consistent labels; saved defaults persist across restart; unsupported
  persisted categories are reported and repaired instead of silently falling
  back, and unsupported saves are rejected.
- **P1 item 8 (F23):** planned in
  [`.scratch/settings-dirty-validation/spec.md`](../.scratch/settings-dirty-validation/spec.md)
  and implemented: every editable Settings field (directory, numeric limits,
  text fields, toggles and chips) drives the unsaved-changes indicator and
  enabled/disabled Save button; invalid fields show inline errors beneath
  them and Save focuses/scrolls to the first invalid field; leaving Settings
  with unsaved changes asks to discard; saved values persist across restart.
- **P1 item 9 (F18, F19):** planned in
  [`.scratch/library-ia/spec.md`](../.scratch/library-ia/spec.md) and
  implemented: media category tabs (All, Movies, TV Shows, Anime, Other) are
  separate from the source filter (All sources, Torrents, Local files);
  represented torrents render once as Media cards with their raw rows behind a
  collapsed `Raw torrents (N)` disclosure while torrents without media stay in
  their own section; the first-run Library shows one empty state with Add
  Video and Browse Discover, and source empty panels appear only when that
  source is selected.
- **P1 item 10 (F7, F8):** planned in
  [`.scratch/discover-clarity/spec.md`](../.scratch/discover-clarity/spec.md)
  and implemented: Discover's summary states the plain video-torrent count and
  diagnostic clauses without engine counts or milliseconds; the toolbar shows
  a consistent enabled-source label; duplicate badges read `N uploads` with a
  tooltip, poster icon buttons carry tooltips, Stream/Add are now `Play now` /
  `Add to library` with tooltips and a results hint, and Seeds/Leech are
  `Seeders`/`Leechers` with explanatory tooltips.
- **P1 item 11 (F11–F13):** planned in
  [`.scratch/torrent-details-wayfinding/spec.md`](../.scratch/torrent-details-wayfinding/spec.md)
  and implemented: torrent details has a `Back to Downloads` button and keeps
  Downloads highlighted in the top/compact navigation; file and folder rows
  use checkboxes; the header uses a plain selection summary; the header Play
  target is labelled `Play button uses this`; `Download selected` is primary
  while awaiting selection, header `Play now` streams immediately and the row
  action is `Play this`, each with explanatory tooltips and updated hints.
- **P1 item 12 (F2, F20, F24):** planned in
  [`.scratch/terminology-pass/spec.md`](../.scratch/terminology-pass/spec.md)
  and implemented: Plugins is the single destination name (Settings row and
  nav), the Local profile menu no longer duplicates Plugins/Settings and only
  shows local profile info plus the app version, the top-bar magnifier reads
  `Open Discover search`, Library and History page headings match their nav
  labels, History's list is `Watch history` and Home's library shelf is `In
  your library`, Settings tabs and section headings both read `Services` and
  `Backup & Restore`, and the auto-disable description says completed searches
  with under 30% success.
- **P2 item 13 (F14, F15):** planned in
  [`.scratch/downloads-clarity/spec.md`](../.scratch/downloads-clarity/spec.md)
  and implemented: `uploaded` is now `downloaded`; raw engine stats sit behind
  a collapsed `Technical details` disclosure; queue priority has a visible
  explanation; `More`/`Hide options` has a chevron; the plugin source pill has
  an explanatory tooltip; the toolbar shows `Max N at once` or `K of N slots
  used` counting only downloading torrents; and the `Queued` filter matches
  only rows whose badge is `Queued`.
- **P2 item 14 (F27):** planned in
  [`.scratch/plugins-clarity/spec.md`](../.scratch/plugins-clarity/spec.md)
  and implemented: the Plugins subtitle says plugins supply search results for
  Discover; empty state shows a 3-step setup hint; `Check plugins` is renamed
  `Reload plugins` and both check buttons have distinguishing tooltips; each
  row shows a compact reliability summary whose `Details` toggle expands the
  breakdown (bar, outcomes, latency, last results), collapsed by default.
- **P2 item 15 (F26):** planned in
  [`.scratch/player-discoverability/spec.md`](../.scratch/player-discoverability/spec.md)
  and implemented: control tooltips include their shortcut keys, a top-bar `?`
  button and the `?` key open a Keyboard shortcuts sheet (also reachable from
  More) listing every player shortcut with a Close item, the More menu shows
  trailing `?` and `S` hints, and the network stats pill labels `Peers`,
  `Down` and `Up`.
- **P2 item 16 (F21):** planned in
  [`.scratch/history-titles-copy/spec.md`](../.scratch/history-titles-copy/spec.md)
  and implemented: Home hero, Home history cards and History rows show cleaned
  titles (MediaItem title or `clean_title`) with the raw filename as a
  secondary line, dates read `Last played 14 Nov 2023` via
  `format_human_date`, and the `CONTINUE WATCHING` eyebrow sits on a dark
  `media_scrim(0xCC)` pill for contrast.
- **P2 item 17 (resolving screen copy and Cancel):** planned in
  [`.scratch/resolving-cancel/spec.md`](../.scratch/resolving-cancel/spec.md)
  and implemented: the resolving card explains that single-video torrents
  start automatically while multi-video torrents ask which videos to download
  (no immediate-playback promise), and a visible `Cancel` action stops the
  pending resolution, removes the provisional torrent and returns to
  Downloads without opening Technical details.
- **P2 item 18 (F9):** planned in
  [`.scratch/discover-reveal-model/spec.md`](../.scratch/discover-reveal-model/spec.md)
  and implemented: the separate `Check next results` button and
  `SearchInspectMore` command are gone; the single footer `Show more results
  (N results left)` action reveals the next page and checks its results even
  after the streaming auto-inspection budget, and `Video torrents only` hides
  results without video, unavailable metadata and results not checked yet with
  wording that says so. The summary reports
  `N more results not checked yet`, starts `No video torrents yet` while checks
  are pending, and keeps its status row, `Results not checked yet` empty state
  and reveal footer visible instead of claiming all results were checked.
- **P2 item 19 (F17):** planned in
  [`.scratch/local-video-first-class/spec.md`](../.scratch/local-video-first-class/spec.md)
  and implemented: the Add Video dialog leads with the local-first intro copy
  and a primary `Open local video...` action above an `Or add a torrent`
  section, the Home empty state leads with local video copy and an
  `Open local video...` button, and Home keeps an `Open local video...` header
  action whenever content exists.
- **F3 follow-up (compact Add Video label):** planned in
  [`.scratch/compact-add-video-label/spec.md`](../.scratch/compact-add-video-label/spec.md)
  and implemented: the compact top bar shows a labelled `+ Add` pill with an
  `Add Video` tooltip instead of an unlabeled `+` icon.
- **Post-audit follow-ups (2026-12-23):** planned in
  [`.scratch/anime-series-grouping/spec.md`](../.scratch/anime-series-grouping/spec.md)
  and [`.scratch/library-cleanup/spec.md`](../.scratch/library-cleanup/spec.md),
  and implemented after the audit's prioritized items:
  - Long-running anime batch torrents (for example a 1–1155 episode One Piece
    release with Specials and a Movie) now parse 4-digit, CJK and contextual
    bare/trailing episode numbers, clean batch metadata from the series title,
    prefer Anime for long absolute-numbered series, and fall back to a single
    series collection for any structured-looking batch of 10+ videos. Series
    items no longer inherit the first episode number for untagged extras.
  - Settings → Backup & Restore now offers `Clear library…`
    (`settings.clear_library`) for one-click cleanup of Home and Library:
    it asks for confirmation with exact media/history/torrent counts, clears
    media items, playback history and torrent entries in memory and SQLite,
    cancels pending resolutions and stops playback, keeps downloaded files on
    disk, and is discoverable from Settings search (`clear`, `cleanup`,
    `reset`, `episodes`).
- **Next recommended step (discoverability follow-up, 2026-12-23):** planned
  in
  [`.scratch/add-video-download-location/spec.md`](../.scratch/add-video-download-location/spec.md)
  and implemented: the audit's remaining discoverability note "where downloads
  are saved (only in Settings, never shown at add time)" is fixed with a
  muted `Torrent downloads go to <path>` line (`add_video.download_dir`) in the
  Add Video dialog that reads the live Settings download folder.
- **Prioritized audit items:** all implemented.

- **F5 follow-up (2026-12-24, after `a146c2f`):** planned in
  [`.scratch/discover-plugin-onboarding/spec.md`](../.scratch/discover-plugin-onboarding/spec.md)
  and implemented: Discover's "No sources connected" empty state and the Plugins
  setup panel both show one concrete example of a valid install input — the
  direct link to a plugin `.py` file (`https://example.org/mysite.py`, the
  reserved documentation domain) or that file itself — under the sentence "A
  valid install input is the direct link to a plugin file, or the file itself:".
  Discover's body copy shrank to two facts (what a plugin is, what it does at
  runtime). The example is monospace text, never a link, is never prefilled or
  submitted, and the app still bundles, recommends and links to no plugin
  source, so the audit's "no catalogue and no example URL" complaint is closed
  for *what to paste* while *where to obtain one* stays the user's own choice.

## Re-audit (2026-12-22, after `ef48681`)

Re-checked the current `master` against every finding F1–F27 using fresh
offscreen renders of all 10 screenshot scenes (OCR and visual review for the
compact scenes), source review of the shell, dialogs, Library, Downloads,
Discover, Settings and player, and the local test gate (`cargo fmt --check`,
`cargo clippy --tests`, full `cargo test --no-fail-fast`, screenshot gate).

Result: the prioritized fixes hold in the rendered UI — History is in the main
navigation, compact navigation has all seven destinations, notifications sit in
a reserved band, Discover's summary/actions are plain, local file opening is
first-class, resolving/downloads/plugins/player/settings copy is consistent,
and all F1–F27 behaviours remain covered by automated UI tests.

One residual F3 gap was found and fixed in the same pass: the compact top bar
still rendered Add Video as an unlabeled `+` icon; it is now a labelled `+ Add`
pill with a tooltip (`shell.add_video`), and the compact baselines were
re-seeded.

Non-blocking observations left unchanged:

- Compact secondary top-bar actions (search, theme, profile, menu) stay
  icon-only by design; each has an ARIA label and hover tooltip.
- A single Discover result leaves open grid space because result cards keep a
  fixed 16:9 width; the grid is content-first rather than stretched.
- The Discover results hint (`Play now ... · Add to library ...`) stays
  visible under the summary as intentional help text added for F8.
- Fixture notifications in the screenshot scenes still appear, but inside the
  reserved band above page headings/search instead of covering them.

## Post-audit follow-ups (2026-12-23, after `8b00401`)

Two usability issues surfaced after the re-audit and were fixed:

1. **Large anime batch flooding Library** (`3018bb6`): adding a 1,155-episode
   One Piece release produced 1,000+ cards. Episode parsing now handles 4-digit
   absolute numbers, Chinese `第N集/话/話/回` markers and contextual bare
   numbers; large batches (10+ videos) group as one series; batch metadata is
   stripped from titles. Verified with a synthetic 1,157-file batch regression
   test and against the existing local 1,162-file One Piece media set, which
   resolves to one series group with unique episodes 1–1155 plus 7 extras.
2. **No bulk cleanup for a flooded Home/Library** (`8b00401`): Settings →
   Backup & Restore now has `Clear library…`, guarded by a confirmation dialog
   that reports counts and confirms downloaded files stay on disk. It stops
   playback, cancels pending resolutions, clears media items, history and
   torrent rows from memory and SQLite, and leaves the UI on Home/Library empty
   states after the action. Covered by UI and restart-persistence tests.

Local test gate after both changes: `cargo fmt --check`, `cargo clippy --tests`,
full `cargo test --no-fail-fast`, and the screenshot gate all pass.


## Next recommended step (2026-12-23, after `71f233e`)

The prioritized findings F1–F27 remain implemented and the post-audit fixes
hold. The one remaining unaddressed discoverability note from the original
audit — **where downloads are saved (only in Settings, never shown at add
time)** — was picked as the next step and implemented:

- Add Video now shows `Torrent downloads go to <download_dir>` below the
  torrent input (`add_video.download_dir`, folder icon, label role), reading
  the live Settings download folder so edits in Settings are reflected
  immediately.
- Covered by the Add Video dialog UI test at desktop and 600 px widths; no
  other screen changed, so existing screenshot baselines are unchanged.

Remaining non-blocking observations: icon-only compact secondary actions and
fixture notification banners stay as documented residuals; the fixed-width
Discover card grid and standalone action-hint line were resolved by the
Discover list redesign below.


## Discover list redesign (2026-12-23, after `a146c2f`)

Real use with 90+ plugins showed the Discover page spending too much vertical
space on result cards and stacked status lines, and the source filter not
scaling to large plugin lists. Planned in
[`.scratch/discover-list-redesign/spec.md`](../.scratch/discover-list-redesign/spec.md)
and implemented:

- Results are concise single-row list items (~70 px) with a small thumbnail,
  one title line, one metadata/source/seeders line, inline state/duplicate
  badges and compact actions; the virtualized list still pages as before.
  Confirmed results show a green check icon with a visible `Verified` label
  instead of an unexplained lone tick.
- The failed-sources sentence, long summary and full-width action hint are one
  compact status strip: shortened summary (`44 video torrents found · 31
  unavailable · 240 adult hidden · 3,807 not checked`), a `N sources didn’t
  respond` chip whose tooltip/accessible label carries the source names and
  app-log note, and a small info icon for the Play/Add hint.
- Minimum seeders defaults to **10+** (`DEFAULT_MIN_SEEDERS`); Reset restores
  10+ and `Any` stays available.
- When more than 8 sources are enabled, the filter drawer shows
  `Find a source...` (`search.source_filter_input`) and a bounded scrollable
  chip list with a matching count, so 90+ plugins remain usable.
- The separate centered `Show more results` footer bar is replaced by a
  compact `Show 20 more` action inside the status strip (full count and tooltip
  keep the accessible label), freeing the bottom space for result rows.
- Discover and compact screenshot baselines were re-seeded; UI tests cover row
  compactness/overflow, status-strip layout, default seeders and a 10-source
  filter search.
