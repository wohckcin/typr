//! The data table: its rows and titles draw in the app's type, in the theme's colours.

use std::collections::BTreeSet;

use nsh_core::Checked;
use nsh_core::platform::ColorScheme;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::pages::library::Filter;
use typr::pages::table::table;
use typr::ui::data_table::{Column, data_table};
use typr_core::model::{CardSummary, Snapshot};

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

/// The table page over cards "alfa" and "beta", with "beta" chosen.
#[component]
fn Page() -> impl IntoElement {
    typr::ui::tokens::install();
    let picked = signal(BTreeSet::new());
    let chosen = signal(Some(2));
    let cards = computed(|| {
        [(1, "alfa"), (2, "beta")]
            .map(|(id, preview)| {
                let mut card = CardSummary::default();
                card.id = id;
                card.markdown = preview.into();
                card
            })
            .to_vec()
    });
    let filter = signal(Filter::for_scope(&Snapshot::default(), None));
    view()
        .flex_1()
        .child(table(cards, filter, chosen, picked, |_| {}))
}

#[test]
fn a_selected_row_differs_from_the_table_background() -> Result<(), String> {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let mut app = start::<Page>(scheme)?;
        app.wait_for("text:beta")?;
        let fill = |selector: &str| {
            app.screen()
                .view_style(selector)
                .map(|style| style.and_then(|s| s.background_color))
        };
        // Row 0 is "alfa", unselected, on the table's background; row 1 is "beta".
        assert!(app.screen().selected("role:row >> nth=1")?);
        let (plain, selected) = (fill("role:row >> nth=0")?, fill("role:row >> nth=1")?);
        assert!(selected.is_some(), "no fill in {scheme:?}");
        assert_ne!(
            selected, plain,
            "the selected row is the background's colour in {scheme:?}"
        );
    }
    Ok(())
}

#[test]
fn a_shift_picked_row_is_marked() -> Result<(), String> {
    let mut app = start::<Page>(ColorScheme::Light)?;
    app.wait_for("text:beta")?;
    assert_eq!(app.screen().count("role:checkbox")?, 0);
    app.hold_keys("shift", true)?;
    app.press("text:beta")?;
    app.hold_keys("shift", false)?;
    app.wait_for("role:checkbox[Select beta]")?;
    assert_eq!(app.screen().count("role:checkbox")?, 1, "only that row");
    assert_eq!(app.screen().count("id:checkbox-check")?, 1);
    assert_eq!(
        app.screen()
            .accessibility_state("role:checkbox[Select beta]")?
            .checked,
        Some(Checked::True)
    );
    // The mark takes the pick back, as the grid's box does.
    app.press("role:checkbox[Select beta]")?;
    app.wait_for("text:beta")?;
    assert_eq!(app.screen().count("role:checkbox")?, 0);
    Ok(())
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
