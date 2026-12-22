# Design

Motion inventory for every screen (Design Guides, "Motion inventory"). Tokens are from
`crates/typr/src/ui/foundation/motion.rs`. Each line names the tool and the token, or says no motion and why, and
what reduced motion does.

Two kinds of line exist. "Plays" lines are in the running app; they were checked on the macOS host and
by the tests named. "No motion" lines are decisions: the change either has nothing to show or the
movement would cost more than it explains.

## Shell and sidebar

| Change | Motion | Reduced motion | Kind |
|---|---|---|---|
| Sidebar row hover | colour transition, `INSTANT`; rows and their hover controls are transparent until hovered or selected (`glass_hover` under Glass) | instant | plays |
| Window chrome (native traffic lights in a frosted capsule + round sidebar toggle) | `opacity 0 → 1` (`INSTANT`) when the pointer reaches the top-left `6pt` edge, while the sidebar is closed or `Auto-hide window controls` is on; the native lights are handed back to the system (`TitleBarControls::System`) in the same frame | instant | plays |
| Sidebar collapse / expand | none: the panel `visible` snaps; `nsh_base::resizable` does not animate | n/a | no motion |
| Splitter indicator | transparent at rest (`8pt` chrome gutter separates sidebar and `work-pane`); `ring` wash at 35%/55% on hover/drag, `INSTANT` | instant | plays |
| Interface style (`Classic` \| `Glass`) | none: `GlassEffect::Regular` / translucent wash and opaque `chrome` swap in place across chrome, sidebar pills, and frosted panels | n/a | no motion |
| Jump-to opens / closes | dialog `Fade` | none | plays |
| Group count changes | none: a number updating is not motion | n/a | no motion |
| Current row changes | none: the row's own fill changes in place | n/a | no motion |

No fill slides to the current row. A slide needs each row's measured offset, and the sidebar keeps no
row geometry, so it would add a measurement layer for one transition that a fill change already
explains. The line is revisited if the sidebar measures its rows for another reason.

## Dashboard

| Change | Motion | Reduced motion | Kind |
|---|---|---|---|
| Heatmap cell hover | hairline border transition `INSTANT`; `ui::tooltip` fade and scale from `ENTER_SCALE`, `delay 120ms`, `INSTANT` | instant (no transition) | plays |
| Deck progress bars | `ui::progress` fill tone transition `FAST` (`180ms`), determinate width follows layout | instant (no transition) | plays |
| Deck card hover | `surface::interactive_card` fill wash (`card → card_hover`), `INSTANT`; `"Review"` action fades in (`opacity 0 → 1`, `INSTANT`) on hover/`focus_within` when studyable | instant (no transition) | plays |
| Stats strip and heatmap grid cells | none: draw immediately from the snapshot and query result | n/a | no motion |

## Library and card grid

| Change | Motion | Reduced motion | Kind |
|---|---|---|---|
| Tile press | scale to `PRESS_SCALE`, `FAST` | no scale | plays |
| Tile hover | `surface::interactive_card` fill wash (`card → card_hover`) and border colour transition, `INSTANT`; the card does not move | instant | plays |
| Tile quick actions & checkbox reveal | schedule/both-ways fades out (`opacity 1 → 0`, `INSTANT`) while quick actions fade and rise (`RISE → 0`, `INSTANT`, `ease-out`); checkbox fades in (`INSTANT`) | instant opacity, no rise | plays |
| Tile delete button press | scale to `PRESS_SCALE`, `FAST`, through the app's button | no scale | plays |
| Card trashed or empty deck deleted | none: the grid and sidebar rebuild in place | n/a | no motion |
| Tiles arrive on page entry | none: a recycled virtual cell replays whatever plays in it, and the library reads in one frame | n/a | no motion |
| Recycled cell or data tick | none: a recycled cell plays nothing | n/a | no motion |
| Empty library | none: the empty state draws at once, because nothing was awaited | n/a | no motion |

## Deck workspace

| Change | Motion | Reduced motion | Kind |
|---|---|---|---|
| Tile hover (grid, child decks) | `surface::interactive_card` and full-card `tile()` button: colour transition, `INSTANT`; the tile does not move | instant | plays |
| Tile press (grid, child decks) | the same `tile` button: scale to `PRESS_SCALE` | no scale | plays |
| Breadcrumb & deck title hover | `crumb_button` text tone and `inline_heading_button` fill transition, `INSTANT`; no scale | instant | plays |
| Notebook actions & add-card divider reveal | opacity transition, `INSTANT` | instant | plays |
| Selection bar appears / leaves | fade and an `8pt` slide, `FAST`; the bar stays mounted through its exit | appears and leaves at once | plays |
| View switch (grid, list, column, notebook, table) | none: the new view is the answer, and a cross-fade would show two layouts at once | n/a | no motion |
| Filter popover opens / closes | `ui::popover`'s own motion, unchanged: opacity and scale from `ENTER_SCALE`, `INSTANT` | none (no starting or ending style) | plays |
| Row hover (list) | none: hovering only reveals the row's edit and trash buttons, no fill transition | n/a | no motion |
| Row hover (table) | none: the base `data_table` row hover fill is `tokens::hover()`, set with no transition | n/a | no motion |

## Card editor

