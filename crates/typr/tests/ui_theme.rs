//! The theme reaches a running engine: every role a screen names resolves, and the app's own
//! tokens are the ones from `theme.json`, not a fallback.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use nsh_core::MountItem;
use nsh_core::platform::ColorScheme;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

/// Renders what the tokens resolve to, so a test reads them where the engine has set them.
#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    view().child(text(move || {
        let theme = nsh_base::theme();
        let backdrop = typr::ui::tokens::review_backdrop();
        format!(
            "custom={} differs={} is_background={} radius={} radius_card={:?} radius_kbd={:?}",
            theme.color("review-backdrop").is_some(),
            backdrop.light != backdrop.dark,
            backdrop == theme.background,
            typr::ui::tokens::radius().0,
            theme.number("radius-card"),
            theme.number("radius-kbd"),
        )
    }))
}

fn start() -> Headless {
    Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap()
}

#[test]
fn from_json_lenient_has_no_ignored_tokens() {
    let (theme, ignored) = nsh_base::Theme::from_json_lenient(typr::ui::tokens::THEME)
        .expect("theme.json parses cleanly");
    assert!(
        ignored.is_empty(),
        "theme.json had ignored entries: {ignored:?}"
    );
    for role in [
        "chrome",
        "pane",
        "pane-border",
        "canvas",
        "modal",
        "modal-backdrop",
        "settings-detail",
        "settings-card",
        "dialog-footer",
        "selection-row",
        "selection-row-foreground",
        "popup-badge",
        "inverted",
        "danger",
        "danger-foreground",
        "tag-surface",
        "kbd-surface",
        "progress-track",
        "switch-on",
    ] {
        assert!(
            theme.color(role).is_some(),
            "missing Nex custom token `{role}` in theme.json"
        );
    }
    assert_eq!(theme.radius.0, 8.0, "expected Nex radius=8");
    assert_eq!(theme.number("radius-card"), Some(10.0));
    assert_eq!(theme.number("radius-panel"), Some(12.0));
    assert_eq!(theme.number("radius-field"), Some(6.0));
    assert_eq!(theme.number("radius-kbd"), Some(6.0));
}

#[test]
fn the_apps_own_token_resolves_in_both_appearances() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:/custom=true differs=true is_background=false/")?;
    Ok(())
}

#[test]
fn the_radius_is_the_themes() -> Result<(), String> {
    let mut app = start();
    app.wait_for("text:/radius=8 radius_card=Some\\(10\\.0\\) radius_kbd=Some\\(6\\.0\\)/")?;
    Ok(())
}

/// Renders what the success role resolves to, read where the engine has set the tokens.
#[component]
fn SuccessProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    view().child(text(move || {
        let theme = nsh_base::theme();
        let success = typr::ui::tokens::success();
        format!(
            "success_set={} success_differs={} success_is_foreground={}",
            theme.color("success").is_some(),
            success.light != success.dark,
            success == theme.foreground,
        )
    }))
}

#[test]
fn the_success_colour_is_set_and_differs_in_each_appearance() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<SuccessProbe>())).unwrap();
    app.wait_for("text:/success_set=true success_differs=true success_is_foreground=false/")?;
    Ok(())
}

