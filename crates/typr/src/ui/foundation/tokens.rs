//! Every colour and radius a screen draws with, by role.
//!
//! A screen names the role (`tokens::card()`), never a token string or a colour value, so one edit
//! here restyles every screen and follows the appearance on its own: each accessor returns the
//! theme's `AdaptiveColor`, which resolves per commit.

use nsh_base::{theme, tokens_of};
use nsh_core::prelude::{AdaptiveColor, Points, Styled, px};

/// The app's theme file: the default theme with the roles this app adds.
pub const THEME: &str = include_str!("../../../theme.json");

/// Installs [`THEME`] for the running engine.
///
/// `nsh run` reads `nsh.json`'s `"theme"` before the first frame; this is how a test, or a run
/// that starts an engine itself, gets the same tokens.
pub fn install() {
    match tokens_of(Some(THEME)) {
        Ok(tokens) => nsh_core::element::set_tokens(tokens),
        Err(error) => tracing::error!(%error, "theme failed to install"),
    }
}

/// The page behind the app's content.
pub fn background() -> AdaptiveColor {
    theme().background
}

/// Body text: a card's text, a control's label.
pub fn foreground() -> AdaptiveColor {
    theme().foreground
}

/// A card, a tile, a surface holding one object.
pub fn card() -> AdaptiveColor {
    theme().card
}

/// A surface that floats over the page: a menu, a popover, a dialog.
pub fn popover() -> AdaptiveColor {
    theme().popover
}

/// Secondary text: a caption, a metadata line, a hint.
pub fn muted_foreground() -> AdaptiveColor {
    theme().muted_foreground
}

/// A hairline: a surface's border, a rule between rows.
pub fn border() -> AdaptiveColor {
    theme().border
}

/// The edge of a control that only its border shows (an input, an unticked box): 3:1 on every
/// surface it sits on. [`border`] is for separating areas.
pub fn control_border() -> AdaptiveColor {
    custom_color("control-border", |t| t.muted_foreground)
}

/// The wash a hovered or a highlighted row takes.
pub fn hover() -> AdaptiveColor {
    theme().accent
}

/// The fill of a selected row, a chosen tab, a pressed control.
pub fn selection() -> AdaptiveColor {
    theme().primary
}

/// The wash of a data table's selected row: a step off the page in both appearances, with body text
/// still on it.
pub fn table_selected() -> AdaptiveColor {
    theme().secondary
}

/// Text and glyphs drawn on [`selection`].
pub fn selection_foreground() -> AdaptiveColor {
    theme().primary_foreground
}

/// A measured layout length in points, for runtime geometry such as diagram mask overlays.
pub fn points(value: f32) -> Points {
    px(value)
}

/// A focused surface's ring.
pub fn ring() -> AdaptiveColor {
    theme().ring
}

/// The keyboard focus outline shared across every interactive control.
pub fn focus_ring<S: Styled>(style: S) -> S {
    style.outline(px(2.0)).outline_color(ring)
}

/// A destructive action and its text.
pub fn destructive() -> AdaptiveColor {
    theme().destructive
}

/// Resolves a custom theme color token `key`, falling back via `fallback` if absent.
fn custom_color(key: &str, fallback: fn(&nsh_base::Theme) -> AdaptiveColor) -> AdaptiveColor {
    let current = theme();
    current.color(key).unwrap_or_else(|| fallback(&current))
}

/// Outer window chrome ground behind the sidebar and inset work pane.
pub fn chrome() -> AdaptiveColor {
    custom_color("chrome", |t| t.sidebar)
}

/// Inset rounded work-pane surface.
pub fn pane() -> AdaptiveColor {
    custom_color("pane", |t| t.background)
}

/// Inset work-pane 1pt border.
pub fn pane_border() -> AdaptiveColor {
    custom_color("pane-border", |t| t.border)
}

/// Settings right-hand detail surface behind inset-grouped cards.
pub fn settings_detail() -> AdaptiveColor {
    custom_color("settings-detail", |t| t.background)
}

/// Settings inset-grouped card fill.
pub fn settings_card() -> AdaptiveColor {
    custom_color("settings-card", |t| t.card)
}

/// Darker footer bar background in confirmation dialogs.
pub fn dialog_footer() -> AdaptiveColor {
    custom_color("dialog-footer", |t| t.muted)
}