| Change | Motion | Reduced motion | Kind |
|---|---|---|---|
| Saved / Unsaved badge | none: the word changes in place; a glyph swap would animate a two-word status | n/a | no motion |
| Delete button press | scale to `PRESS_SCALE`, `FAST`, through the app's button | no scale | plays |
| Picture attached | none: the picture is written into the source text as a reference | n/a | no motion |
| Typing | none: a value that updates per keystroke is not animated | n/a | no motion |
| Modal open / close | the dialog's `ModalAnimation`, `FAST` | none | plays |
| Expand / Shrink | none: the editor swaps between modal and full screen in place | n/a | no motion |
| Mode switch (Edit, Split, Preview) | none: editing starts immediately | n/a | no motion |
| Drawer toggle | none: the card info drawer appears and goes in place | n/a | no motion |
| Toolbar / icon press | scale to `PRESS_SCALE` / `PRESS_SCALE_ICON`, `FAST`, through `ui::button` | no scale | plays |

## Study session and review

| Change | Motion | Reduced motion | Kind |
|---|---|---|---|
| Reveal the answer | `review-divider` fades in (`FAST`, `ease-out`); `answer-band` content plays `motion::answer_reveal()` (`Opacity 0 → 1`, `TranslateY SLIDE → 0`, `BASE`, `SOFT_SETTLE`) while `prompt-band` stays mounted and stationary | instant (lands at end) | plays |
| Progress fill advances | width eases over `FAST` (in `ui::progress`) | instant | plays |
| Show answer pressed | scale to `PRESS_SCALE`, `FAST`, through the app's button | no scale | plays |
| Grade pressed | scale to `PRESS_SCALE`, `FAST`, through the app's button | no scale | plays |
| Action row phase swap (`Reveal ↔ Grade`) | `motion::actions_enter()` (`Opacity 0 → 1`, `TranslateY RISE → 0`, `FAST`, `ease-out`) keyed on phase | instant (lands at end) | plays |
| Next card | `motion::card_enter()` (`Opacity 0 → 1`, `TranslateY RISE → 0`, `Scale ENTER_SCALE → 1`, `FAST`, `SOFT_SETTLE`) keyed on `(card, prompt)` | instant (lands at end) | plays |
| Session complete | `motion::summary_enter()` (`Opacity 0 → 1`, `TranslateY SLIDE → 0`, `Scale ENTER_SCALE → 1`, `BASE`, `SOFT_SETTLE`) on `review-summary` with `44pt` success medallion | instant (lands at end) | plays |

## History

| Change | Motion | Reduced motion | Kind |
|---|---|---|---|
| Row arrives | none: rows are read in one frame | n/a | no motion |
| Filter change | none: the list is rebuilt in place | n/a | no motion |

## Settings

| Change | Motion | Reduced motion | Kind |
|---|---|---|---|
| Modal opens and closes | `nsh_base`'s `ModalAnimation::Fade` (`ui::dialog::dialog_modal`) | `ModalAnimation::None` (instant) | plays |
| Left-rail section switch | none: right pane content (`settings-content`) swaps in place | n/a | no motion |
| Switch toggles (`Cloud sync`, `Reverse cards by default`) | thumb translates on `BASE` (`240ms`, in `ui::switch`) | instant (no transition) | plays |
| Segmented toggle change / press (`Theme`, `Scheduler`) | `INSTANT` (`120ms`) color and transform transitions with `PRESS_SCALE` (`0.97`, in `ui::toggle`) | instant colors, no scale | plays |
| FSRS-5 fields expand / collapse | none: FSRS-5 rows mount or unmount in place when `Scheduler` switches | n/a | no motion |
| Save confirmed | none beyond the control's own state (`Apply` / status updates in place) | n/a | no motion |

## Trash

| Change | Motion | Reduced motion | Kind |
|---|---|---|---|
| `Empty trash` confirmation dialog | `nsh_base`'s `ModalAnimation::Fade` (`ui::dialog::dialog_dismissed`) | `ModalAnimation::None` (instant) | plays |
| `Restore` row removal | none: restored card row leaves in place when the snapshot updates | n/a | no motion |

## Keymap panel and palette

| Change | Motion | Reduced motion | Kind |
|---|---|---|---|
| Panel or palette opens and closes | `nsh/base`'s `ModalAnimation::Fade` (both open inside `ui::dialog`) | `ModalAnimation::None` (instant) | plays |
| Rows narrow as the user types | none: results update in place | n/a | no motion |

## Embeds and markdown

| Change | Motion | Reduced motion | Kind |
|---|---|---|---|
| Embed block loads its text | none: the block's text is read from the library in one frame, so a skeleton would show for no frame | n/a | no motion |

## Diagnostics and transfer

| Change | Motion | Reduced motion | Kind |
|---|---|---|---|
| Import or export in flight | none: the result line states the outcome when it arrives | n/a | no motion |
| Result line appears | the toast's own entrance and exit from `nsh/base` | the platform's | plays |

## Shared controls and overlays

`ui::dialog` plays in the running app across Jump-to, the Editor modal (`dialog_guarded`), the Settings modal (`dialog_modal`), the Empty trash confirmation dialog (`dialog_dismissed`), and the shortcut panel. `ui::progress` and `ui::tooltip` are live in Study (Phase 4) and Dashboard (Phase 6), alongside `crates/typr/tests/ui_gallery.rs`.

| Change | Motion | Reduced motion | Kind |
|---|---|---|---|
| Progress indicator updates | tone fill colour transitions at `FAST` (`180ms`, via `transition_all`); determinate width follows `nsh_base::progress` layout directly (no width motion) | instant (no transition) | plays |
| Tooltip shows and hides | `transition_all` fade and scale from/to `ENTER_SCALE` at `0.0` opacity, `INSTANT` (in `ui::tooltip`) | instant (no transition) | plays |
| Centered, modal, and confirmation dialogs open and close | `nsh/base`'s `ModalAnimation::Fade` (in `ui::dialog`) | `ModalAnimation::None` (instant) | plays |

