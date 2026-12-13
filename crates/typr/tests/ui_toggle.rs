//! A toggle reports the value it asks for and shows what the app passes back; a group disables
//! its toggles.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use nsh_core::platform::ColorScheme;
use nsh_core::{Checked, MountItem, NodeId, ViewKind, prelude::*};
use nsh_engine::{EngineConfig, Root};
use nsh_icon_lucide::Lucide;
use nsh_testing::Headless;
use typr::ui::{
    button::{Variant, button, icon_button},
    size::Size,
    toggle::{ToggleVariant, toggle, toggle_group},
    tokens,
};

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    let bold = signal(false);
    let left = signal(true);
    let presses = signal(0_u32);
    view()
        .gap_2()
        .child(
            toggle()
                .label("Bold")
                .pressed(move || bold.get())
                .on_change(move |next: &bool| bold.set(*next)),
        )
        .child(
            toggle_group().disabled(|| true).child(
                toggle()
                    .label("Left")
                    .pressed(move || left.get())
                    .on_change(move |_: &bool| presses.update(|n| *n += 1)),
            ),
        )
        .child(text(move || {
            format!("bold={} presses={}", bold.get(), presses.get())
        }))
}

fn start() -> Headless {
    Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap()
}

#[test]
fn pressing_a_toggle_flips_the_value_the_app_passes_back() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:/bold=false/")?;
    assert_eq!(
        app.screen()
            .accessibility_state("role:button[Bold]")?
            .pressed,
        Some(Checked::False)
    );
    app.press("role:button[Bold]")?;
    app.wait_for("text:/bold=true/")?;
    assert_eq!(
        app.screen()
            .accessibility_state("role:button[Bold]")?
            .pressed,
        Some(Checked::True)
    );
    Ok(())
}

#[test]
fn a_toggle_in_a_disabled_group_cannot_be_pressed() -> Result<(), String> {
    let mut app = start();
    app.wait_for("role:button[Left]")?;
    assert!(!app.screen().enabled("role:button[Left]")?);
    app.press("role:button[Bold]")?;
    app.wait_for("text:/bold=true presses=0/")?;
    Ok(())
}

#[component]
fn IconSegmentProbe() -> impl IntoElement {
    tokens::install();
    view()
        .p_4()
        .child(
            toggle_group().test_id("segment-track").child(
                toggle()
                    .variant(ToggleVariant::Segment)
                    .size(Size::Sm)
                    .icon(Some(Lucide::LayoutGrid.into()))
                    .accessibility_label(Some("Grid".into()))
                    .pressed(true),
            ),
        )
        .child(
            view()
                .test_id("ref-segment-track")
                .size(tokens::points(12.0))
                .bg(tokens::segment_track),
        )
        .child(text(move || {
            if nsh_base::theme().color("segment-track").is_some() {
                "tokens-ready"
            } else {
                "tokens-waiting"
            }
        }))
}

#[test]
fn icon_only_segment_renders_no_empty_label_text_node() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<IconSegmentProbe>())).unwrap();
    app.wait_for("tokens-ready")?;
    app.wait_for("role:button[Grid]")?;

    let track_bg = app
        .screen()
        .view_style("id:segment-track")?
        .and_then(|s| s.background_color);
    let ref_track_bg = app
        .screen()
        .view_style("id:ref-segment-track")?
        .and_then(|s| s.background_color);
    assert_eq!(track_bg, ref_track_bg);

    let toggle_id = app
        .screen()
        .press_target("role:button[Grid]")?
        .ok_or("Grid toggle missing press target")?;
    let nodes = app.screen().layout_nodes();
    let toggle_node = nodes
        .iter()
        .find(|n| n.id == toggle_id)
        .ok_or("Grid toggle missing layout node")?;

    let mut descendants = Vec::new();
    let mut stack = vec![toggle_id];
    while let Some(parent) = stack.pop() {
        for node in nodes.iter().filter(|n| n.parent == parent) {
            descendants.push(node);
            stack.push(node.id);
        }
    }

    assert!(
        descendants
            .iter()
            .all(|node| node.kind != ViewKind::Text && node.text.is_none()),
        "icon-only Toggle should not mount an empty text node: {descendants:?}"
    );
    assert_eq!(
        descendants.len(),
        1,
        "icon-only Toggle should contain only its icon node: {descendants:?}"
    );

    let icon_node = descendants[0];
    let toggle_center_x = toggle_node.bounds.origin.x.0 + toggle_node.bounds.size.width.0 / 2.0;
    let icon_center_x = icon_node.bounds.origin.x.0 + icon_node.bounds.size.width.0 / 2.0;
    assert!(
        (icon_center_x - toggle_center_x).abs() < 0.5,
        "icon should be horizontally centered inside Toggle: toggle={toggle_center_x} icon={icon_center_x}"
    );
    Ok(())
}

