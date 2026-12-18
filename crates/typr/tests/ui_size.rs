//! The controls' size scale: one value sets the frame, and the frame grows with the user's text.

use nsh_core::platform::ColorScheme;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_icon_lucide::Lucide;
use nsh_testing::Headless;
use typr::ui::{
    button::{Variant, button},
    dialog::dialog_modal,
    elevation,
    icons::{self, IconSize},
    size::Size,
    tokens,
};

#[component]
fn Sizes() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .gap_3()
        .p_4()
        .child(
            button()
                .variant(Variant::Primary)
                .label("Small")
                .size(Size::Sm),
        )
        .child(button().variant(Variant::Primary).label("Middle"))
        .child(
            button()
                .variant(Variant::Primary)
                .label("Large")
                .size(Size::Lg),
        )
}

#[component]
fn RaisingText() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .p_4()
        .child(button().variant(Variant::Primary).label("Save"))
}

fn height_of(app: &Headless, selector: &str) -> Result<f32, String> {
    let node = app
        .screen()
        .press_target(selector)?
        .ok_or_else(|| format!("{selector} has no node"))?;
    app.screen()
        .layout_nodes()
        .into_iter()
        .find(|candidate| candidate.id == node)
        .map(|laid| laid.bounds.size.height.0)
        .ok_or_else(|| format!("{selector} has no layout"))
}

#[test]
fn a_size_sets_the_frame_and_the_text_size_lifts_it() -> Result<(), String> {
    let mut small = Headless::start(EngineConfig::new(Root::of::<Sizes>())).unwrap();
    small.wait_for("Middle")?;
    let short = height_of(&small, "role:button[Small]")?;
    let middle = height_of(&small, "role:button[Middle]")?;
    let tall = height_of(&small, "role:button[Large]")?;
    assert!(
        short < middle,
        "small is shorter than the default: {short} < {middle}"
    );
    assert!(
        middle < tall,
        "large is taller than the default: {middle} < {tall}"
    );

    let mut plain = Headless::start(EngineConfig::new(Root::of::<RaisingText>())).unwrap();
    plain.wait_for("role:button[Save]")?;
    let at_default = height_of(&plain, "role:button[Save]")?;

    let mut raised = Headless::start(EngineConfig {
        environment: nsh_core::platform::Environment {
            font_scale: 2.0,
            ..Default::default()
        },
        ..EngineConfig::new(Root::of::<RaisingText>())
    })
    .unwrap();
    raised.wait_for("role:button[Save]")?;
    let at_double = height_of(&raised, "role:button[Save]")?;
    assert!(
        at_double > at_default,
        "the frame grew with the text: {at_double} > {at_default}"
    );
    Ok(())
}

#[component]
fn SizeProbe() -> impl IntoElement {
    tokens::install();
    view().child(text(|| {
        format!(
            "sm_h={} md_h={} lg_h={} sm_px={} md_px={} lg_px={} sm_py={} md_py={} lg_py={} sm_r={} md_r={} lg_r={} r={} rk={} rp={} pi={}",
            Size::Sm.min_height().0,
            Size::Md.min_height().0,
            Size::Lg.min_height().0,
            Size::Sm.pad_x().0,
            Size::Md.pad_x().0,
            Size::Lg.pad_x().0,
            Size::Sm.pad_y().0,
            Size::Md.pad_y().0,
            Size::Lg.pad_y().0,
            Size::Sm.radius().0,
            Size::Md.radius().0,
            Size::Lg.radius().0,
            tokens::radius().0,
            tokens::radius_kbd().0,
            tokens::radius_panel().0,
            tokens::pane_inset().0,
        )
    }))
}

#[test]
fn mochi_size_tiers_and_radii_match_spec() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<SizeProbe>())).unwrap();
    app.wait_for("text:/sm_h=24 md_h=28 lg_h=36/")?;
    app.wait_for("text:/sm_px=10 md_px=12 lg_px=16 sm_py=2 md_py=4 lg_py=6/")?;
    app.wait_for("text:/sm_r=6 md_r=8 lg_r=8 r=8 rk=6 rp=12 pi=8/")?;
    Ok(())
}