/// Selected row fill in command palettes, menus, and popovers.
pub fn selection_row() -> AdaptiveColor {
    custom_color("selection-row", |t| t.primary)
}

/// Text drawn on [`selection_row`].
pub fn selection_row_foreground() -> AdaptiveColor {
    custom_color("selection-row-foreground", |t| t.primary_foreground)
}

/// Circular chevron badge fill on borderless pop-up select triggers.
pub fn popup_badge() -> AdaptiveColor {
    custom_color("popup-badge", |t| t.secondary)
}

/// Something that is fine: an open library's dot. Never the only cue; a word names the state too.
pub fn success() -> AdaptiveColor {
    custom_color("success", |t| t.foreground)
}

/// Soft green surface highlight for success states.
pub fn success_surface() -> AdaptiveColor {
    custom_color("success-surface", |_| success().opacity(0.2))
}

/// The canvas a review is read on: the page dimmed a step, so the card sits above it.
pub fn review_backdrop() -> AdaptiveColor {
    custom_color("review-backdrop", |t| t.background)
}

/// Muted surface fill for tracks, chips, and segmented controls.
pub fn muted() -> AdaptiveColor {
    theme().muted
}

/// Recessed workspace and sidebar canvas.
pub fn canvas() -> AdaptiveColor {
    custom_color("canvas", |t| t.secondary)
}

/// Floating modal dialog surface.
pub fn modal() -> AdaptiveColor {
    custom_color("modal", |t| t.card)
}

/// Translucent modal backdrop mask.
pub fn modal_backdrop() -> AdaptiveColor {
    custom_color("modal-backdrop", |t| t.foreground.opacity(0.25))
}

/// Hovered card surface.
pub fn card_hover() -> AdaptiveColor {
    custom_color("card-hover", |t| t.card)
}

/// Card border color.
pub fn card_border() -> AdaptiveColor {
    custom_color("card-border", |t| t.border)
}

/// Dashed `+ New card` tile border color.
pub fn card_dashed_border() -> AdaptiveColor {
    custom_color("card-dashed-border", |t| t.border)
}

/// Dashed `+ New card` label and icon color.
pub fn card_dashed_foreground() -> AdaptiveColor {
    custom_color("card-dashed-foreground", |t| t.muted_foreground)
}

/// Dashed `+ New card` hover wash.
pub fn card_dashed_hover() -> AdaptiveColor {
    custom_color("card-dashed-hover", |t| t.accent)
}

/// Elevated default button fill.
pub fn button_surface() -> AdaptiveColor {
    custom_color("button-surface", |t| t.card)
}

/// Default button hover fill.
pub fn button_hover() -> AdaptiveColor {
    custom_color("button-hover", |t| t.accent)
}

/// Default button pressed fill.
pub fn button_active() -> AdaptiveColor {
    custom_color("button-active", |t| t.muted)
}

/// Default button border color.
pub fn button_border() -> AdaptiveColor {
    custom_color("button-border", |t| t.border)
}

/// Primary CTA hover fill.
pub fn primary_hover() -> AdaptiveColor {
    custom_color("primary-hover", |t| t.primary)
}

/// Primary CTA pressed fill.
pub fn primary_active() -> AdaptiveColor {
    custom_color("primary-active", |t| t.primary)
}

/// Primary CTA border color.
pub fn primary_border() -> AdaptiveColor {
    custom_color("primary-border", |t| t.primary)
}

/// Inverted CTA fill (mapped to Nex accent blue).
pub fn inverted() -> AdaptiveColor {
    custom_color("inverted", |t| t.primary)
}

/// Inverted CTA hover fill.
pub fn inverted_hover() -> AdaptiveColor {
    custom_color("inverted-hover", |t| t.primary)
}

/// Inverted CTA pressed fill.
pub fn inverted_active() -> AdaptiveColor {
    custom_color("inverted-active", |t| t.primary)
}

/// Text and icons drawn on [`inverted`].
pub fn inverted_foreground() -> AdaptiveColor {
    custom_color("inverted-foreground", |t| t.primary_foreground)
}

/// Hover fill for actions drawn on an [`inverted`] surface.
pub fn on_inverted_hover() -> AdaptiveColor {
    custom_color("on-inverted-hover", |t| t.accent)
}

/// Pressed fill for actions drawn on an [`inverted`] surface.
pub fn on_inverted_active() -> AdaptiveColor {
    custom_color("on-inverted-active", |t| t.muted)
}