/// Verifies every Mochi typed token accessor resolves on a running engine.
#[component]
fn MochiAccessorsProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    view().child(text(|| {
        use typr::ui::tokens;
        let theme = nsh_base::theme();
        let all_match = [
            ("canvas", tokens::canvas()),
            ("modal", tokens::modal()),
            ("modal-backdrop", tokens::modal_backdrop()),
            ("card-hover", tokens::card_hover()),
            ("card-border", tokens::card_border()),
            ("card-dashed-border", tokens::card_dashed_border()),
            ("card-dashed-foreground", tokens::card_dashed_foreground()),
            ("card-dashed-hover", tokens::card_dashed_hover()),
            ("button-surface", tokens::button_surface()),
            ("button-hover", tokens::button_hover()),
            ("button-active", tokens::button_active()),
            ("button-border", tokens::button_border()),
            ("primary-border", tokens::primary_border()),
            ("inverted", tokens::inverted()),
            ("inverted-hover", tokens::inverted_hover()),
            ("inverted-active", tokens::inverted_active()),
            ("inverted-foreground", tokens::inverted_foreground()),
            ("tooltip-surface", tokens::tooltip_surface()),
            ("tooltip-foreground", tokens::tooltip_foreground()),
            ("destructive-surface", tokens::destructive_surface()),
            ("destructive-hover", tokens::destructive_hover()),
            ("destructive-active", tokens::destructive_active()),
            ("destructive-border", tokens::destructive_border()),
            ("success-surface", tokens::success_surface()),
            ("accent-badge-surface", tokens::accent_badge_surface()),
            ("link", tokens::link()),
            ("tag-surface", tokens::tag_surface()),
            ("tag-hover", tokens::tag_hover()),
            ("tag-foreground", tokens::tag_foreground()),
            ("kbd-surface", tokens::kbd_surface()),
            ("kbd-border", tokens::kbd_border()),
            ("kbd-foreground", tokens::kbd_foreground()),
            ("cloze-surface", tokens::cloze_surface()),
            ("cloze-hover", tokens::cloze_hover()),
            ("progress-track", tokens::progress_track()),
            ("progress-fill", tokens::progress_fill()),
            ("progress-fill-strong", tokens::progress_fill_strong()),
            ("progress-fill-red", tokens::progress_fill_red()),
            ("switch-off", tokens::switch_off()),
            ("switch-on", tokens::switch_on()),
            ("sidebar-hover", tokens::sidebar_hover()),
            ("sidebar-selected", tokens::sidebar_selected()),
            ("sidebar-pressed", tokens::sidebar_pressed()),
            ("control-border", tokens::control_border()),
            ("input-border-active", tokens::input_border_active()),
            ("input-placeholder", tokens::input_placeholder()),
            ("disabled-surface", tokens::disabled_surface()),
            ("disabled-foreground", tokens::disabled_foreground()),
            ("segment-track", tokens::segment_track()),
            ("segment-selected", tokens::segment_selected()),
            ("on-inverted-hover", tokens::on_inverted_hover()),
            ("on-inverted-active", tokens::on_inverted_active()),
            ("chrome", tokens::chrome()),
            ("pane", tokens::pane()),
            ("pane-border", tokens::pane_border()),
            ("settings-detail", tokens::settings_detail()),
            ("settings-card", tokens::settings_card()),
            ("dialog-footer", tokens::dialog_footer()),
            ("selection-row", tokens::selection_row()),
            (
                "selection-row-foreground",
                tokens::selection_row_foreground(),
            ),
            ("popup-badge", tokens::popup_badge()),
            ("danger", tokens::danger()),
            ("danger-hover", tokens::danger_hover()),
            ("danger-active", tokens::danger_active()),
            ("danger-foreground", tokens::danger_foreground()),
        ]
        .into_iter()
        .all(|(key, actual)| theme.color(key) == Some(actual));

        let std_match = tokens::sidebar_bg() == theme.sidebar
            && tokens::sidebar_foreground() == theme.sidebar_foreground
            && tokens::sidebar_border() == theme.sidebar_border
            && tokens::input() == theme.input
            && tokens::muted() == theme.muted;

        format!(
            "all_match={} std_match={} rc={} rk={} mw={} rw={} smin={} smax={}",
            all_match,
            std_match,
            tokens::radius_card().0,
            tokens::radius_kbd().0,
            tokens::modal_max_width().0,
            tokens::reading_max_width().0,
            tokens::sidebar_min_width().0,
            tokens::sidebar_max_width().0,
        )
    }))
}

#[test]
fn mochi_typed_token_accessors_match_theme() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<MochiAccessorsProbe>())).unwrap();
    app.wait_for(
        "text:/all_match=true std_match=true rc=10 rk=6 mw=540 rw=708 smin=180 smax=360/",
    )?;
    Ok(())
}
/// The tooltip's keycap label reads on its bubble in both appearances (WCAG AA, 4.5:1).
#[component]
fn TooltipKeycapContrastProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    view().child(text(|| {
        use typr::ui::tokens;
        let (bubble, surface, label) = (
            tokens::tooltip_surface(),
            tokens::tooltip_kbd_surface(),
            tokens::tooltip_kbd_foreground(),
        );
        let ratio = |bubble: Hsla, surface: Hsla, label: Hsla| {
            let behind = bubble.blend(surface);
            behind.blend(label).contrast_ratio(behind)
        };
        let light = ratio(bubble.light, surface.light, label.light);
        let dark = ratio(bubble.dark, surface.dark, label.dark);
        format!(
            "readable={} light={light:.2} dark={dark:.2}",
            light >= 4.5 && dark >= 4.5
        )
    }))
}