#[component]
fn IconProbe() -> impl IntoElement {
    tokens::install();
    view()
        .p_4()
        .gap_2()
        .child(icons::icon(Lucide::Search, IconSize::Sm).test_id("icon-sm"))
        .child(icons::icon(Lucide::Search, IconSize::Md).test_id("icon-md"))
        .child(icons::icon(Lucide::Search, IconSize::Lg).test_id("icon-lg"))
        .child(icons::labeled_icon(Lucide::Plus, IconSize::Lg, "Add card").test_id("icon-labeled"))
}

#[test]
fn mochi_icon_tiers_and_labeled_icon() -> Result<(), String> {
    assert_eq!(IconSize::Sm.pts(), 14.0);
    assert_eq!(IconSize::Md.pts(), 16.0);
    assert_eq!(IconSize::Lg.pts(), 18.0);
    assert!(IconSize::Sm.pts() < IconSize::Md.pts());
    assert!(IconSize::Md.pts() < IconSize::Lg.pts());

    let mut app = Headless::start(EngineConfig::new(Root::of::<IconProbe>())).unwrap();
    app.first_render()?;

    let sm = app
        .screen()
        .layout("id:icon-sm")?
        .ok_or("icon-sm missing layout")?;
    let md = app
        .screen()
        .layout("id:icon-md")?
        .ok_or("icon-md missing layout")?;
    let lg = app
        .screen()
        .layout("id:icon-lg")?
        .ok_or("icon-lg missing layout")?;
    assert_eq!(sm.bounds.size.width.0, 14.0);
    assert_eq!(md.bounds.size.width.0, 16.0);
    assert_eq!(lg.bounds.size.width.0, 18.0);

    app.wait_for("role:image[Add card]")?;
    Ok(())
}

#[component]
fn ElevationProbe() -> impl IntoElement {
    tokens::install();
    view()
        .p_4()
        .gap_4()
        .child(
            elevation::card(view().test_id("elev-card").size(tokens::points(40.0)))
                .bg(tokens::card),
        )
        .child(
            elevation::button(view().test_id("elev-button").size(tokens::points(40.0)))
                .bg(tokens::button_surface),
        )
        .child(
            elevation::inverted_button(view().test_id("elev-inverted").size(tokens::points(40.0)))
                .bg(tokens::inverted),
        )
        .child(
            elevation::popup(view().test_id("elev-popup").size(tokens::points(40.0)))
                .bg(tokens::popover),
        )
        .child(
            elevation::tooltip(view().test_id("elev-tooltip").size(tokens::points(40.0)))
                .bg(tokens::tooltip_surface),
        )
}

#[test]
fn mochi_elevations_render_in_light_and_dark() -> Result<(), String> {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let mut config = EngineConfig::new(Root::of::<ElevationProbe>());
        config.environment.color_scheme = scheme;
        let mut app = Headless::start(config).unwrap();
        app.first_render()?;

        for id in [
            "elev-card",
            "elev-button",
            "elev-inverted",
            "elev-popup",
            "elev-tooltip",
        ] {
            let layout = app
                .screen()
                .layout(&format!("id:{id}"))?
                .ok_or_else(|| format!("{id} missing layout in {scheme:?}"))?;
            assert_eq!(layout.bounds.size.width.0, 40.0);
            assert_eq!(layout.bounds.size.height.0, 40.0);
        }
    }
    Ok(())
}

#[test]
fn the_workspace_geometry_is_mochis() {
    assert_eq!(tokens::deck_title_size(), tokens::points(28.0));
    assert_eq!(tokens::child_deck_min_width(), tokens::points(180.0));
    assert_eq!(tokens::tile_preview_max_height(), tokens::points(140.0));
    assert_eq!(tokens::list_row_min_height(), tokens::points(44.0));
    assert_eq!(tokens::column_list_width(), tokens::points(280.0));
    assert_eq!(tokens::column_list_min_width(), tokens::points(220.0));
    assert_eq!(tokens::column_list_max_width(), tokens::points(420.0));
    assert_eq!(tokens::reading_width(), tokens::points(708.0));
}