/// Disabled control fill.
pub fn disabled_surface() -> AdaptiveColor {
    custom_color("disabled-surface", |t| t.muted)
}

/// Text and icon color on [`disabled_surface`].
pub fn disabled_foreground() -> AdaptiveColor {
    custom_color("disabled-foreground", |t| t.muted_foreground)
}

/// Track fill behind a segmented control.
pub fn segment_track() -> AdaptiveColor {
    custom_color("segment-track", |t| t.muted)
}

/// Selected segment fill inside [`segment_track`].
pub fn segment_selected() -> AdaptiveColor {
    custom_color("segment-selected", |t| t.card)
}

/// Floating tooltip bubble fill.
pub fn tooltip_surface() -> AdaptiveColor {
    custom_color("tooltip-surface", |t| t.foreground)
}

/// Text drawn inside a tooltip bubble.
pub fn tooltip_foreground() -> AdaptiveColor {
    custom_color("tooltip-foreground", |t| t.background)
}

/// Soft destructive button fill.
pub fn destructive_surface() -> AdaptiveColor {
    custom_color("destructive-surface", |t| t.destructive.opacity(0.1))
}

/// Soft destructive button hover fill.
pub fn destructive_hover() -> AdaptiveColor {
    custom_color("destructive-hover", |t| t.destructive.opacity(0.15))
}

/// Soft destructive button pressed fill.
pub fn destructive_active() -> AdaptiveColor {
    custom_color("destructive-active", |t| t.destructive.opacity(0.2))
}

/// Soft destructive button border color.
pub fn destructive_border() -> AdaptiveColor {
    custom_color("destructive-border", |t| t.destructive.opacity(0.5))
}

/// Solid danger button fill for irreversible confirmations.
pub fn danger() -> AdaptiveColor {
    custom_color("danger", |t| t.destructive)
}

/// Solid danger button hover fill.
pub fn danger_hover() -> AdaptiveColor {
    custom_color("danger-hover", |t| t.destructive)
}

/// Solid danger button pressed fill.
pub fn danger_active() -> AdaptiveColor {
    custom_color("danger-active", |t| t.destructive)
}

/// Text and icon color on [`danger`].
pub fn danger_foreground() -> AdaptiveColor {
    custom_color("danger-foreground", |t| t.primary_foreground)
}

/// Inline and tag link color.
pub fn link() -> AdaptiveColor {
    custom_color("link", |t| t.primary)
}

/// Tag pill background.
pub fn tag_surface() -> AdaptiveColor {
    custom_color("tag-surface", |t| t.muted)
}

/// Tag pill hover background.
pub fn tag_hover() -> AdaptiveColor {
    custom_color("tag-hover", |t| t.accent)
}

/// Tag pill text color.
pub fn tag_foreground() -> AdaptiveColor {
    custom_color("tag-foreground", |t| t.muted_foreground)
}

/// Keycap badge background.
pub fn kbd_surface() -> AdaptiveColor {
    custom_color("kbd-surface", |t| t.muted)
}

/// Keycap badge border color.
pub fn kbd_border() -> AdaptiveColor {
    custom_color("kbd-border", |t| t.border)
}

/// Keycap badge label color.
pub fn kbd_foreground() -> AdaptiveColor {
    custom_color("kbd-foreground", |t| t.muted_foreground)
}

/// Keycap fill on the tooltip bubble, which is dark in both appearances, so it takes the dark keycap.
pub fn tooltip_kbd_surface() -> AdaptiveColor {
    dark_in_both(kbd_surface())
}

/// Keycap border on the tooltip bubble.
pub fn tooltip_kbd_border() -> AdaptiveColor {
    dark_in_both(kbd_border())
}

/// Keycap label on the tooltip bubble.
pub fn tooltip_kbd_foreground() -> AdaptiveColor {
    dark_in_both(kbd_foreground())
}

fn dark_in_both(color: AdaptiveColor) -> AdaptiveColor {
    AdaptiveColor {
        light: color.dark,
        dark: color.dark,
    }
}

/// Cloze mask pill background.
pub fn cloze_surface() -> AdaptiveColor {
    custom_color("cloze-surface", |t| t.muted)
}

/// Cloze mask pill hover background.
pub fn cloze_hover() -> AdaptiveColor {
    custom_color("cloze-hover", |t| t.accent)
}

