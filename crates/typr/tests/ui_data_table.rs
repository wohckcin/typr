//! The data table: its rows and titles draw in the app's type, in the theme's colours.

use nsh_core::platform::ColorScheme;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::ui::data_table::{Column, data_table};

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    let column = |key: &'static str, title: &'static str| Column::new(key, title, Points(120.0));
    view().flex_1().child(
        data_table()
            .accessibility_label(Some("Cards".into()))
            .columns(vec![column("name", "Name"), column("due", "Due")])
            .rows(vec![
                vec!["alfa".into(), "New".into()],
                vec!["beta".into(), "Due".into()],
            ])
            .row_ids(vec![1, 2])
            .selected(Some(2)),
    )
}

/// Body text in the theme's foreground, which a cell must match.
#[component]
fn ForegroundRef() -> impl IntoElement {
    typr::ui::tokens::install();
    text("alfa").text_color(typr::ui::tokens::foreground)
}

fn start<C: Component<Props = ()>>(scheme: ColorScheme) -> Result<Headless, String> {
    let mut config = EngineConfig::new(Root::of::<C>());
    config.environment.color_scheme = scheme;
    let mut app = Headless::start(config).map_err(|e| e.to_string())?;
    app.first_render()?;
    Ok(app)
}

/// The packed colour of `selector`'s text in the table in `scheme`.
fn colour(scheme: ColorScheme, selector: &str) -> Result<u32, String> {
    let mut app = start::<Probe>(scheme)?;
    for shown in [
        "text:Name",
        "text:Due",
        "text:alfa",
        "text:beta",
        "text:New",
    ] {
        app.wait_for(shown)?;
    }
    Ok(app.screen().span_style(selector)?.color.0)
}

/// The theme's foreground in `scheme`.
fn foreground(scheme: ColorScheme) -> Result<u32, String> {
    let mut app = start::<ForegroundRef>(scheme)?;
    app.wait_for("text:alfa")?;
    Ok(app.screen().span_style("text:alfa")?.color.0)
}

#[test]
fn data_table_draws_its_rows() -> Result<(), String> {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        assert_eq!(
            colour(scheme, "text:alfa")?,
            foreground(scheme)?,
            "a cell is not in the theme's foreground in {scheme:?}"
        );
    }
    for selector in ["text:alfa", "text:Name"] {
        let (light, dark) = (
            colour(ColorScheme::Light, selector)?,
            colour(ColorScheme::Dark, selector)?,
        );
        assert_ne!(
            light, dark,
            "{selector} keeps one colour in both appearances"
        );
    }
    Ok(())
}
