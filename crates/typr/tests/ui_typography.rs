use nsh_core::FontVariant;
use nsh_core::platform::ColorScheme;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::ui::data_table::{Column, data_table};
use typr::ui::rows::inline_heading_button;
use typr::ui::status::{badge, empty, keycap};
use typr::ui::typography::{self, TypographyExt};

#[component]
fn RolesShowcase() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .child(text("Page Title").role_page_title())
        .child(text("42").role_big_number())
        .child(text("Done!").role_hero_title())
        .child(text("Section").role_section_title())
        .child(text("Subsection").role_subsection_title())
        .child(text("Body plain").role_body())
        .child(text("Body copy").role_body_pretty())
        .child(
            text("Prose")
                .text_size(typr::ui::tokens::points(22.0))
                .role_prose(),
        )
        .child(text("Meta").role_meta())
        .child(text("Eyebrow").role_eyebrow())
        .child(text("/tmp/lib").text_xs().role_mono())
        .child(text("99").text_xs().role_numeric())
        .child(text(typography::mono_family()).test_id("mono-family"))
}

#[test]
fn typography_roles_resolve_spec_metrics() {
    let mut config = EngineConfig::new(Root::of::<RolesShowcase>());
    config.environment.color_scheme = ColorScheme::Light;
    let mut app = Headless::start(config).expect("starts");
    app.first_render().expect("renders");

    let page = app.screen().span_style("text:Page Title").unwrap();
    assert_eq!(page.font_size.0, 28.0);
    assert_eq!(page.font_weight, FontWeight::BOLD.0);
    assert!((page.letter_spacing.0 - (-0.6)).abs() < 1e-3);
    assert!((page.line_height_multiple - 1.2).abs() < 1e-3);

    let big = app.screen().span_style("text:42").unwrap();
    assert_eq!(big.font_size.0, 28.0);
    assert_eq!(big.font_weight, FontWeight::BOLD.0);
    assert!((big.letter_spacing.0 - (-0.6)).abs() < 1e-3);
    assert!((big.line_height_multiple - 1.15).abs() < 1e-3);
    assert!(big.font_variant.has(FontVariant::TABULAR_NUMS));

    let hero = app.screen().span_style("text:Done!").unwrap();
    assert_eq!(hero.font_weight, FontWeight::BOLD.0);
    assert!((hero.letter_spacing.0 - (-0.4)).abs() < 1e-3);
    assert!((hero.line_height_multiple - 1.25).abs() < 1e-3);

    let section = app.screen().span_style("text:Section").unwrap();
    assert_eq!(section.font_weight, FontWeight::SEMIBOLD.0);
    assert!((section.letter_spacing.0 - (-0.2)).abs() < 1e-3);
    assert!((section.line_height_multiple - 1.35).abs() < 1e-3);

    let subsection = app.screen().span_style("text:Subsection").unwrap();
    assert_eq!(subsection.font_weight, FontWeight::SEMIBOLD.0);
    assert!((subsection.line_height_multiple - 1.4).abs() < 1e-3);

    let body = app.screen().span_style("text:Body plain").unwrap();
    assert!((body.line_height_multiple - 1.5).abs() < 1e-3);

    let body_pretty = app.screen().span_style("text:Body copy").unwrap();
    assert!((body_pretty.line_height_multiple - 1.5).abs() < 1e-3);

    let prose = app.screen().span_style("text:Prose").unwrap();
    assert_eq!(prose.font_size.0, 22.0);
    assert!((prose.line_height_multiple - 1.6).abs() < 1e-3);

    let meta = app.screen().span_style("text:Meta").unwrap();
    assert!((meta.line_height_multiple - 1.4).abs() < 1e-3);

    let eyebrow = app.screen().span_style("text:Eyebrow").unwrap();
    assert_eq!(eyebrow.font_weight, FontWeight::MEDIUM.0);
    assert!((eyebrow.letter_spacing.0 - 0.2).abs() < 1e-3);
    assert!((eyebrow.line_height_multiple - 1.35).abs() < 1e-3);

    let mono = app.screen().span_style("text:/^\\/tmp\\/lib$/").unwrap();
    assert!(mono.font_family.is_some());
    assert!(mono.font_variant.has(FontVariant::TABULAR_NUMS));
    assert!((mono.line_height_multiple - 1.45).abs() < 1e-3);

    let numeric = app.screen().span_style("text:99").unwrap();
    assert!(numeric.font_variant.has(FontVariant::TABULAR_NUMS));
}

#[test]
fn typography_roles_scale_with_font_scale_and_editor_tokens_hold() {
    let mut config = EngineConfig::new(Root::of::<RolesShowcase>());
    config.environment.font_scale = 1.25;
    let mut app = Headless::start(config).expect("starts");
    app.first_render().expect("renders");

    let big = app.screen().span_style("text:42").unwrap();
    assert!((big.font_size.0 - 35.0).abs() < 0.1);
    assert!(big.font_variant.has(FontVariant::TABULAR_NUMS));
    assert_eq!(typography::editor_font_size().0, 14.0);
    assert_eq!(typography::editor_line_height().0, 25.0);
    assert!(app.screen().shows("monospace"));
}

#[component]
fn ComponentsShowcase() -> impl IntoElement {
    typr::ui::tokens::install();
    view()
        .flex_1()
        .child(keycap().chord("⌘K"))
        .child(badge().label("17"))
        .child(empty().message("No cards yet").child(text("Add")))
        .child(inline_heading_button("Deck Title", "Biology", || {}))
        .child(
            data_table()
                .accessibility_label(Some("Cards".into()))
                .columns(vec![
                    Column::new("name", "HeaderCol", Points(120.0)),
                    Column::new("due", "DueCol", Points(80.0)),
                ])
                .rows(vec![vec!["alfa".into(), "42".into()]])
                .row_ids(vec![1]),
        )
}

#[test]
fn ui_components_carry_spec_typography() {
    let mut config = EngineConfig::new(Root::of::<ComponentsShowcase>());
    config.environment.color_scheme = ColorScheme::Light;
    let mut app = Headless::start(config).expect("starts");
    app.wait_for("text:HeaderCol")
        .expect("table header renders");
    app.wait_for("text:alfa").expect("table cell renders");

    let keycap_style = app.screen().span_style("text:⌘K").unwrap();
    assert!(keycap_style.font_family.is_some());
    assert!(keycap_style.font_variant.has(FontVariant::TABULAR_NUMS));

    let badge_style = app.screen().span_style("text:17").unwrap();
    assert!(badge_style.font_variant.has(FontVariant::TABULAR_NUMS));

    let empty_style = app.screen().span_style("text:No cards yet").unwrap();
    assert!((empty_style.line_height_multiple - 1.5).abs() < 1e-3);

    let heading_style = app.screen().span_style("text:Biology").unwrap();
    assert_eq!(heading_style.font_size.0, 28.0);
    assert_eq!(heading_style.font_weight, FontWeight::BOLD.0);
    assert!((heading_style.letter_spacing.0 - (-0.6)).abs() < 1e-3);

    let header_cell = app.screen().span_style("text:HeaderCol").unwrap();
    assert_eq!(header_cell.font_weight, FontWeight::MEDIUM.0);
    assert!((header_cell.letter_spacing.0 - 0.2).abs() < 1e-3);

    let body_cell = app.screen().span_style("text:alfa").unwrap();
    assert!(body_cell.font_variant.has(FontVariant::TABULAR_NUMS));
}