/// Progress bar track fill.
pub fn progress_track() -> AdaptiveColor {
    custom_color("progress-track", |t| t.muted)
}

/// Muted progress indicator fill.
pub fn progress_fill() -> AdaptiveColor {
    custom_color("progress-fill", |t| t.muted_foreground)
}

/// Strong progress indicator fill.
pub fn progress_fill_strong() -> AdaptiveColor {
    custom_color("progress-fill-strong", |t| t.foreground)
}

/// Danger or overdue progress indicator fill.
pub fn progress_fill_red() -> AdaptiveColor {
    custom_color("progress-fill-red", |t| t.destructive)
}

/// Switch track fill when off.
pub fn switch_off() -> AdaptiveColor {
    custom_color("switch-off", |t| t.muted)
}

/// Switch track fill when on.
pub fn switch_on() -> AdaptiveColor {
    custom_color("switch-on", |t| t.primary)
}

/// Sidebar surface background.
pub fn sidebar_bg() -> AdaptiveColor {
    theme().sidebar
}

/// Sidebar text and icon foreground.
pub fn sidebar_foreground() -> AdaptiveColor {
    theme().sidebar_foreground
}

/// Sidebar row hover wash.
pub fn sidebar_hover() -> AdaptiveColor {
    custom_color("sidebar-hover", |t| t.sidebar_accent)
}

/// Sidebar selected row wash.
pub fn sidebar_selected() -> AdaptiveColor {
    custom_color("sidebar-selected", |t| t.sidebar_accent)
}

/// The fill of a pressed quiet control: a step past [`sidebar_hover`] in both appearances.
pub fn sidebar_pressed() -> AdaptiveColor {
    custom_color("sidebar-pressed", |t| t.sidebar_accent)
}

/// Sidebar divider border color.
pub fn sidebar_border() -> AdaptiveColor {
    theme().sidebar_border
}

/// Translucent hover wash used under Glass mode.
pub fn glass_hover() -> AdaptiveColor {
    custom_color("glass-hover", |t| t.accent)
}

/// Translucent pressed wash used under Glass mode.
pub fn glass_pressed() -> AdaptiveColor {
    custom_color("glass-pressed", |t| t.muted)
}

/// Translucent specular rim used under Glass mode.
pub fn glass_rim() -> AdaptiveColor {
    custom_color("glass-rim", |t| t.border)
}

/// Recessed text input background.
pub fn input() -> AdaptiveColor {
    theme().input
}

/// Focused text input border color.
pub fn input_border_active() -> AdaptiveColor {
    custom_color("input-border-active", |t| t.ring)
}

/// Text input placeholder text color.
pub fn input_placeholder() -> AdaptiveColor {
    custom_color("input-placeholder", |t| t.muted_foreground)
}

/// Settings category icon gradient top color for `key`.
pub fn settings_icon_hi(key: &str) -> AdaptiveColor {
    custom_color(key, |t| t.secondary)
}

/// Settings category icon gradient bottom color for `key`.
pub fn settings_icon_lo(key: &str) -> AdaptiveColor {
    custom_color(key, |t| t.muted)
}

/// Settings category icon glyph color (`icon-glyph`, `icon-silver-glyph`, `icon-library-glyph`).
pub fn settings_icon_glyph(key: &str) -> AdaptiveColor {
    custom_color(key, |t| t.primary_foreground)
}

/// Activity heatmap cell color for intensity level `0..=4` (`chart-1`..`chart-5`), clamping higher values to level 4.
pub fn heatmap_level(level: u8) -> AdaptiveColor {
    let t = theme();
    match level {
        0 => t.chart_1,
        1 => t.chart_2,
        2 => t.chart_3,
        3 => t.chart_4,
        _ => t.chart_5,
    }
}

/// The radius of a pane, row, or standard control (`8pt`).
pub fn radius() -> Points {
    theme().radius
}

/// Card and tile corner radius (`10pt`).
pub fn radius_card() -> Points {
    px(theme().number("radius-card").unwrap_or(10.0))
}

/// Floating popover, command palette, and dialog panel radius (`12pt`).
pub fn radius_panel() -> Points {
    px(theme().number("radius-panel").unwrap_or(12.0))
}

/// Compact text field and small control corner radius (`6pt`).
pub fn radius_field() -> Points {
    px(theme().number("radius-field").unwrap_or(6.0))
}

