//! The theme reaches a running engine: every role a screen names resolves, and the app's own
//! tokens are the ones from `theme.json`, not a fallback.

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
        "canvas",
        "modal",
        "modal-backdrop",
        "inverted",
        "tag-surface",
        "kbd-surface",
        "progress-track",
        "switch-on",
    ] {
        assert!(
            theme.color(role).is_some(),
            "missing Mochi custom token `{role}` in theme.json"
        );
    }
    assert_eq!(theme.radius.0, 6.0, "expected Mochi radius=6");
    assert_eq!(theme.number("radius-card"), Some(8.0));
    assert_eq!(theme.number("radius-kbd"), Some(4.0));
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
    app.wait_for("text:/radius=6 radius_card=Some\\(8\\.0\\) radius_kbd=Some\\(4\\.0\\)/")?;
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
            ("primary-hover", tokens::primary_hover()),
            ("primary-active", tokens::primary_active()),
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
            ("input-border-active", tokens::input_border_active()),
            ("input-placeholder", tokens::input_placeholder()),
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
    app.wait_for("text:/all_match=true std_match=true rc=8 rk=4 mw=540 rw=708 smin=180 smax=360/")?;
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
