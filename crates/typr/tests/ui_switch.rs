//! A checkbox and a switch report the value they ask for; the app writes it back.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use nsh_core::platform::ColorScheme;
use nsh_core::{AccessibilityRole, Checked, MountItem, NodeId, TransformKind, prelude::*};
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::ui::{checkbox::checkbox, switch::switch, tokens};

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    let box_on = signal(false);
    let switch_on = signal(false);
    view()
        .gap_2()
        .child(
            checkbox()
                .label("Remember")
                .checked(move || box_on.get())
                .on_change(move |next: &bool| box_on.set(*next)),
        )
        .child(
            switch()
                .label("Sound")
                .checked(move || switch_on.get())
                .on_change(move |next: &bool| switch_on.set(*next)),
        )
        .child(text(move || {
            format!("box={} switch={}", box_on.get(), switch_on.get())
        }))
}

fn start() -> Headless {
    Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap()
}

#[test]
fn pressing_the_checkbox_checks_it() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:/box=false/")?;
    app.press("role:checkbox[Remember]")?;
    app.wait_for("text:/box=true/")?;
    app.press("role:checkbox[Remember]")?;
    app.wait_for("text:/box=false/")?;
    Ok(())
}

#[test]
fn pressing_the_switch_turns_it_on() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:/switch=false/")?;
    app.press("role:switch[Sound]")?;
    app.wait_for("text:/switch=true/")?;
    Ok(())
}

#[test]
fn checkbox_shows_checked_indicator_only_when_checked() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:/box=false/")?;
    let a11y = app
        .screen()
        .accessibility(Some("role:checkbox[Remember]"))?
        .ok_or("checkbox missing from accessibility tree")?;
    assert_eq!(a11y.role, Some(AccessibilityRole::Checkbox));
    assert_eq!(a11y.checked, Some(Checked::False));
    assert!(
        !app.screen()
            .matches("role:checkbox[Remember] >> id:checkbox-check")?
    );

    app.press("role:checkbox[Remember]")?;
    app.wait_for("text:/box=true/")?;
    assert_eq!(
        app.screen()
            .accessibility_state("role:checkbox[Remember]")?
            .checked,
        Some(Checked::True)
    );
    assert!(
        app.screen()
            .matches("role:checkbox[Remember] >> id:checkbox-check")?
    );
    let indicator = app
        .screen()
        .layout("role:checkbox[Remember] >> id:checkbox-check")?
        .ok_or("checked indicator missing layout")?;
    assert!(!indicator.hidden && !indicator.clipped);

    app.press("role:checkbox[Remember]")?;
    app.wait_for("text:/box=false/")?;
    assert!(
        !app.screen()
            .matches("role:checkbox[Remember] >> id:checkbox-check")?
    );
    Ok(())
}

#[test]
fn switch_preserves_role_and_toggles_under_reduced_motion() -> Result<(), String> {
    let mut config = EngineConfig::new(Root::of::<Probe>());
    config.environment.reduce_motion = true;
    let mut app = Headless::start(config).unwrap();

    app.wait_for("text:/switch=false/")?;
    let a11y = app
        .screen()
        .accessibility(Some("role:switch[Sound]"))?
        .ok_or("switch missing from accessibility tree")?;
    assert_eq!(a11y.role, Some(AccessibilityRole::Switch));
    assert_eq!(a11y.checked, Some(Checked::False));

    app.press("role:switch[Sound]")?;
    app.wait_for("text:/switch=true/")?;
    assert_eq!(
        app.screen()
            .accessibility_state("role:switch[Sound]")?
            .checked,
        Some(Checked::True)
    );

    app.press("role:switch[Sound]")?;
    app.wait_for("text:/switch=false/")?;
    assert_eq!(
        app.screen()
            .accessibility_state("role:switch[Sound]")?
            .checked,
        Some(Checked::False)
    );
    Ok(())
}

#[test]
fn disabled_switch_refuses_presses_and_uses_accessibility_label() -> Result<(), String> {
    #[component]
    fn DisabledProbe() -> impl IntoElement {
        typr::ui::tokens::install();
        let on = signal(false);
        view()
            .p_4()
            .gap_2()
            .child(
                switch()
                    .checked(move || on.get())
                    .disabled(true)
                    .accessibility_label(Some("Cloud sync".into()))
                    .on_change(move |next: &bool| on.set(*next)),
            )
            .child(text(move || format!("on={}", on.get())))
    }

    let mut app = Headless::start(EngineConfig::new(Root::of::<DisabledProbe>())).unwrap();
    app.wait_for("text:on=false")?;
    let a11y = app
        .screen()
        .accessibility(Some("role:switch[Cloud sync]"))?
        .ok_or("disabled switch missing from accessibility tree")?;
    assert_eq!(a11y.role, Some(AccessibilityRole::Switch));
    assert_eq!(a11y.checked, Some(Checked::False));
    assert!(
        app.screen()
            .accessibility_state("role:switch[Cloud sync]")?
            .disabled
    );

    assert!(app.press("role:switch[Cloud sync]").is_err());
    app.wait_for("text:on=false")?;
    assert_eq!(
        app.screen()
            .accessibility_state("role:switch[Cloud sync]")?
            .checked,
        Some(Checked::False)
    );
    Ok(())
}