#[component]
fn StandalonePressedProbe() -> impl IntoElement {
    tokens::install();
    view()
        .p_4()
        .gap_2()
        .child(toggle().label("Pin").pressed(true))
        .child(text("ref-inverted-fg").text_color(tokens::inverted_foreground))
        .child(
            view()
                .test_id("ref-inverted-bg")
                .size(tokens::points(12.0))
                .bg(tokens::inverted),
        )
        .child(text(move || {
            if nsh_base::theme().color("inverted").is_some() {
                "tokens-ready"
            } else {
                "tokens-waiting"
            }
        }))
}

#[test]
fn standalone_pressed_toggle_uses_inverted_foreground() -> Result<(), String> {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let mut config = EngineConfig::new(Root::of::<StandalonePressedProbe>());
        config.environment.color_scheme = scheme;
        let mut app = Headless::start(config).unwrap();
        app.wait_for("tokens-ready")?;
        app.wait_for("role:button[Pin]")?;

        let expected_fg = app.screen().span_style("text:ref-inverted-fg")?.color.0;
        let actual_fg = app.screen().span_style("text:Pin")?.color.0;
        assert_eq!(
            actual_fg, expected_fg,
            "standalone pressed toggle text should use inverted_foreground in {scheme:?}"
        );

        let expected_bg = app
            .screen()
            .view_style("id:ref-inverted-bg")?
            .and_then(|s| s.background_color);
        let actual_bg = app
            .screen()
            .view_style("role:button[Pin]")?
            .and_then(|s| s.background_color);
        assert_eq!(
            actual_bg, expected_bg,
            "standalone pressed toggle fill should use inverted in {scheme:?}"
        );
    }
    Ok(())
}

#[component]
fn DisabledToggleProbe() -> impl IntoElement {
    tokens::install();
    view()
        .p_4()
        .gap_2()
        .child(toggle().label("Muted").pressed(true).disabled(true))
        .child(
            toggle_group()
                .disabled(|| true)
                .child(toggle().label("Grouped").pressed(true)),
        )
        .child(text("ref-disabled-fg").text_color(tokens::disabled_foreground))
        .child(
            view()
                .test_id("ref-disabled-bg")
                .size(tokens::points(12.0))
                .bg(tokens::disabled_surface),
        )
        .child(text(move || {
            if nsh_base::theme().color("disabled-foreground").is_some() {
                "tokens-ready"
            } else {
                "tokens-waiting"
            }
        }))
}

#[test]
fn disabled_toggle_uses_disabled_foreground_without_half_opacity() -> Result<(), String> {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let mut config = EngineConfig::new(Root::of::<DisabledToggleProbe>());
        config.environment.color_scheme = scheme;
        let mut app = Headless::start(config).unwrap();
        app.wait_for("tokens-ready")?;
        app.wait_for("role:button[Muted]")?;

        let expected_fg = app.screen().span_style("text:ref-disabled-fg")?.color.0;
        let expected_bg = app
            .screen()
            .view_style("id:ref-disabled-bg")?
            .and_then(|s| s.background_color);

        for (selector, text_selector) in [
            ("role:button[Muted]", "text:Muted"),
            ("role:button[Grouped]", "text:Grouped"),
        ] {
            let style = app
                .screen()
                .view_style(selector)?
                .ok_or_else(|| format!("{selector} missing view_style"))?;
            assert_eq!(
                style.effective_opacity, 1.0,
                "{selector} should not use opacity(0.5) in {scheme:?}"
            );
            assert_eq!(
                style.background_color, expected_bg,
                "{selector} should use disabled_surface in {scheme:?}"
            );
            assert_eq!(
                app.screen().span_style(text_selector)?.color.0,
                expected_fg,
                "{selector} should use disabled_foreground in {scheme:?}"
            );
            assert!(!app.screen().enabled(selector)?);
            assert!(app.press(selector).is_err());
        }
    }
    Ok(())
}

#[component]
fn SegmentAndButtonHeightProbe() -> impl IntoElement {
    tokens::install();
    view()
        .p_4()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    toggle_group()
                        .test_id("segment-track")
                        .child(
                            toggle()
                                .variant(ToggleVariant::Segment)
                                .size(Size::Sm)
                                .label("Edit")
                                .pressed(true),
                        )
                        .child(
                            toggle()
                                .variant(ToggleVariant::Segment)
                                .size(Size::Sm)
                                .label("Preview")
                                .pressed(false),
                        ),
                )
                .child(
                    toggle_group().test_id("icon-segment-track").child(
                        toggle()
                            .variant(ToggleVariant::Segment)
                            .size(Size::Sm)
                            .icon(Some(Lucide::LayoutGrid.into()))
                            .accessibility_label(Some("Grid".into()))
                            .pressed(true),
                    ),
                )
                .child(
                    button()
                        .variant(Variant::Inverted)
                        .size(Size::Md)
                        .label("Save")
                        .on_press(|| {}),
                )
                .child(
                    icon_button()
                        .icon(Lucide::Info)
                        .accessible("Info")
                        .variant(Variant::Ghost)
                        .size(Size::Md)
                        .on_press(|| {}),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    view()
                        .test_id("ref-segment-selected")
                        .size(tokens::points(12.0))
                        .bg(tokens::segment_selected),
                )
                .child(
                    view()
                        .test_id("ref-button-border")
                        .size(tokens::points(12.0))
                        .bg(tokens::button_border),
                )
                .child(text("ref-muted-fg").text_color(tokens::muted_foreground))
                .child(text(move || {
                    if nsh_base::theme().color("segment-selected").is_some() {
                        "tokens-ready"
                    } else {
                        "tokens-waiting"
                    }
                })),
        )
}