#[test]
fn the_shell_geometry_is_mochis() {
    assert_eq!(tokens::sidebar_width(), tokens::points(240.0));
    assert_eq!(tokens::sidebar_min_width(), tokens::points(180.0));
    assert_eq!(tokens::sidebar_max_width(), tokens::points(360.0));
    assert_eq!(tokens::jump_to_max_width(), tokens::points(600.0));
    assert_eq!(tokens::jump_to_input_height(), tokens::points(46.0));
    assert_eq!(tokens::jump_to_list_max_height(), tokens::points(480.0));
}

#[test]
fn dashboard_geometry_tokens_hold_their_values() {
    assert_eq!(tokens::dashboard_max_width(), tokens::points(960.0));
    assert_eq!(tokens::big_number_size(), tokens::points(28.0));
    assert_eq!(tokens::stat_card_min_width(), tokens::points(180.0));
    assert_eq!(tokens::heatmap_cell_size(), tokens::points(12.0));
    assert_eq!(tokens::heatmap_cell_gap(), tokens::points(2.0));
    assert_eq!(tokens::heatmap_cell_radius(), tokens::points(3.0));
    assert_eq!(tokens::heatmap_weekday_width(), tokens::points(28.0));
    assert_eq!(tokens::heatmap_month_height(), tokens::points(16.0));
    assert_eq!(tokens::heatmap_column_offset(5), tokens::points(70.0));
    assert_eq!(tokens::deck_card_min_width(), tokens::points(280.0));
}

#[test]
fn settings_and_min_window_geometry_tokens_hold_their_values() {
    assert_eq!(tokens::settings_modal_width(), tokens::points(820.0));
    assert_eq!(tokens::settings_modal_min_height(), tokens::points(540.0));
    assert_eq!(tokens::settings_rail_width(), tokens::points(214.0));
    assert_eq!(tokens::settings_content_max_width(), tokens::points(560.0));
    assert_eq!(
        tokens::min_window_size(),
        size(tokens::points(720.0), tokens::points(520.0))
    );
}

#[component]
fn SettingsModalProbe() -> impl IntoElement {
    tokens::install();
    view().flex_1().child(dialog_modal(
        signal(true),
        tokens::settings_modal_width(),
        tokens::settings_modal_min_height(),
        || {},
        || {
            view()
                .test_id("modal-body")
                .flex_1()
                .child(text("Settings"))
        },
    ))
}

#[test]
fn settings_modal_clamps_min_height_on_short_viewports() -> Result<(), String> {
    let mut short_cfg = EngineConfig::new(Root::of::<SettingsModalProbe>());
    short_cfg.viewport = size(tokens::points(720.0), tokens::points(520.0));
    let mut short_app = Headless::start(short_cfg).unwrap();
    short_app.wait_for("Settings")?;
    let short_card = short_app
        .screen()
        .layout("id:dialog-card")?
        .ok_or("dialog-card missing layout at 720x520")?;
    assert!(
        short_card.bounds.size.height.0 <= 520.0,
        "modal card clipped on 720x520 viewport: height={}",
        short_card.bounds.size.height.0
    );
    assert!(
        !short_card.clipped,
        "modal card reported clipped on 720x520 viewport: {:?}",
        short_card
    );

    let mut tall_cfg = EngineConfig::new(Root::of::<SettingsModalProbe>());
    tall_cfg.viewport = size(tokens::points(1200.0), tokens::points(900.0));
    let mut tall_app = Headless::start(tall_cfg).unwrap();
    tall_app.wait_for("Settings")?;
    let tall_card = tall_app
        .screen()
        .layout("id:dialog-card")?
        .ok_or("dialog-card missing layout at 1200x900")?;
    assert!(
        tall_card.bounds.size.height.0 >= 539.0,
        "modal card did not hold 540pt min height on 1200x900 viewport: height={}",
        tall_card.bounds.size.height.0
    );
    Ok(())
}