#[test]
fn the_tooltip_keycap_reads_on_its_bubble() -> Result<(), String> {
    let mut app =
        Headless::start(EngineConfig::new(Root::of::<TooltipKeycapContrastProbe>())).unwrap();
    app.wait_for("text:/readable=true/")?;
    Ok(())
}

/// Verifies the 5-level heatmap tokens resolve from `theme.json` and differ across levels and appearances.
#[component]
fn HeatmapProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    view().child(text(|| {
        use typr::ui::tokens;
        let theme = nsh_base::theme();
        let levels = [0u8, 1, 2, 3, 4].map(tokens::heatmap_level);
        let expected = [
            theme.chart_1,
            theme.chart_2,
            theme.chart_3,
            theme.chart_4,
            theme.chart_5,
        ];
        let matches_expected = levels == expected;
        let clamp = tokens::heatmap_level(99) == levels[4];
        let differ_appearances = levels.iter().all(|c| c.light != c.dark);
        let mut distinct_light = true;
        let mut distinct_dark = true;
        for i in 0..levels.len() {
            for j in (i + 1)..levels.len() {
                if levels[i].light == levels[j].light {
                    distinct_light = false;
                }
                if levels[i].dark == levels[j].dark {
                    distinct_dark = false;
                }
            }
        }
        format!(
            "matches_expected={matches_expected} clamp={clamp} differ_appearances={differ_appearances} distinct_light={distinct_light} distinct_dark={distinct_dark}"
        )
    }))
}

#[test]
fn heatmap_levels_resolve_from_theme_and_differ_across_levels_and_appearances() -> Result<(), String>
{
    let mut app = Headless::start(EngineConfig::new(Root::of::<HeatmapProbe>())).unwrap();
    app.wait_for(
        "text:/matches_expected=true clamp=true differ_appearances=true distinct_light=true distinct_dark=true/",
    )?;
    Ok(())
}

/// The controls whose edge is a border, as the screens draw them.
#[component]
fn BorderedControlsProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .p_4()
        .gap_2()
        .child(typr::ui::input::input().accessibility_label("Name"))
        .child(typr::ui::command::command().accessibility_label("Commands"))
        .child(typr::ui::editor::editor(
            signal(String::new()),
            |_| {},
            None,
        ))
        .child(typr::ui::checkbox::checkbox().label("Pick"))
        .child(typr::ui::menu::menu_row(
            nsh_icon_lucide::Lucide::Pin,
            "Pinned only",
            typr::ui::menu::Mark::Box,
        ))
        .child(text("drawn"))
}

#[test]
fn input_and_checkbox_borders_are_seen_on_every_surface() -> Result<(), String> {
    let theme = nsh_base::Theme::from_json_lenient(typr::ui::tokens::THEME)
        .map_err(|err| err.to_string())?
        .0;
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let mut config = EngineConfig::new(Root::of::<BorderedControlsProbe>());
        config.environment.color_scheme = scheme;
        let mut app = Headless::start(config).unwrap();
        let styles = Arc::new(Mutex::new(HashMap::new()));
        let recorded = styles.clone();
        app.observe(move |_, batch| {
            for item in &batch.items {
                if let MountItem::ViewStyle { id, style } = item {
                    recorded.lock().unwrap().insert(*id, style.borders);
                }
            }
        });
        app.wait_for("drawn")?;

        let pick = |c: AdaptiveColor| match scheme {
            ColorScheme::Dark => c.dark,
            _ => c.light,
        };
        let borders: Vec<Hsla> = styles
            .lock()
            .unwrap()
            .values()
            .filter(|borders| borders.is_visible())
            .map(|borders| Hsla::from(borders.colors[0]))
            .collect();
        assert_eq!(
            borders.len(),
            5,
            "input, command field, source editor, checkbox and menu box in {scheme:?}"
        );
        for border in borders {
            for surface in [theme.background, theme.card, theme.popover] {
                let ratio = border.contrast_ratio(pick(surface));
                assert!(ratio >= 3.0, "{scheme:?} control border is {ratio:.2}:1");
            }
        }
    }
    Ok(())
}