/// Keycap and tooltip badge radius (`6pt`).
pub fn radius_kbd() -> Points {
    px(theme().number("radius-kbd").unwrap_or(6.0))
}

/// Capsule corner radius (`999pt`).
pub fn radius_full() -> Points {
    px(999.0)
}

/// Outer inset around the rounded work pane (`8pt`).
pub fn pane_inset() -> Points {
    px(8.0)
}

/// Top inset outside the rounded work pane (`8pt`), matching the right and bottom `pane_inset`
/// gaps regardless of whether the sidebar is open.
pub fn work_area_top_inset(_sidebar_open: bool, _bar: Points) -> Points {
    pane_inset()
}

/// Left inset outside the rounded work pane: `0pt` beside the open sidebar (which owns its own
/// gutter), or `pane_inset` when the sidebar is hidden.
pub fn work_area_left_inset(sidebar_open: bool) -> Points {
    if sidebar_open { px(0.0) } else { pane_inset() }
}

/// Maximum width of a floating modal dialog (`540pt`).
pub fn modal_max_width() -> Points {
    px(540.0)
}

/// Width of the card editor as a floating modal (`780pt`).
pub fn editor_modal_width() -> Points {
    px(780.0)
}

/// Width of the card editor's info drawer (`280pt`).
pub fn inspector_width() -> Points {
    px(280.0)
}

/// Maximum width of centered reading and review card columns (`708pt`).
pub fn reading_max_width() -> Points {
    px(708.0)
}

/// Minimum height of the review card, so a short card does not collapse (`320pt`).
pub fn review_card_min_height() -> Points {
    px(320.0)
}

/// Minimum height of the review card adapted for short (`< 600pt`) windows such as `720×520`,
/// keeping the card, action buttons, and keycap hints visible above the fold.
pub fn review_card_min_height_for(viewport_height: Points) -> Points {
    if viewport_height.0 < 600.0 {
        px(220.0)
    } else {
        review_card_min_height()
    }
}

/// Space above the review card on the canvas (`48pt`).
pub fn review_top_buffer() -> Points {
    px(48.0)
}

/// Top canvas buffer adapted for short (`< 600pt`) windows such as `720×520`.
pub fn review_top_buffer_for(viewport_height: Points) -> Points {
    if viewport_height.0 < 600.0 {
        px(16.0)
    } else {
        review_top_buffer()
    }
}

/// Minimum resizable width of the sidebar (`180pt`).
pub fn sidebar_min_width() -> Points {
    px(180.0)
}

/// Maximum resizable width of the sidebar (`360pt`).
pub fn sidebar_max_width() -> Points {
    px(360.0)
}

/// The width of the sidebar: a layout measurement the screens take rather than write.
pub fn sidebar_width() -> Points {
    px(240.0)
}

/// Maximum width of the Jump-to dialog (`600pt`).
pub fn jump_to_max_width() -> Points {
    px(600.0)
}

/// Height of the Jump-to search input (`46pt`).
pub fn jump_to_input_height() -> Points {
    px(46.0)
}

/// Maximum height of the Jump-to result list (`480pt`).
pub fn jump_to_list_max_height() -> Points {
    px(480.0)
}

/// The height of the window chrome strip (Rex's): an `11pt` inset, a `28pt` control, `11pt` below.
pub fn title_bar_height() -> Points {
    px(50.0)
}

/// Top padding of the sidebar column: clears the window chrome while it shows, and moves the
/// column up to a `12pt` margin while it is auto-hidden, as Rex does.
pub fn sidebar_top_inset(chrome_shown: bool) -> Points {
    if chrome_shown {
        title_bar_height()
    } else {
        px(12.0)
    }
}

/// Where the close button's top-left corner sits, from the window's top-left corner (`17pt`).
pub fn traffic_light_origin() -> Points {
    px(17.0)
}

/// Inset of the chrome controls from the window's top and left edges (`11pt`).
pub fn chrome_inset() -> Points {
    px(11.0)
}

/// Height of the traffic-light capsule and diameter of the round sidebar toggle (`28pt`).
pub fn chrome_control_size() -> Points {
    px(28.0)
}

/// Width of the frosted capsule behind the three traffic lights (`73pt`).
pub fn traffic_light_capsule_width() -> Points {
    px(73.0)
}

/// Gap between the traffic-light capsule and the sidebar toggle (`10pt`).
pub fn chrome_gap() -> Points {
    px(10.0)
}