#[test]
fn toggle_group_height_matches_md_button_and_segments_style_pressed_and_unpressed()
-> Result<(), String> {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let mut config = EngineConfig::new(Root::of::<SegmentAndButtonHeightProbe>());
        config.environment.color_scheme = scheme;
        let mut app = Headless::start(config).unwrap();

        let styles: Arc<Mutex<HashMap<NodeId, nsh_core::ViewStyle>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let recorded = styles.clone();
        app.observe(move |_, batch| {
            let mut map = recorded.lock().unwrap();
            for item in &batch.items {
                if let MountItem::ViewStyle { id, style } = item {
                    map.insert(*id, (*style.as_ref()).clone());
                }
            }
        });

        app.wait_for("tokens-ready")?;
        app.wait_for("role:button[Edit]")?;

        let track_layout = app
            .screen()
            .layout("id:segment-track")?
            .ok_or("segment-track missing layout")?;
        let icon_track_layout = app
            .screen()
            .layout("id:icon-segment-track")?
            .ok_or("icon-segment-track missing layout")?;
        let md_button_layout = app
            .screen()
            .layout("role:button[Save]")?
            .ok_or("Save button missing layout")?;
        let md_icon_layout = app
            .screen()
            .layout("role:button[Info]")?
            .ok_or("Info icon button missing layout")?;

        let track_h = track_layout.bounds.size.height.0;
        let icon_track_h = icon_track_layout.bounds.size.height.0;
        let md_btn_h = md_button_layout.bounds.size.height.0;
        let md_icon_h = md_icon_layout.bounds.size.height.0;
        let expected_md = Size::Md.min_height().0;
        assert!(
            (track_h - expected_md).abs() < 0.5
                && (track_h - md_btn_h).abs() < 0.5
                && (track_h - md_icon_h).abs() < 0.5,
            "ToggleGroup height ({track_h}) should match 28pt Size::Md tier (expected={expected_md}, button={md_btn_h}, icon_button={md_icon_h}) in {scheme:?}"
        );
        assert!(
            (icon_track_h - expected_md).abs() < 0.5 && (icon_track_h - md_btn_h).abs() < 0.5,
            "icon ToggleGroup height ({icon_track_h}) should match 28pt Size::Md Button ({md_btn_h}) in {scheme:?}"
        );

        let selected_bg = app
            .screen()
            .view_style("id:ref-segment-selected")?
            .and_then(|s| s.background_color);
        let edit_bg = app
            .screen()
            .view_style("role:button[Edit]")?
            .and_then(|s| s.background_color);
        assert_eq!(
            edit_bg, selected_bg,
            "pressed segment should fill with segment_selected in {scheme:?}"
        );

        let border_color = app
            .screen()
            .view_style("id:ref-button-border")?
            .and_then(|s| s.background_color)
            .ok_or("ref-button-border missing color")?;
        let edit_id = app
            .screen()
            .press_target("role:button[Edit]")?
            .ok_or("Edit missing press_target")?;
        let preview_id = app
            .screen()
            .press_target("role:button[Preview]")?
            .ok_or("Preview missing press_target")?;

        let styles = styles.lock().unwrap();
        let edit_style = styles
            .get(&edit_id)
            .ok_or("Edit missing observed ViewStyle")?;
        assert!(
            edit_style.borders.is_visible(),
            "pressed segment should have visible border in {scheme:?}"
        );
        assert!(
            edit_style
                .borders
                .colors
                .iter()
                .all(|c| c.0 == border_color),
            "pressed segment border should match tokens::button_border in {scheme:?}: {:?}",
            edit_style.borders
        );
        assert!(
            edit_style
                .effects
                .as_ref()
                .is_some_and(|e| !e.box_shadows.is_empty()),
            "pressed segment should carry button elevation in {scheme:?}"
        );

        let preview_style = styles
            .get(&preview_id)
            .ok_or("Preview missing observed ViewStyle")?;
        assert!(
            !preview_style.borders.is_visible(),
            "unpressed segment should have no visible border in {scheme:?}"
        );
        assert!(
            preview_style
                .effects
                .as_ref()
                .is_none_or(|e| e.box_shadows.is_empty()),
            "unpressed segment should have no elevation in {scheme:?}"
        );
        let preview_bg = app
            .screen()
            .view_style("role:button[Preview]")?
            .and_then(|s| s.background_color);
        assert_eq!(
            preview_bg, None,
            "unpressed segment should be transparent at rest in {scheme:?}"
        );

        let muted_fg = app.screen().span_style("text:ref-muted-fg")?.color.0;
        let preview_fg = app.screen().span_style("text:Preview")?.color.0;
        assert_eq!(
            preview_fg, muted_fg,
            "unpressed segment text should resolve to muted_foreground in {scheme:?}"
        );
    }
    Ok(())
}