/// Checks that every drawn text role and control track/indicator in `json` meets WCAG 2.1 contrast
/// floors in both Light and Dark appearances.
fn check_theme_contrast(json: &str) -> Result<(), String> {
    let (theme, ignored) = nsh_base::Theme::from_json_lenient(json)
        .map_err(|err| format!("theme JSON failed to parse: {err}"))?;
    if !ignored.is_empty() {
        return Err(format!("theme JSON had ignored tokens: {ignored:?}"));
    }

    let get_token = |role: &str| -> Result<AdaptiveColor, String> {
        theme
            .color(role)
            .ok_or_else(|| format!("missing theme token `{role}`"))
    };

    let background = theme.background;
    let foreground = theme.foreground;
    let muted_foreground = theme.muted_foreground;
    let sidebar = theme.sidebar;
    let sidebar_foreground = theme.sidebar_foreground;
    let destructive = theme.destructive;
    let ring = theme.ring;
    let input = theme.input;

    let button_surface = get_token("button-surface")?;
    let destructive_surface = get_token("destructive-surface")?;
    let destructive_hover = get_token("destructive-hover")?;
    let tag_surface = get_token("tag-surface")?;
    let tag_foreground = get_token("tag-foreground")?;
    let accent_badge_surface = get_token("accent-badge-surface")?;
    let link = get_token("link")?;
    let kbd_surface = get_token("kbd-surface")?;
    let kbd_foreground = get_token("kbd-foreground")?;
    let card_dashed_foreground = get_token("card-dashed-foreground")?;
    let input_placeholder = get_token("input-placeholder")?;
    let inverted = get_token("inverted")?;
    let inverted_foreground = get_token("inverted-foreground")?;
    let disabled_surface = get_token("disabled-surface")?;
    let disabled_foreground = get_token("disabled-foreground")?;
    let switch_off = get_token("switch-off")?;
    let switch_on = get_token("switch-on")?;
    let selection_row = get_token("selection-row")?;
    let selection_row_foreground = get_token("selection-row-foreground")?;
    let control_border = get_token("control-border")?;
    let sidebar_pressed = get_token("sidebar-pressed")?;
    let settings_detail = get_token("settings-detail")?;
    let danger = get_token("danger")?;
    let danger_foreground = get_token("danger-foreground")?;

    #[derive(Clone, Copy)]
    enum Base {
        Background,
        Sidebar,
    }

    struct ContrastCheck<'a> {
        role: &'a str,
        surface_name: &'a str,
        base: Base,
        overlay: Option<AdaptiveColor>,
        fg: AdaptiveColor,
        floor: f32,
    }

    let checks: &[ContrastCheck<'_>] = &[
        ContrastCheck {
            role: "foreground",
            surface_name: "background",
            base: Base::Background,
            overlay: None,
            fg: foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "foreground",
            surface_name: "secondary (a table's selected row)",
            base: Base::Background,
            overlay: Some(theme.secondary),
            fg: foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "muted-foreground",
            surface_name: "background",
            base: Base::Background,
            overlay: None,
            fg: muted_foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "muted-foreground",
            surface_name: "sidebar",
            base: Base::Sidebar,
            overlay: None,
            fg: muted_foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "sidebar-foreground",
            surface_name: "sidebar",
            base: Base::Sidebar,
            overlay: None,
            fg: sidebar_foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "destructive",
            surface_name: "background",
            base: Base::Background,
            overlay: None,
            fg: destructive,
            floor: 4.5,
        },
        ContrastCheck {
            role: "destructive",
            surface_name: "button-surface",
            base: Base::Background,
            overlay: Some(button_surface),
            fg: destructive,
            floor: 4.5,
        },
        ContrastCheck {
            role: "destructive",
            surface_name: "destructive-surface",
            base: Base::Background,
            overlay: Some(destructive_surface),
            fg: destructive,
            floor: 4.5,
        },
        ContrastCheck {
            role: "destructive",
            surface_name: "destructive-hover",
            base: Base::Background,
            overlay: Some(destructive_hover),
            fg: destructive,
            floor: 4.5,
        },
        ContrastCheck {
            role: "ring",
            surface_name: "background",
            base: Base::Background,
            overlay: None,
            fg: ring,
            floor: 3.0,
        },
        ContrastCheck {
            role: "ring",
            surface_name: "sidebar",
            base: Base::Sidebar,
            overlay: None,
            fg: ring,
            floor: 3.0,
        },
        ContrastCheck {
            role: "tag-foreground",
            surface_name: "tag-surface on background",
            base: Base::Background,
            overlay: Some(tag_surface),
            fg: tag_foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "tag-foreground",
            surface_name: "tag-surface on sidebar",
            base: Base::Sidebar,
            overlay: Some(tag_surface),
            fg: tag_foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "link",
            surface_name: "accent-badge-surface on background",
            base: Base::Background,
            overlay: Some(accent_badge_surface),
            fg: link,
            floor: 4.5,
        },
        ContrastCheck {
            role: "kbd-foreground",
            surface_name: "kbd-surface on background",
            base: Base::Background,
            overlay: Some(kbd_surface),
            fg: kbd_foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "kbd-foreground",
            surface_name: "kbd-surface on sidebar",
            base: Base::Sidebar,
            overlay: Some(kbd_surface),
            fg: kbd_foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "card-dashed-foreground",
            surface_name: "background",
            base: Base::Background,
            overlay: None,
            fg: card_dashed_foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "input-placeholder",
            surface_name: "input",
            base: Base::Background,
            overlay: Some(input),
            fg: input_placeholder,
            floor: 4.5,
        },
        ContrastCheck {
            role: "inverted-foreground",
            surface_name: "inverted",
            base: Base::Background,
            overlay: Some(inverted),
            fg: inverted_foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "disabled-foreground",
            surface_name: "disabled-surface",
            base: Base::Background,
            overlay: Some(disabled_surface),
            fg: disabled_foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "switch-off",
            surface_name: "background",
            base: Base::Background,
            overlay: None,
            fg: switch_off,
            floor: 3.0,
        },
        ContrastCheck {
            role: "control-border",
            surface_name: "background",
            base: Base::Background,
            overlay: None,
            fg: control_border,
            floor: 3.0,
        },
        ContrastCheck {
            role: "control-border",
            surface_name: "card",
            base: Base::Background,
            overlay: Some(theme.card),
            fg: control_border,
            floor: 3.0,
        },
        ContrastCheck {
            role: "control-border",
            surface_name: "popover",
            base: Base::Background,
            overlay: Some(theme.popover),
            fg: control_border,
            floor: 3.0,
        },
        ContrastCheck {
            role: "switch-off",
            surface_name: "card",
            base: Base::Background,
            overlay: Some(theme.card),
            fg: switch_off,
            floor: 3.0,
        },
        ContrastCheck {
            role: "switch-off",
            surface_name: "popover",
            base: Base::Background,
            overlay: Some(theme.popover),
            fg: switch_off,
            floor: 3.0,
        },
        ContrastCheck {
            role: "control-border",
            surface_name: "sidebar",
            base: Base::Sidebar,
            overlay: None,
            fg: control_border,
            floor: 3.0,
        },
        ContrastCheck {
            role: "control-border",
            surface_name: "input",
            base: Base::Background,
            overlay: Some(input),
            fg: control_border,
            floor: 3.0,
        },
        ContrastCheck {
            role: "control-border",
            surface_name: "settings-detail",
            base: Base::Background,
            overlay: Some(settings_detail),
            fg: control_border,
            floor: 3.0,
        },
        ContrastCheck {
            role: "muted-foreground",
            surface_name: "sidebar-pressed",
            base: Base::Sidebar,
            overlay: Some(sidebar_pressed),
            fg: muted_foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "switch-on",
            surface_name: "background",
            base: Base::Background,
            overlay: None,
            fg: switch_on,
            floor: 3.0,
        },
        ContrastCheck {
            role: "primary-foreground",
            surface_name: "primary",
            base: Base::Background,
            overlay: Some(theme.primary),
            fg: theme.primary_foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "selection-row-foreground",
            surface_name: "selection-row",
            base: Base::Background,
            overlay: Some(selection_row),
            fg: selection_row_foreground,
            floor: 4.5,
        },
        ContrastCheck {
            role: "danger-foreground",
            surface_name: "danger",
            base: Base::Background,
            overlay: Some(danger),
            fg: danger_foreground,
            floor: 4.5,
        },
    ];

    let mut failures = Vec::new();
    let mut muted_bg_ratio = |appearance: &str, pick: fn(AdaptiveColor) -> Hsla| -> f32 {
        let mut muted_ratio = 0.0;
        for check in checks {
            let base = match check.base {
                Base::Background => pick(background),
                Base::Sidebar => pick(sidebar),
            };
            let surface = match check.overlay {
                Some(ov) => base.blend(pick(ov)),
                None => base,
            };
            let ratio = surface.blend(pick(check.fg)).contrast_ratio(surface);
            if ratio < check.floor {
                failures.push(format!(
                    "{appearance} `{}` on `{}` contrast {ratio:.2}:1 is below {:.1}:1",
                    check.role, check.surface_name, check.floor
                ));
            }
            if check.role == "muted-foreground" && check.surface_name == "background" {
                muted_ratio = ratio;
            }
        }
        muted_ratio
    };

    let light_muted_fg_ratio = muted_bg_ratio("light", |c| c.light);
    let dark_muted_fg_ratio = muted_bg_ratio("dark", |c| c.dark);

    let spread = (light_muted_fg_ratio - dark_muted_fg_ratio).abs();
    if spread > 2.0 {
        failures.push(format!(
            "muted-foreground contrast spread between light ({light_muted_fg_ratio:.2}:1) and dark ({dark_muted_fg_ratio:.2}:1) is {spread:.2} (> 2.0)"
        ));
    }

    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}