## Elements

A surface `nsh/base` already ships is built from it, wrapped in `crates/typr/src/ui` so a page or app component imports
the app's module and not the base crate (`tests/tokens.rs` refuses `use nsh_base::` in either). The
base element owns the keyboard model, the states it reports and what a screen reader hears.

| Screen | Built from | Where |
|---|---|---|
| Command palette | `nsh/base`'s `command` | `ui/components/command.rs`, drawn for `Mode::Palette` |
| Shortcut panel | the same `command`, with the run action hidden and the field kept; `keymap::shortcuts_panel` omits the duplicate title and uses `"Filter shortcuts"` inside Settings → Shortcuts | `ui/components/command.rs`, `pages/keymap.rs` |
| Settings modal | two-pane `dialog_modal` (`820pt` max width, `540pt` min height clamped to `85vh`) with a `214pt` rail (`settings-rail`) of `20×20` gradient category badges and `560pt` max-width inset-grouped card pane (`settings-content` on `settings-detail`) over `switch`, `toggle_group` (`Theme` + `Interface style: Classic \| Glass`), `input`, `select`, and `shortcuts_panel` | `ui/components/dialog.rs`, `ui/components/rows.rs`, `pages/settings.rs` |
| Trash screen | centered `reading_max_width()` (`708pt`) `record-row` list, deck `badge`s, `Restore` and `Empty trash` actions, and `dialog_flush_dismissed` confirmation modal with `dialog_footer` (`Cancel` + `Esc` keycap, `Variant::Danger` `Destroy`) | `pages/trash.rs`, `ui/components/dialog.rs` |
| Review history | `table` with four columns | `ui/components/table.rs` |
| Sidebar decks | `tree`, folding through the element's own expansion | `ui/components/tree.rs` |
| Settings toggles and checks | `switch` and `checkbox` | `ui/components/switch.rs`, `ui/components/checkbox.rs` |
| Deck and view pickers | `select`, `tabs` | `ui/components/select.rs`, `ui/components/tabs.rs` |
| Card text fields | `input` | `ui/components/input.rs` |
| Card source, embeds | `editor`, `text_view` | `ui/components/editor.rs`, `ui/components/text_view` |
| Dialogs, menus, popovers, toasts | `dialog`, `menu`, `popover`, `toast` | `ui/components/dialog.rs`, `ui/components/menu.rs`, `ui/components/popover.rs`, `ui/components/toast.rs`, `ui/components/status.rs` |
| Progress indicators and tooltips | `progress`, `tooltip` | `ui/components/progress.rs`, `ui/components/tooltip.rs` |
| Deck header | `28pt` bold title, Lucide `House` home breadcrumb and `ChevronRight` separators, `Search cards` with trailing `/` keycap, toolbar and centered `ToggleVariant::Segment` view tabs | `components/deck_header.rs` |
| Filter & Sort popover | `popover` over `select` and `input` | `components/filter_popover.rs` |
| Child decks | tiles with a `2pt` stacked rim | `components/child_decks.rs` |
| Selection bar | the app's buttons in a floating pill | `components/selection_bar.rs` |
| Card table | base `data_table` with sortable columns (virtualised) | `ui/components/data_table.rs`, `pages/table.rs` |
| Dashboard | `surface` stat cards, `select` year picker, `tooltip`-wrapped heatmap cells, `progress` bars, `badge` counts, and `tile` / `button` deck actions | `pages/dashboard.rs` |
| Buttons, icon buttons, dashed cards, and tiles | `button` under the app's props (`Variant::{Default,Inverted,QuietDestructive,Destructive,Danger,Ghost,OnInverted}`, capsule geometry, `disabled_surface`/`disabled_foreground` without half-opacity) | `ui/components/button.rs`, `ui/components/surface.rs` |
| Application menu | `nsh_core::element::desktop::set_application_menu` with reactive `MenuState` (`typr`, `Edit`, `View`, `Study`, `Cards`, `Window`, `Help`) and `When::NotEditing` single-key shortcuts | `shell/menu.rs`, `shell/mod.rs` |

Hand-built, and why:

| Element | Why it is not a base element |
|---|---|
| `Keycap` (`ui/components/status.rs:53`) | The base crate has `keys.rs`, which reads and binds keystrokes but draws no keycap: a chord is a bordered name with the app's radius and type. |
| `list_row` (`ui/components/rows.rs`) | The base `listbox` is a selection model; a sidebar row is a label with a chosen state the app owns. |
| `badge`, `status_line` | A count and a state are text with the app's tokens, not controls. |
| `Separator`, `Surface` (`ui/components/separator.rs`, `ui/components/surface.rs`) | Layout hairlines and card containers built from views with the app's tokens and `elevation::card`, not interactive controls. |

## Appearance, without pictures

Appearance is checked by the styles a screen resolves to, not by captured images. `tests/appearance.rs`
renders every screen in the light and the dark appearance and reads `screen().span_style(..)`: the same
text keeps its font size and weight, and its colour is the theme's for that appearance, so the two
differ. The library is read through `typr::shell::shell`, the same function the app draws it with, so
there is one library screen and the pass cannot be aimed at a copy. `tests/tokens.rs` refuses a
spacing, type, radius or colour literal in a screen.

The app can be reviewed in both appearances from inside it: Settings → Appearance → Theme offers System,
Light and Dark, stores the choice in the library's `theme` setting, and the window follows that setting
rather than `nsh.json`'s `appearance`. `the_first_frame_is_the_stored_theme` proves the first frame already
draws in the stored theme.