/// Width of the pointer zone that reveals and holds the auto-hidden chrome (`140pt`).
pub fn chrome_hotspot_width() -> Points {
    px(140.0)
}

/// Height of the window's top edge that reveals the auto-hidden chrome (`6pt`).
pub fn chrome_reveal_edge() -> Points {
    px(6.0)
}

/// The main window's content size when it first opens.
pub fn window_size() -> nsh_core::prelude::Size<Points> {
    nsh_core::prelude::size(px(960.0), px(1280.0))
}

/// The fill a row takes: the sidebar selection wash when it is the one in force, and fully
/// transparent otherwise, so unselected rows paint no pill until hover.
pub fn row_fill(selected: bool) -> AdaptiveColor {
    if selected {
        sidebar_selected()
    } else {
        AdaptiveColor::TRANSPARENT
    }
}

/// The workspace's deck title size (`28pt`).
pub fn deck_title_size() -> Points {
    px(28.0)
}

/// The narrowest a child-deck tile may be (`180pt`).
pub fn child_deck_min_width() -> Points {
    px(180.0)
}

/// Where a card tile's preview is clipped (`140pt`).
pub fn tile_preview_max_height() -> Points {
    px(140.0)
}

/// Minimum height of a card tile and the trailing `+ New card` slot (`164pt`), keeping grid rows
/// balanced without jagged height jumps.
pub fn tile_min_height() -> Points {
    px(164.0)
}

/// Diameter of the circular completion badge on the review summary card (`44pt`).
pub fn summary_medallion_size() -> Points {
    px(44.0)
}

/// The height of a sidebar row, as Rex's (`32pt`).
pub fn sidebar_row_height() -> Points {
    px(32.0)
}

/// The height of a sidebar section heading, as Rex's (`25pt`).
pub fn sidebar_header_height() -> Points {
    px(25.0)
}

/// The least height of a list row (`44pt`).
pub fn list_row_min_height() -> Points {
    px(44.0)
}

/// Minimum height of the source editor when stacked vertically inside a narrow (`< 320pt`)
/// Column pane (`120pt`).
pub fn editor_narrow_source_min_height() -> Points {
    px(120.0)
}

/// Minimum height of the source editor when its container has no height of its own, as in the
/// modal dialog or inline notebook editor (`220pt`).
pub fn editor_source_min_height() -> Points {
    px(220.0)
}

/// The Column view's list pane at first (`280pt`).
pub fn column_list_width() -> Points {
    px(280.0)
}

/// Initial Column list width adapted for narrow (`< 900pt`) windows so the inline card editor
/// keeps at least `260pt` at the `720×520` minimum window size instead of squeezing to `200pt`.
pub fn column_list_width_for(viewport_width: Points) -> Points {
    if viewport_width.0 < 900.0 {
        column_list_min_width()
    } else {
        column_list_width()
    }
}

/// Whether Column's reading pane scrolls the info bar with the card editor because the viewport
/// height (`< 600pt`, including `720×520`) would otherwise crush the editor above a pinned bar.
pub fn column_reading_scrolls_info(viewport_height: Points) -> bool {
    viewport_height.0 < 600.0
}

/// The narrowest the toolbar's search field gets as it gives the row's width to its neighbours
/// (`140pt`): keeps `"Search cards"` readable without mid-word truncation at `720×520`.
pub fn search_min_width() -> Points {
    px(140.0)
}

/// The least height a diagram's picture keeps when its container has no height of its own, as in
/// the modal (`300pt`).
pub fn diagram_min_height() -> Points {
    px(300.0)
}

/// The narrowest the Column view's list pane may be (`220pt`).
pub fn column_list_min_width() -> Points {
    px(220.0)
}

/// The narrowest the card editor's source or preview may be dragged to (`160pt`).
pub fn editor_split_min_width() -> Points {
    px(160.0)
}

/// The widest the card editor's source may be dragged to (`4000pt`, effectively the body).
pub fn editor_split_max_width() -> Points {
    px(4000.0)
}

/// The widest the Column view's list pane may be (`420pt`).
pub fn column_list_max_width() -> Points {
    px(420.0)
}

/// Maximum width of the Notebook and Column reading columns (`708pt`).
pub fn reading_width() -> Points {
    reading_max_width()
}

/// The height a card tile is estimated at before it is measured: the list's scroll bar uses it.
pub fn tile_estimate() -> Points {
    px(106.0)
}