#[test]
fn all_drawn_text_and_control_roles_meet_wcag_contrast_floors() {
    if let Err(err) = check_theme_contrast(typr::ui::tokens::THEME) {
        panic!("WCAG contrast gate failed:\n{err}");
    }
}

#[test]
fn bad_token_fails_contrast_check_with_role_surface_appearance_and_ratio() {
    let mutated = typr::ui::tokens::THEME.replacen(
        "\"muted-foreground\": \"#596068\"",
        "\"muted-foreground\": \"#c8ccd0\"",
        1,
    );
    assert_ne!(
        mutated,
        typr::ui::tokens::THEME,
        "expected test to mutate light.muted-foreground"
    );

    let err = check_theme_contrast(&mutated).expect_err("low-contrast muted-foreground must fail");
    assert!(err.contains("muted-foreground"), "missing role in: {err}");
    assert!(err.contains("background"), "missing surface in: {err}");
    assert!(err.contains("light"), "missing appearance in: {err}");
    assert!(err.contains(":1"), "missing formatted ratio in: {err}");
}

/// The unfilled part of a progress bar and a tag's chip are told from the card in dark, and a
/// tag's words still read on the chip, resting or hovered.
#[test]
fn progress_tracks_and_tag_chips_are_seen_on_a_dark_card() {
    let (theme, _) =
        nsh_base::Theme::from_json_lenient(typr::ui::tokens::THEME).expect("theme.json parses");
    let card = theme.card.dark;
    let role = |name: &str| theme.color(name).expect(name).dark;
    for name in ["progress-track", "tag-surface"] {
        let ratio = card.blend(role(name)).contrast_ratio(card);
        assert!(ratio >= 1.3, "dark `{name}` on card is {ratio:.2}:1");
    }
    for name in ["tag-surface", "tag-hover"] {
        let surface = card.blend(role(name));
        let ratio = surface
            .blend(role("tag-foreground"))
            .contrast_ratio(surface);
        assert!(ratio >= 4.5, "dark tag text on `{name}` is {ratio:.2}:1");
    }
}