### Review on the macOS host, 1920 × 1080 pt, light and dark

Run for `settings-appearance` with `nsh test nsh.json --target macos` and `app.setViewport(1920, 1080)`, on the
library, the editor, the study session and settings, with `theme=light` and `theme=dark` stored (so the stored
theme, not the desktop's, drew each). The host's default window is phone-sized; the app's own window default is `960 × 1280` (`bin/typr_nsh.rs`, `tokens::window_size()`).

| Group | Verdict |
|---|---|
| Colour and surfaces | passed: tokens only, both appearances balanced, the stored theme wins over the desktop's, a change in Settings repaints the whole window in the same frame |
| Radius, typography, spacing | passed on the four screens; no mid-word breaks at 1080p |
| Theme control | fixed: side by side it left the window and broke labels mid-word at 390 pt, so it is stacked |
| Reduced motion | fixed: the toggle thumb slid regardless; it now jumps. Button and tile press already branched |
| Alignment, layout | per screen. Editor: **fixed in Phase 5** (see the Editor (Phase 5) row); settings: **resolved in Phase 7** (two-pane Settings modal capped at `settings_modal_width()` `820pt` and `settings_content_max_width()` `550pt`); study: **fixed in Phase 4** (and refined for `720×520` in Phase 7) |
| Study (Phase 4) | passed on the frames viewed (1920 × 1080: cram prompt and revealed, diagram prompt and revealed, light and dark, plus one done summary and one cram summary; 960 × 640: cram prompt light, cram revealed dark, diagram revealed light, done summary light): the card is one column about 708 pt wide (814 px of margin each side in a 2576 px view of the 1920 pt window), top-anchored under the header, canvas a step off the card, keycap hints under the buttons; no card in the top-left, no clipped text, no blank frame. The other captured frames were not opened |
| Editor (Phase 5) | passed on real-app captures taken after the even-split change, each opened and looked at (`.superpowers/sdd/2026-12-08-mochi-ui-phase-5-card-editor/screens/`): modal, modal with the info drawer, modal on a 60-paragraph card, full screen and Column inline, at 1920 × 1080 and 960 × 640, light and dark (20 frames). The modal is 780 pt over the dimmed grid and stays inside 85% of the window on the long card, which scrolls inside; the toolbar is compact and not stretched; the info drawer is 280 pt and inside the modal (a first capture showed it clipped out, fixed by letting the panes shrink with `min_w_0`); Split starts at 50/50 and the source soft-wraps, so long lines do not clip; full screen is a centred column about 708 pt wide with the drawer beside it; Column shows the editor inline with Expand and no Close. Even split is asserted headlessly for the modal, full screen and Column inline at 1920 × 1080 (`tests/shell.rs`), not at 960 or 390. At 960 × 640 the modal with the drawer open is taller than the 85% cap, so `Attach image…` and the end of the history sit below the fold inside the modal's scroll, and in Column the header and the toolbar wrap to two rows. With the drawer open at 1920 the source is about 225 pt and the toolbar wraps to two rows (wraps, nothing clips) |
| Editor (Phase 5), 390 pt | viewed in light only (modal, modal with drawer, modal on the long card, full screen, Column). **Modal alone: usable**, with the header wrapped to three rows and a narrow source beside the preview. **Modal with the drawer open: broken**, the source collapses to a sliver, the preview label and cards squeeze to a few points wide and the toolbar buttons overlap the drawer's headings. **Full screen: broken**, the panes run past the window edge and the preview breaks mid-word into single letters. **Column: the editor is not on screen**, only the card list shows. Not fixed; the same minimum-window finding as the row below. Dark at 390 pt was not captured |
| Editor (Phase 5), known limits | Column's find-in-card row was removed (the card pane is now an editor); an inline editor remounts when the snapshot changes, so the caret is lost; the modal is capped at 85% of the overlay; the Escape guard window is 100 ms (`escape_outcome`); the `1.8` line-height is not applied (`ui::editor` has no line-height prop); the modal has no `ENTER_SCALE` entrance; `Hide text` does not wrap a selection; the `s` Save and rectangle bindings stay unwired. New token: `diagram_min_height` 300 pt (the diagram editor's minimum height) |
| Dashboard (Phase 6) | passed on real-app captures taken after the row-alignment and wrap fixes, each opened and inspected (`.superpowers/sdd/2026-12-11-mochi-ui-phase-6-dashboard-heatmap/screens/`): fresh empty library (`Flashcards` and `Notes` at `0/0 learned`, `No reviews yet`, disabled `Review`/`Study new`) and seeded library (18 reviews today, 89% recall, 9 due, 3 new, 6-day streak, 354 reviews across levels `0..=4`, 5 decks), in Light and Dark at `1920 × 1080` and `960 × 640`. At `1920 × 1080`, all 4 stat cards sit on one row, all 53 heatmap weeks (`Jan`–`Dec`) and the `Less`–`More` legend fit inside the centered `960pt` column, and deck cards in the same row match height with aligned progress bars and learned counts (first capture showed badge-less `Empty deck` shorter than `Biology`/`History`; fixed with `.h_full().justify_between()`). At `960 × 640`, 3 stat cards fit on row 1 with `Current streak` wrapping cleanly to row 2, and the heatmap scrolls horizontally inside `heatmap-scroll` without overflowing the card |
| Dashboard (Phase 6), 390 pt | viewed in Light and Dark, empty and seeded, with the 240 pt sidebar open (`150 pt` left for the dashboard pane). A first capture showed the `Less…More` legend overflowing the left edge of the Activity card; fixed with `.flex_wrap()` on the legend and `.min_w_0()` on the Activity title row so the legend wraps cleanly inside the card. With the 240 pt sidebar open at `390 pt`, the `180 pt` `stat_card_min_width()` cards and single-span `354 reviews in 2026` / `195 reviews in 30 days` strings still clip at the right window edge (the same minimum-window limit as Editor and Settings; standalone `390 pt` without the sidebar is verified within bounds in `tests/dashboard.rs`) |
| Minimum window size | **resolved in Phase 7**: desktop `min_window_size()` is enforced at `720 × 520` (`WindowAttributes.min_size` in `shell/mod.rs`); see the Phase 7 audit table below for `720 × 520` verification across all screens (replacing earlier un-designed `390pt` phone-width captures) |
| Hover, pressed, focus rings | not checked in pictures (a still shows none); `desktop.test.tsx` covers hover and press |
| Sidebar footer (`sidebar-restyle`) | passed at 1920 × 1080 and 390 × 600, light and dark: the state row is the foot of the column under one hairline, the dot is visible on both backgrounds, nothing is pushed out of the short column; the dot is a second cue beside the text and the tone |
| Settings rows (`settings-rows-layout`) | **superseded in Phase 7**: replaced by the two-pane `dialog_modal` (`settings-modal`) with a `200pt` left rail (`Account`, `General`, `Review & FSRS`, `Shortcuts`, `Import & Export`, `Library & Diagnostics`) and `550pt` right content column; at `960×640` and `720×520` rows wrap controls cleanly and the modal clamps to `85vh` |
| Settings, long paths | **resolved in Phase 7**: Library & Diagnostics paths wrap at path/hyphen boundaries across multiple lines with `Show in Finder` right-aligned beneath across `1728×1080`, `960×640`, and `720×520` |
| Settings at 390 pt | **superseded in Phase 7**: `720 × 520` is the enforced desktop minimum (`Settings` modal fits cleanly with its `200pt` rail and scrollable content pane) |
| 1920 pt capture | an earlier run found the host window capped at this Mac's 1728 pt width, so a 1920 pt viewport cropped the right edge and 1728 × 1080 was used. The Phase 4 captures at `setViewport(1920, 1080)` measure 3840 × 2160 px (2×, so 1920 × 1080 pt) with the right edge in frame; `setViewport(960, 640)` measures 1920 × 1280 px (2×) |
| Accessibility | names and roles of the three theme choices are asserted in `tests/a11y.rs`; a screen reader, announcement order and focus order on the host were not run |