#[test]
fn disabled_switch_uses_disabled_tokens_without_half_opacity() -> Result<(), String> {
    #[component]
    fn DisabledTokensProbe() -> impl IntoElement {
        tokens::install();
        let on = signal(true);
        let off = signal(false);
        let changes = signal(0_u32);
        view()
            .p_4()
            .gap_2()
            .child(
                switch()
                    .label("Auto backup")
                    .checked(move || on.get())
                    .disabled(true)
                    .on_change(move |next: &bool| {
                        on.set(*next);
                        changes.update(|n| *n += 1);
                    }),
            )
            .child(
                switch()
                    .label("Offline cache")
                    .checked(move || off.get())
                    .disabled(true)
                    .on_change(move |next: &bool| {
                        off.set(*next);
                        changes.update(|n| *n += 1);
                    }),
            )
            .child(text("ref-disabled-fg").text_color(tokens::disabled_foreground))
            .child(
                view()
                    .test_id("ref-disabled-bg")
                    .size(tokens::points(12.0))
                    .bg(tokens::disabled_surface),
            )
            .child(text(move || {
                if nsh_base::theme().color("disabled-foreground").is_none() {
                    return "tokens-waiting".to_owned();
                }
                format!("changes={}", changes.get())
            }))
    }

    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let mut config = EngineConfig::new(Root::of::<DisabledTokensProbe>());
        config.environment.color_scheme = scheme;
        config.environment.reduce_motion = true;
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

        app.wait_for("text:changes=0")?;

        let expected_fg = app.screen().span_style("text:ref-disabled-fg")?.color.0;
        let expected_bg = app
            .screen()
            .view_style("id:ref-disabled-bg")?
            .and_then(|s| s.background_color);
        let nodes = app.screen().layout_nodes();

        let mut thumb_translate_x = |label: &str| -> Result<f32, String> {
            let selector = format!("role:switch[{label}]");
            let switch_style = app
                .screen()
                .view_style(&selector)?
                .ok_or_else(|| format!("{selector} missing view_style"))?;
            assert_eq!(
                switch_style.effective_opacity, 1.0,
                "disabled switch should not use opacity(0.5) in {scheme:?}"
            );
            assert_eq!(
                app.screen().span_style(&format!("text:{label}"))?.color.0,
                expected_fg,
                "disabled switch label should use disabled_foreground in {scheme:?}"
            );

            let switch_layout = app
                .screen()
                .layout(&selector)?
                .ok_or_else(|| format!("{selector} missing layout"))?;
            let track_id = nodes
                .iter()
                .find(|n| {
                    n.bounds == switch_layout.bounds
                        && nodes
                            .iter()
                            .any(|c| c.parent == n.id && (c.bounds.size.width.0 - 36.0).abs() < 0.5)
                })
                .and_then(|switch_node| {
                    nodes.iter().find(|c| {
                        c.parent == switch_node.id && (c.bounds.size.width.0 - 36.0).abs() < 0.5
                    })
                })
                .map(|n| n.id)
                .ok_or_else(|| format!("{label} track node missing"))?;
            let track_bg = app
                .screen()
                .view_style(&format!("view:{track_id}"))?
                .and_then(|s| s.background_color);
            assert_eq!(
                track_bg, expected_bg,
                "disabled switch track should use disabled_surface in {scheme:?}"
            );

            let thumb_id = nodes
                .iter()
                .find(|n| n.parent == track_id && (n.bounds.size.width.0 - 16.0).abs() < 0.5)
                .map(|n| n.id)
                .ok_or_else(|| format!("{label} thumb node missing"))?;
            let styles = styles.lock().unwrap();
            let thumb_style = styles
                .get(&thumb_id)
                .ok_or_else(|| format!("{label} thumb missing ViewStyle"))?;
            let tx = thumb_style
                .transform
                .ops()
                .iter()
                .find(|op| op.kind == TransformKind::TranslateX)
                .map_or(0.0, |op| op.value);

            assert!(!app.screen().enabled(&selector)?);
            assert!(app.press(&selector).is_err());
            Ok(tx)
        };

        let checked_tx = thumb_translate_x("Auto backup")?;
        let unchecked_tx = thumb_translate_x("Offline cache")?;
        assert!(
            (checked_tx - 16.0).abs() < 0.01,
            "checked + disabled switch thumb should stay translated to 16pt in {scheme:?}, got {checked_tx}"
        );
        assert!(
            unchecked_tx.abs() < 0.01,
            "unchecked + disabled switch thumb should rest at 0pt in {scheme:?}, got {unchecked_tx}"
        );
        app.wait_for("text:changes=0")?;
    }
    Ok(())
}