/// The narrowest a card tile may be, in points: a line of tiles wraps before a tile gets narrower.
pub const TILE_MIN_WIDTH: f32 = 240.0;

/// The space between card tiles, across and down: under a tile's own padding, so tiles read as
/// separate cards without the grid looking sparse.
pub const GRID_GAP: f32 = 12.0;

/// [`GRID_GAP`] as a length.
pub fn grid_gap() -> Points {
    px(GRID_GAP)
}

/// How many tiles fit across a window `width` points wide, one gap apart, inside the page's padding.
/// Never fewer than one: a narrow window shows one tile per line rather than none.
pub fn grid_columns(width: f32) -> u32 {
    let padding = 32.0;
    let usable = (width - padding).max(0.0);
    let columns = ((usable + GRID_GAP) / (TILE_MIN_WIDTH + GRID_GAP))
        .floor()
        .max(1.0);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let whole = columns.min(u32::MAX as f32) as u32;
    whole
}

/// Roughly how many points a character of tag text takes, and a chip's own padding.
const CHAR_WIDTH: f32 = 7.0;
const CHIP_PADDING: f32 = 16.0;

/// How many of `tags` fit across a tile `width` points wide, in the order they were set; the rest
/// are counted. A chip is estimated from its text, since a tile's text is measured only when drawn.
pub fn tags_that_fit(width: f32, tags: &[&str]) -> usize {
    let mut used = 0.0;
    let mut fit = 0;
    for tag in tags {
        let chip = tag.chars().count() as f32 * CHAR_WIDTH + CHIP_PADDING;
        if used + chip > width {
            break;
        }
        used += chip + 4.0;
        fit += 1;
    }
    fit
}

/// No inset: a layer that covers its parent exactly.
pub fn flush() -> nsh_core::prelude::Points {
    nsh_core::prelude::px(0.0)
}

/// Maximum width of the centered Dashboard container (`960pt`).
pub fn dashboard_max_width() -> Points {
    px(960.0)
}

/// Large numeric display text size in Dashboard stat cards (`28pt`).
pub fn big_number_size() -> Points {
    px(28.0)
}

/// Minimum width of a Dashboard Today's stats card (`180pt`).
pub fn stat_card_min_width() -> Points {
    px(180.0)
}

/// Side length of a square activity heatmap cell (`12pt`).
pub fn heatmap_cell_size() -> Points {
    px(12.0)
}

/// Gap between adjacent activity heatmap cells (`2pt`).
pub fn heatmap_cell_gap() -> Points {
    px(2.0)
}

/// Corner radius of an activity heatmap cell (`3pt`).
pub fn heatmap_cell_radius() -> Points {
    px(3.0)
}

/// Width of the weekday label gutter to the left of the activity heatmap (`28pt`).
pub fn heatmap_weekday_width() -> Points {
    px(28.0)
}

/// Height of the month label strip above the activity heatmap (`16pt`).
pub fn heatmap_month_height() -> Points {
    px(16.0)
}

/// Horizontal offset in points for activity heatmap column `col` (`col * (cell_size + cell_gap)`).
pub fn heatmap_column_offset(col: usize) -> Points {
    px(col as f32 * 14.0)
}

/// Minimum width of a deck progress card in the Dashboard grid (`280pt`).
pub fn deck_card_min_width() -> Points {
    px(280.0)
}

/// Number of equal-width columns for the Dashboard deck progress grid at `width` points.
pub fn deck_grid_columns(width: f32) -> usize {
    if width >= 840.0 {
        3
    } else if width >= 560.0 {
        2
    } else {
        1
    }
}

/// Maximum width of the Settings modal (`820pt`).
pub fn settings_modal_width() -> Points {
    px(820.0)
}

/// Minimum height of the Settings modal on desktop viewports (`540pt`).
pub fn settings_modal_min_height() -> Points {
    px(540.0)
}

/// Width of the Settings modal's left navigation rail (`214pt`, matching Nex).
pub fn settings_rail_width() -> Points {
    px(214.0)
}

/// Maximum width of the Settings modal's right content column (`560pt`, matching Nex).
pub fn settings_content_max_width() -> Points {
    px(560.0)
}

/// Minimum size of the main desktop window (`720×520`).
pub fn min_window_size() -> nsh_core::prelude::Size<Points> {
    nsh_core::prelude::size(px(720.0), px(520.0))
}