The hover wash and the press scale are the exception that needs a picture, because the headless driver
keeps no view style and cannot take one. `desktop.test.tsx` hovers a button on the macOS host and asserts
the screenshot changed, and skips that step where the app opens as a phone. The half-point colours and
the state roles are unit-tested in `ui/components/button.rs`, where they need no reactive runtime.

### Review on the macOS host, 960 × 640 pt, light and dark (Mochi Phase 1)

Run on the macOS development host (`nsh test --target macos`) against a throwaway `TYPR_DATA_DIR` at the `960 × 640` visual audit viewport (whereas the `bin/typr_nsh.rs` / `tokens::window_size()` default is `960 × 1280`) with Light and Dark toggled in Settings → Theme, inspecting captures of Settings, the Library, the centered Command palette (`⌘K`), and the Card editor, alongside
`tests/desktop.test.tsx`, `tests/appearance.rs`, `tests/ui_theme.rs`, and `tests/ui_gallery.rs`.

| Group | Verdict |
|---|---|
| Colour and surfaces | passed: Light and Dark Mochi tokens render with crisp contrast across `card`, `modal`, `modal_backdrop`, recessed `input`, `button_surface`, `primary`/`destructive` fills, `tag_surface` badges, `kbd_surface` keycaps, `1pt` hairlines, and `elevation::{card,button,popup}` shadows; switching Light/Dark in Settings repaints the window cleanly |
| Radius, typography, spacing | passed at `960 × 640`: `radius` (`6pt`) on buttons/inputs/sidebar rows, `radius_card` (`8pt`) on Settings card and centered Command palette, `radius_kbd` (`4pt`) with `2pt` bottom lip on keycaps, pill `Badge`s, and `16pt` Lucide sidebar icons align without mid-word breaks |
| Hover, pressed | passed: `tests/desktop.test.tsx` (`a button answers the pointer where there is one`) verified pointer hover screenshot change on `New card` on `--target macos`; `PRESS_SCALE` / `PRESS_SCALE_ICON` and `reduce_motion()` branches are verified in `tests/ui_button.rs` and `tests/ui_gallery.rs` |
| Phase 1 primitives & pending layout (Phases 2–7) | `Variant::Inverted`, `IconButton`, `DashedCard`, `Tree` badges, `Progress`, and `Tooltip` are verified in `tests/ui_gallery.rs` and live in Dashboard/Study/Workspace/Settings/Trash; historical Phase 1–6 pending items are resolved in Phase 7 below |

### Review on the macOS host — Phase 7 final audit (`1728 × 1080`, `960 × 640`, `720 × 520`, Light and Dark)

Run on the macOS development host via `nsh test nsh.json --target macos` against a seeded throwaway `TYPR_DATA_DIR` with long path wrapping (`/Users/nick/.../seed-template-very-long-directory-name-for-path-wrapping-audit` → `audit-library-long-path-check`) across **132 screenshots** (22 screens × 3 viewports × Light & Dark), plus headless accessibility (`tests/a11y.rs`), appearance (`tests/appearance.rs`), token hygiene (`scripts/check-tokens.sh`, `tests/tokens.rs`), and host pointer interaction (`tests/desktop.test.tsx`). Every screenshot was opened and visually inspected via `read_file` against the `nsh-design-guides` Finishing and Accessibility checklists; defects found on the first pass were fixed in code and re-captured to prove the fix.

| Screen / Check | `1728 × 1080` (L/D) | `960 × 640` (L/D) | `720 × 520` (L/D) | Notes & Pixel-Audit Fixes |
|---|---|---|---|---|
| `Dashboard` (Home) | Pass | Pass | Pass | 4 stat cards in 1 row at `1728`/`960` (scroll/wrap clean at `720` in 2×2 grid); heatmap legend and deck progress bars aligned with crisp Light/Dark contrast |
| `Deck Workspace` (`Grid`, `List`, `Notebook`, `Table`) | Pass | Pass | Pass | Toolbar wraps cleanly onto 2 rows at `720×520`; `Table` truncates secondary text with ellipsis without horizontal overflow |
| `Deck Workspace` (`Column`) | Pass | Pass | Pass | **Fixed during audit:** initial captures clipped/hid the right-pane `info()` footer (`animals`, `vocab`, `Due`, `Ask both ways`) off the window bottom at `960×640` and `720×520` and squeezed the `50/50` inline editor. Added `.min_h_0().min_w_0()` down `shell/mod.rs` + `column.rs`, `column_list_width_for` (`220pt` when `< 900pt`), `editor_narrow_source_min_height()` (`120pt`) stacked split when `< 320pt`, and `column_reading_scrolls_info` (`viewport_height < 600pt`) so `info()` stays visible at `1728×1080` / `960×640` and scrolls cleanly inside `reading()` at `720×520` |
| `Card Editor` (Modal & Full-screen) | Pass | Pass | Pass | Modal (`780pt` capped at `85vh`) and Full-screen editor (`reading_max_width` `708pt`) stay centered without toolbar overlap or text clipping in Light and Dark |
| `Jump-to` (`⌘K`) | Pass | Pass | Pass | Centered `600pt` (`jump_to_max_width`) command dialog displays Decks, Cards, Commands, and footer keycaps (`↑↓`, `↵`, `Esc`) within all 3 viewports |
| `Review` + `Review Done` | Pass | Pass | Pass | **Fixed during audit:** at `720×520`, fixed `320pt` card min-height and `48pt` top buffer pushed keycap hints (`Space` / `F` / `J` / `R` / `Esc`) off the bottom. Added `review_card_min_height_for` (`220pt` when `< 600pt`) and `review_top_buffer_for` (`16pt` when `< 600pt`) in `tokens.rs` + `pages/study.rs`; card, `Show answer`, `Forgot`/`Remembered`, and keycaps fit cleanly above the fold |
| `Settings Modal` (`Account`, `General`, `Review & FSRS` + FSRS-5 expanded, `Import & Export`, `Library & Diagnostics`) | Pass | Pass | Pass | Two-pane `dialog_modal` (`820pt` × `540pt` clamped to `85vh`) uses reactive `tokens::modal`, `200pt` rail, and `550pt` scrollable content pane. FSRS-5 expanded (`Target retention (%)`, 19 weights, `Apply`, `Reset to defaults`) scrolls cleanly; long `Database`/`Attachments`/`Logs` paths wrap cleanly without clipping across all viewports; transient frame crop on `15b` at `960×640-light` re-captured clean |
| `Settings → Shortcuts` | Pass | Pass | Pass | **Fixed during audit:** `Settings → Shortcuts` previously duplicated `"Shortcuts"` + `"Keyboard shortcuts"` and showed `"Run a command"`. Added `keymap::shortcuts_panel` (omitting the nested heading and using `"Filter shortcuts"`) |
| `Trash` + `Empty trash` dialog | Pass | Pass | Pass | Centered `708pt` `record-row` list shows card title, deck badge, `Deleted YYYY-MM-DD HH:MM`, and `Restore`; `Empty trash` opens centered `dialog_dismissed` confirmation (`Destroy 3 cards? This cannot be undone.`) with `Cancel` and `Destroy` |
| Accessibility & Keyboard (`tests/a11y.rs`, `tests/appearance.rs`, `tests/desktop.test.tsx`) | Pass | Pass | Pass | Headless checks verify accessible roles/labels/keyboard navigation across Settings (all 6 sections + Escape/Arrow/Tab), Trash (`Empty trash`, `Restore`, confirmation Escape dismissal), Light/Dark `sidebar_bg`/`modal`/`foreground`/`badge`/`timestamp` resolution, and macOS host hover/modal Escape (`tests/desktop.test.tsx`) |

### Review on the macOS host — Post-Design-Review audit (`1440 × 900` Light/Dark and `720 × 520` Light)

Verified on branch `2026-12-13-design-review` after Tasks 1–9 via:
- `bash scripts/check-tokens.sh` (exit `0` across all 33 screen files and `crates/typr/src/ui/*.rs`)
- `cargo clippy --all-targets -- -D warnings` (exit `0`)
- `cargo test` (**1,018 passed, 0 failed, 0 ignored** across 42 test suites in `typr` and `typr-core`, including WCAG 2.1 contrast assertions in `tests/ui_theme.rs` and `When::NotEditing` menu checks in `tests/shell.rs`)
- `nsh test tests/desktop.test.tsx --target macos` (**5 passed, 0 failed**)
- **42 macOS host screenshots** captured via `nsh test nsh.json --target macos` into `/tmp/typr-review-after/` against seeded throwaway `TYPR_DATA_DIR` libraries (nested `Languages -> Spanish, Japanese` + leaf `Anatomy`, 2 trashed cards, 2026 heatmap history + 6-day streak, due & new cards, tall multi-paragraph card, and a `0 due / 0 new` library), every PNG opened and inspected via `read_file`
- Live focused `typr_nsh` macOS application menu bar and real `NSEvent` typing check via `System Events` (`osascript`)

#### Chrome, contrast, layout, and menu notes

- **Full-height titlebar-less chrome (`shell/mod.rs`, `components/sidebar.rs`, `pages/study.rs`):** `TitleBarStyle::Hidden` with `sidebar_bg` + right divider and Study `review_backdrop` extending continuously to `y = 0` in both Light and Dark; live `Theme` toggle (`Light ↔ Dark`) repaints the `title_bar().top` band cleanly in place; collapsed `faux-unhide-sidebar` clears macOS traffic lights at `title_bar().left`.
- **WCAG 2.1 contrast & non-opacity disabled states (`theme.json`, `tokens.rs`, `button.rs`, `toggle.rs`, `switch.rs`):** All text roles meet `≥ 4.5:1` (`muted-foreground` light/dark spread `<= 2.0`) and active indicators/tracks meet `≥ 3:1`, as do the borders of inputs and unticked boxes (`control-border`; `border` only separates areas); disabled controls use `disabled_surface` + `disabled_foreground` with zero elevation and zero `opacity(0.5)`.
- **Unified primary CTA (`Variant::Inverted`) & quiet negative/on-inverted actions (`selection_bar.rs`, `pages/`):** Zero `Variant::Primary` calls remain in screen modules; `Study new` promotes to `Variant::Inverted` only when `due_today == 0 && new_available > 0`; `Forgot` uses `Variant::QuietDestructive`; `selection_bar.rs` uses `Variant::OnInverted`.
- **Aligned spines, centered segments & `28pt` editor header (`rows.rs`, `tree.rs`, `sidebar.rs`, `toggle.rs`, `select.rs`, `editor/mod.rs`):** `Local Library`, `Archived`, `Settings`, and `Trash` share one icon-center and label-start spine with trailing badges (`Local`, `2`) inside `list_row()` press targets; conditional `Tree` disclosure lane aligns sibling folder (`Languages`) and leaf (`Anatomy`) decks; `Views` omits `0`; `ToggleVariant::Segment` centers icon-only glyphs inside distinct `segment-track` / `segment-selected` fills; `Split` editor separates `Preview` from the splitter (`pr_3` / `pl_3`) with uniform `28pt` header controls (`Select`, `ToggleGroup`, `Save`, `IconButton`).
- **Two-band review card & narrow `720 × 520` framing (`pages/study.rs`, `pages/dashboard.rs`, `deck_header.rs`):** Fixed `prompt-band` / `review-divider` / `answer-band` keeps prompts vertically stationary on reveal and expands downward cleanly on tall multi-paragraph cards at `1440×900` and `720×520`; progress bar aligns with card edges; at `720×520`, `snapped_heatmap_width` stops cleanly before `Jul` without mid-glyph clipping and `search_min_width` (`140pt`) keeps `Search cards` + `/` keycap unclipped.
- **Native macOS application menu (`shell/menu.rs`):** Focused `typr_nsh` exposes `typr`, `Edit`, `View`, `Study`, `Cards`, `Window`, and `Help` with live reactive `enabled` state updates across Library, Editor, and Study. Real OS `keystroke` events inside focused `Search cards` (`AXTextField`: `"qnc"`) and `Card source` (`AXTextArea`: `"shncfj/sh"`) insert characters cleanly without bare-key shortcut hijacking (note: `nsh test`'s synthetic `app.keyboard.press` bypasses native AppKit text editing on `--target macos`, whereas `app.type`, `Headless`, and real `typr_nsh` OS events all respect `When::NotEditing`).

| Screen / State | `1440 × 900` Light | `1440 × 900` Dark | `720 × 520` Light | Verified Highlights |
|---|---|---|---|---|
| `Dashboard` (`0 due / 7 new` & `3 due / 4 new`) | Pass | Pass | Pass | Full-height `sidebar_bg` + divider to `y = 0`; disabled `Review` (`disabled_surface`/`disabled_foreground`), singular `Variant::Inverted` `Study new` (or `Review` when due > 0); aligned `Languages` folder + `Anatomy` leaf + footer spine (`Trash 2`), no `Views 0`; `720×520` heatmap stops cleanly at `Jun` with zero `Jul` clipping |
| `Deck Workspace` (`Grid`, `Spanish`) | Pass | Pass | Pass | Centered icon-only view switcher with distinct track vs active pill; `Search cards` with trailing `/` keycap; Lucide `ChevronRight` breadcrumbs; at `720×520`, `Search cards` + `/` renders unclipped |
| `Card Editor` (Modal `Split`) | Pass | Pass | Pass | Symmetric gutter between vertical splitter and `Preview`; `28pt` aligned header controls (`Select`, `ToggleGroup`, `IconButton`, `Save`, `×`); crisp Light/Dark surfaces |
| `Study` (Prompt, Revealed, Tall Multi-Paragraph) | Pass | Pass | Pass | Full-height `review_backdrop` to `y = 0`; card-aligned progress bar; centered prompt/answer in reserved bands with zero shift on reveal; `Show answer` & `Remembered` `Variant::Inverted`, `Forgot` `Variant::QuietDestructive`; tall 5-paragraph/4-section card expands downward without clipping or divider overlap |
| `Settings` (`General`, `Review & FSRS`, Live Toggle) | Pass | Pass | Pass | Distinct `System \| Light \| Dark` and `Fixed \| FSRS-5` segment contrast; readable `switch-off` tracks; live Light→Dark toggle repaints `sidebar_bg`, `title_bar().top`, and `work_area` cleanly without stale strip |
| `Trash` (`2` cards) | Pass | Pass | Pass | `Trash` `2` badge inside footer row press/selection fill; `Empty trash` (`Variant::Destructive`) and `Restore` actions aligned on `reading_max_width` spine |
| `Due today` (`0 due / 7 new`, `3 due`, `0 due / 0 new`) | Pass | Pass | Pass | `0 due / 7 new` aligns empty state + `Review new 7` on spine; `3 due` lists cards with `Review due 3`; `0 due / 0 new` renders quiet empty state with disabled `Cram` and no review CTA |
| `Jump-to` (`⌘K`) & `Collapsed Sidebar` | Pass | Pass | Pass | `⌘K` modal fits cleanly across all viewports; collapsed `Show sidebar` control sits at `title_bar().left` clearing traffic lights |
| `macOS Menu Bar` (`typr_nsh` + `System Events`) | Pass | — | — | `typr`, `Edit`, `View`, `Study`, `Cards`, `Window`, `Help` present with reactive `enabled` states and shortcuts; real OS typing in `Search cards` (`qnc`) and `Card source` (`shncfj/sh`) unhijacked |

### Review on the macOS host — Nex Visual Design (`Light` / `Dark` × `Classic` / `Glass`)

Verified after adopting the `huacnlee/nex` design system (`Classic` default, opt-in `Glass` toggle persisted in `SettingKey::InterfaceStyle`):
- `bash scripts/check-tokens.sh`: exit `0`
- `cargo clippy --all-targets -- -D warnings`: exit `0`
- `cargo test`: **1,020 passed, 0 failed** across 42 test suites (`typr-core` + `typr`), including WCAG 2.1 contrast assertions (`tests/ui_theme.rs`), size/radius assertions (`tests/ui_size.rs`), `InterfaceStyle` persistence (`tests/settings.rs`), and Light/Dark appearance checks (`tests/appearance.rs`)
- `nsh test tests/desktop.test.tsx --target macos`: **5 passed, 0 failed**
- Isolated `TYPR_DATA_DIR` macOS host captures inspected via `read_file` across Dashboard (Home), Deck Grid, Card Editor (Split), Jump-to (`⌘K`), Settings (`General` + `Review & FSRS`), and Trash in **Light Classic**, **Dark Classic**, **Dark Glass**, and **Light Glass**.

#### Audit fixes & design summary

- **Merino palette & WCAG contrast (`theme.json`, `ui_theme.rs`):** Light (`#f6f7f9` chrome/sidebar, `#ffffff` pane/card, `#f2f3f6` settings detail, `#e2e5e9` border) and Dark (`#0c0e11` chrome, `#131519` sidebar, `#0d1117` pane, `#1e2023` card/popover, `#282c32` `chart-1` heatmap empty cell, `#2e3135` border), with `#0969da`/`#1c6be0` accent blue, `#b31d28`/`#cc292d` solid danger capsules, and WCAG-verified `muted-foreground` (`#596068`/`#8b9198`).
- **`8pt`-inset rounded work pane (`shell/mod.rs`, `tokens.rs`, `elevation.rs`):** `work-pane` (`radius` `8pt`, `pane-border`, `elevation::pane_edge`) sits inside `work-area` (`work_area_top_inset` = `bar.max(pane_inset)` so macOS traffic lights and top drag strip never overlap workspace headers, aligned horizontally with sidebar `Jump to…`).
- **Capsule controls, frosted popovers & inset-grouped Settings (`ui/components/`, `pages/settings.rs`, `glass.rs`):** Capsule buttons/segmented controls/search pills/sidebar selections (`28pt` `ToggleGroup` height with `px(7.0)` icon-only segments so `deck_header` stays one row at `960pt`, `12pt` left tree padding matching the `48pt` footer spine), `10pt` flat cards, `12pt` frosted popovers/Jump-to/dialogs, `36×20` switches, borderless `value + ⌃⌄` select triggers, `214pt` settings rail with `20×20` gradient category badges, and `Classic | Glass` live Liquid Glass chrome switching (`WindowAttributes.transparent = Some(true)`).
- **Rex-style titlebar chrome & uniform `8pt` inset (`window_controls.rs`, `sidebar.rs`, `shell/mod.rs`):** Native macOS traffic lights (`TitleBarControls::System`, `16pt`, close button at `controls_offset (17, 17)` as in Rex) sit in a `73×28pt` frosted capsule at `11pt`, followed `10pt` later by a `28pt` frosted circle holding `Hide sidebar` / `Show sidebar`, in a `50pt` titlebar band. With the sidebar closed, or open with `Auto-hide window controls` (Settings › Appearance) on, the chrome is hidden at rest: the system lights are taken away (`TitleBarControls::App`, drawing nothing) and the strip fades to `opacity(0.0)` until the pointer reaches the top-left `6pt` edge; the sidebar's top inset shrinks to `12pt` while hidden. Uniform `8pt` top/right/bottom `work-pane` gaps (`work_area_top_inset` = `pane_inset()`). Verified live against Rex with cua-driver (sidebar open at rest; collapsed at rest, hovered, pointer on the native lights, and left).

