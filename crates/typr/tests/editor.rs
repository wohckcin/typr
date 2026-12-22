#![expect(
    clippy::let_underscore_must_use,
    reason = "tests clean up temp dirs and drive the UI best-effort"
)]
//! The card editor: each side is previewed, and a card with no content cannot be saved. Saving
//! reports the text the user wrote.

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::{DragOptions, Headless};
use typr::pages::editor::{
    Answer, CardRef, CardText, Cover, DeckChoice, Diagram, EditorMode, EditorPresentation,
    FieldValues, GroupMerge, Inspector, Leaving, MaskAdded, MaskGroup, MaskMoved, MaskRemoved,
    Template, TemplateField, attach_image, cover_box, editor, field_table, image_reference,
    leave_decision, leaving_choice, prompt_count, rect_from_corners, resolve_images,
    template_preview,
};
use typr::pages::history::Record;

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    let saved = signal(String::from("nothing saved"));
    view()
        .flex_1()
        .child(
            editor()
                .saved("Question\n---\nAnswer")
                .on_save(move |saved_card: &CardText| saved.set(saved_card.text.clone())),
        )
        .child(text(move || format!("saved={}", saved.get())))
}

#[component]
fn Empty() -> impl IntoElement {
    typr::ui::tokens::install();
    editor().saved("")
}

#[component]
fn FirstFrame() -> impl IntoElement {
    typr::ui::tokens::install();
    let heights = signal(Vec::<f32>::new());
    view()
        .w(px(780.0))
        .child(
            view()
                .on_layout(move |bounds: &Bounds<Points>| {
                    heights.update(|seen| seen.push(bounds.size.height.0))
                })
                .child(editor().saved("Question\n---\nAnswer")),
        )
        .child(text(move || format!("heights={:?}", heights.get())))
}

/// The macOS dialog scrolls to the focused source while the first frame is taller than the next and
/// keeps that offset, which hid the header's top padding.
#[test]
fn the_editor_is_no_taller_in_its_first_frame_than_after_it() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<FirstFrame>())).unwrap();
    app.wait_for("text:/^heights=\\[\\d/")?;
    app.settle();
    let shown = app.screen().texts();
    let line = shown
        .iter()
        .find(|line| line.starts_with("heights="))
        .ok_or("no heights")?;
    let heights: Vec<f32> = line
        .trim_start_matches("heights=[")
        .trim_end_matches(']')
        .split(", ")
        .filter_map(|height| height.parse().ok())
        .collect();
    assert!(
        heights.windows(2).all(|pair| pair[1] >= pair[0]),
        "the editor shrank after its first frame: {line}"
    );
    Ok(())
}

#[test]
fn each_side_of_the_card_is_previewed() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("Question")?;
    app.wait_for("Answer")?;
    Ok(())
}

#[test]
fn a_card_with_no_content_cannot_be_saved() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Empty>())).unwrap();
    app.wait_for("role:button[Save]")?;
    assert!(!app.screen().enabled("role:button[Save]")?);
    Ok(())
}

#[test]
fn pressing_save_reports_the_text() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("role:button[Save]")?;
    // A clean card has nothing to save, so the edit comes first.
    app.type_text("label:Card source", "!")?;
    app.wait_for("Unsaved")?;
    app.press("role:button[Save]")?;
    app.wait_for("text:/saved=!Question/")?;
    Ok(())
}

#[test]
fn a_clean_card_cannot_be_saved_again() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("Saved")?;
    assert!(!app.screen().enabled("role:button[Save]")?);
    let _ = app.press("role:button[Save]");
    app.settle();
    assert!(
        app.screen().shows("saved=nothing saved"),
        "a clean editor emitted Save"
    );
    Ok(())
}

#[test]
fn the_header_puts_close_last() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("role:button[Close]")?;
    assert!(app.screen().shows("Preview"));
    assert_eq!(app.screen().count("role:button[Back]")?, 0);
    Ok(())
}

fn header_probe(
    presentation: EditorPresentation,
    pinned: bool,
    reversed: bool,
) -> impl IntoElement {
    typr::ui::tokens::install();
    let log = signal(String::new());
    let note = move |what: String| log.update(|l| l.push_str(&format!("{what};")));
    view()
        .flex_1()
        .gap_2()
        .child(text(move || format!("log={}", log.get())))
        .child(
            editor()
                .saved("plain note")
                .presentation(presentation)
                .pinned(pinned)
                .reversed(reversed)
                .decks(vec![
                    DeckChoice {
                        id: 1,
                        name: "Spanish".into(),
                    },
                    DeckChoice {
                        id: 2,
                        name: "French".into(),
                    },
                ])
                .deck(Some(1))
                .on_mode(move |m: &EditorMode| note(format!("mode={m:?}")))
                .on_move(move |id: &i64| note(format!("move={id}")))
                .on_set_pinned(move |on: &bool| note(format!("pinned={on}")))
                .on_set_reverse(move |r: &Option<bool>| note(format!("reverse={r:?}")))
                .on_archive(move || note("archive".to_owned()))
                .on_delete(move || note("delete".to_owned())),
        )
}

#[component]
fn ModalHeader() -> impl IntoElement {
    header_probe(EditorPresentation::Modal, false, false)
}

#[component]
fn PinnedHeader() -> impl IntoElement {
    header_probe(EditorPresentation::Modal, true, true)
}

#[component]
fn InlineHeader() -> impl IntoElement {
    header_probe(EditorPresentation::Inline, false, false)
}

#[test]
fn the_header_reads_deck_count_status_then_modes_and_actions() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<ModalHeader>())).unwrap();
    // Wide enough for one row, so x alone gives the order.
    app.set_viewport(Size {
        width: px(1400.0),
        height: px(800.0),
    })?;
    app.wait_for("role:button[Close]")?;
    let order = [
        "role:combobox[Deck]",
        "text:note",
        "text:Saved",
        "role:button[Edit]",
        "role:button[Split]",
        "role:button[Preview]",
        "role:button[Card info]",
        "role:button[Expand]",
        "role:button[More]",
        "role:button[Save]",
        "role:button[Close]",
    ];
    let xs: Vec<f32> = order
        .iter()
        .map(|s| {
            Ok(app
                .screen()
                .layout(s)?
                .ok_or_else(|| format!("{s} is not on screen"))?
                .bounds
                .origin
                .x
                .0)
        })
        .collect::<Result<_, String>>()?;
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "{order:?} at {xs:?}");
    Ok(())
}

#[test]
fn split_is_pressed_by_default_and_a_press_reports_the_mode() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<ModalHeader>())).unwrap();
    app.wait_for("role:button[Split]")?;
    assert!(
        app.screen()
            .accessibility_state("role:button[Split]")?
            .pressed
            == Some(nsh_core::Checked::True)
    );
    app.press("role:button[Preview]")?;
    app.wait_for("text:/log=mode=Preview/")?;
    Ok(())
}

#[test]
fn choosing_a_deck_reports_a_move() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<ModalHeader>())).unwrap();
    app.wait_for("role:combobox[Deck]")?;
    app.press("role:combobox[Deck]")?;
    app.press("role:option[French]")?;
    app.wait_for("text:/log=move=2;/")?;
    Ok(())
}

#[test]
fn the_overflow_menu_pins_reverses_archives_and_deletes() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<ModalHeader>())).unwrap();
    app.wait_for("role:button[More]")?;
    // Choices (the pin, the reverse values) are checkable rows; the rest are plain ones.
    for (role, entry, logged) in [
        ("menuitemcheckbox", "Pin card", "pinned=true"),
        ("menuitemcheckbox", "Reverse sides", "reverse=Some(true)"),
        ("menuitem", "Archive card", "archive"),
        ("menuitem", "Delete card", "delete"),
    ] {
        app.press("role:button[More]")?;
        app.press(&format!("role:{role}[{entry}]"))?;
        app.wait_for_gone(
            &format!("role:{role}[{entry}]"),
            std::time::Duration::from_secs(5),
        )?;
        app.wait_for(&format!(
            "text:/log=.*{}/",
            logged.replace('(', "\\(").replace(')', "\\)")
        ))?;
    }
    Ok(())
}

#[test]
fn pin_card_shows_checked_when_pinned() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<PinnedHeader>())).unwrap();
    app.wait_for("role:button[More]")?;
    app.press("role:button[More]")?;
    app.wait_for("role:menuitemcheckbox[Pin card]")?;
    assert!(
        app.screen()
            .accessibility_state("role:menuitemcheckbox[Reverse sides]")?
            .checked
            == Some(nsh_core::Checked::True)
    );
    assert!(
        app.screen()
            .accessibility_state("role:menuitemcheckbox[Pin card]")?
            .checked
            == Some(nsh_core::Checked::True)
    );
    Ok(())
}

#[test]
fn close_on_a_dirty_card_asks() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<ModalHeader>())).unwrap();
    app.wait_for("role:button[Close]")?;
    app.type_text("label:Card source", "?")?;
    app.press("role:button[Close]")?;
    app.wait_for("role:button[Stay]")?;
    Ok(())
}

#[test]
fn inline_shows_expand_but_no_close() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<InlineHeader>())).unwrap();
    app.wait_for("role:button[Save]")?;
    assert_eq!(app.screen().count("role:button[Close]")?, 0);
    assert_eq!(app.screen().count("role:button[Expand]")?, 1);
    Ok(())
}

#[test]
fn a_hidden_answer_is_previewed_masked() {
    let shown = typr::pages::editor::preview_of("The {{hormone}} is made by the {{pancreas}}.");
    assert!(
        !shown.contains("hormone") && !shown.contains("pancreas"),
        "{shown}"
    );
}

#[test]
fn attaching_a_picture_copies_it_and_writes_its_reference() {
    let dir = tempfile::tempdir().expect("temp dir");
    let source = dir.path().join("cycle.png");
    std::fs::write(&source, b"png").expect("source");

    let root = dir.path().join("attachments");
    let name = attach_image(&source, &root).expect("attach");
    assert_eq!(name, "cycle.png");
    assert!(
        root.join(&name).is_file(),
        "the picture is copied beside the library"
    );
    assert_eq!(image_reference("cycle", &name), "![cycle](cycle.png)");
}

#[test]
fn a_picture_that_cannot_be_copied_is_refused() {
    let dir = tempfile::tempdir().expect("temp dir");
    let missing = dir.path().join("nothing.png");
    assert!(attach_image(&missing, &dir.path().join("attachments")).is_err());
}

#[component]
fn Restored() -> impl IntoElement {
    typr::ui::tokens::install();
    let typed = signal(String::from("nothing typed"));
    view()
        .gap_2()
        .child(text(move || format!("typed={}", typed.get())))
        .child(
            editor()
                .saved("saved text")
                .draft(Some(SharedString::from("half a card")))
                .attachments("/tmp/typr-edit/attachments")
                .on_draft(move |text: &CardText| typed.set(text.text.clone())),
        )
}

#[test]
fn an_unsaved_draft_opens_marked_unsaved() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Restored>())).unwrap();
    app.wait_for("half a card")?;
    app.wait_for("Unsaved")?;
    Ok(())
}

#[test]
fn typing_reaches_the_draft_and_the_preview() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Restored>())).unwrap();
    app.wait_for("half a card")?;
    // The source editor is reachable by its accessibility label; the caret starts at the top.
    app.type_text("label:Card source", "!")?;
    app.wait_for("text:/typed=!half a card/")?;
    // The preview follows the same draft: the typed text is drawn there too.
    assert!(app.screen().count("text:/!half a card/")? >= 1);
    Ok(())
}

#[test]
fn an_attachment_reference_resolves_against_the_attachments_folder() {
    use std::path::Path;
    let root = Path::new("/tmp/typr/attachments");
    assert_eq!(
        resolve_images("see ![chart](chart.png) and more", root),
        "see ![chart](/tmp/typr/attachments/chart.png) and more"
    );
    // A reference that escapes the folder, or is absolute, is left as written: the renderer draws
    // its placeholder instead of loading something outside the library.
    assert_eq!(
        resolve_images("![x](../secret.png)", root),
        "![x](../secret.png)"
    );
    assert_eq!(
        resolve_images("![x](/etc/passwd)", root),
        "![x](/etc/passwd)"
    );
    assert_eq!(resolve_images("![x](a.png)", Path::new("")), "![x](a.png)");
}

#[test]
fn the_caption_counts_prompts_not_sides() {
    assert_eq!(prompt_count("Question\n---\nAnswer"), 1);
    assert_eq!(prompt_count("just a note"), 0);
    assert_eq!(prompt_count("A {{insulin}} and a {{pancreas}}"), 1);
    assert_eq!(prompt_count("{{1::insulin}} and {{2::pancreas}}"), 2);
    assert_eq!(prompt_count("hidden {{1::a}} beats\n---\na separator"), 1);
}

#[test]
fn leaving_asks_only_when_there_is_something_to_lose() {
    assert_eq!(leaving_choice(false), Leaving::Leave);
    assert_eq!(leaving_choice(true), Leaving::Ask);
}

#[test]
fn a_template_renders_from_its_fields() {
    let fields = vec![
        ("Word".to_owned(), "gato".to_owned()),
        ("Meaning".to_owned(), "cat".to_owned()),
    ];
    assert_eq!(
        template_preview("<<Word>>\n---\n<<Meaning>>", &fields, Some("Spanish")),
        "gato\n---\ncat"
    );
    assert_eq!(template_preview("<<Missing>>", &[], None), "");
}

#[component]
fn Decision() -> impl IntoElement {
    typr::ui::tokens::install();
    let open = signal(true);
    let answered = signal(String::from("nothing answered"));
    view()
        .gap_2()
        .child(text(move || format!("answered={}", answered.get())))
        .child(leave_decision(open, move |answer| {
            answered.set(match answer {
                Answer::Save => "save".to_owned(),
                Answer::Discard => "discard".to_owned(),
            })
        }))
}

#[test]
fn the_leave_question_answers_save_discard_or_stay() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Decision>())).unwrap();
    app.wait_for("Save this card before leaving?")?;
    app.press("role:button[Discard]")?;
    app.wait_for("answered=discard")?;
    app.wait_for_gone(
        "Save this card before leaving?",
        std::time::Duration::from_secs(5),
    )?;
    Ok(())
}

#[component]
fn Fields() -> impl IntoElement {
    typr::ui::tokens::install();
    let edited = signal(String::from("nothing edited"));
    view()
        .gap_2()
        .child(text(move || format!("edited={}", edited.get())))
        .child(field_table(
            vec![
                TemplateField::new("Word", "gato"),
                TemplateField::computed("Name", "gato"),
                TemplateField::computed("Deck", "Spanish"),
            ],
            move |name, value| edited.set(format!("{name}={value}")),
        ))
}

#[test]
fn a_template_input_is_named_by_its_field() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Fields>())).unwrap();
    app.wait_for("Fields")?;
    app.type_text("label:Word", "s")?;
    app.wait_for("text:/edited=Word=gatos/")?;
    Ok(())
}

#[test]
fn the_field_table_types_a_value_and_shows_computed_rows_read_only() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Fields>())).unwrap();
    app.wait_for("Fields")?;
    assert_eq!(
        app.screen().count("text:/computed/")?,
        2,
        "both computed rows say so"
    );
    app.wait_for("Spanish")?;
    app.type_text("text:gato", "s")?;
    app.wait_for("text:/edited=Word=gatos/")?;
    Ok(())
}

#[test]
fn a_drag_across_the_picture_makes_a_fraction_rectangle() {
    let rect =
        rect_from_corners((400.0, 200.0), (200.0, 100.0), (300.0, 150.0)).expect("a rectangle");
    assert_eq!((rect.x, rect.y), (0.5, 0.5));
    assert_eq!((rect.w, rect.h), (0.25, 0.25));
    // The same fractions hold when the pane is drawn larger.
    assert_eq!(
        cover_box((800.0, 400.0), rect),
        (400.0, 200.0, 200.0, 100.0)
    );
    // A drag up and left from the same place covers the region on that side of it.
    let up_left =
        rect_from_corners((400.0, 200.0), (200.0, 100.0), (100.0, 50.0)).expect("a rectangle");
    assert_eq!(
        (up_left.x, up_left.y, up_left.w, up_left.h),
        (0.25, 0.25, 0.25, 0.25)
    );
}

#[test]
fn a_click_or_a_twitch_adds_nothing() {
    assert_eq!(
        rect_from_corners((400.0, 200.0), (100.0, 100.0), (100.0, 100.0)),
        None,
        "a click"
    );
    assert_eq!(
        rect_from_corners((400.0, 200.0), (100.0, 0.0), (102.0, 100.0)),
        None,
        "narrower than one percent"
    );
    assert_eq!(
        rect_from_corners((400.0, 200.0), (0.0, 100.0), (100.0, 101.0)),
        None,
        "shorter than one percent"
    );
    assert_eq!(
        rect_from_corners((0.0, 0.0), (0.0, 0.0), (100.0, 100.0)),
        None,
        "no pane yet"
    );
}

#[component]
fn Templated() -> impl IntoElement {
    typr::ui::tokens::install();
    view().child(
        editor()
            .saved("stored")
            .template({
                let mut template = Template::new("<<Word>>\n---\n<<Meaning>>");
                template.fields = vec![
                    TemplateField::new("Word", "gato"),
                    TemplateField::new("Meaning", "cat"),
                    TemplateField::computed("Name", "gato"),
                ];
                template.deck = Some("Spanish".to_owned());
                template
            })
            .attachments("/tmp/typr-edit/attachments"),
    )
}

#[test]
fn a_templated_card_shows_its_field_table_and_previews_the_template() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Templated>())).unwrap();
    app.wait_for("Fields")?;
    app.wait_for("gato")?;
    app.wait_for("cat")?;
    assert_eq!(
        app.screen().count("text:/computed/")?,
        1,
        "only Name is computed"
    );
    Ok(())
}

#[test]
fn a_missing_field_says_the_same_as_a_blank_one() {
    use typr::pages::editor::same_values;
    let rows = |rows: &[(&str, &str)]| -> Vec<(String, String)> {
        let own = |(name, value): &(&str, &str)| (name.to_string(), value.to_string());
        rows.iter().map(own).collect()
    };
    let cat = rows(&[("Word", "gato"), ("Meaning", "cat")]);
    assert!(same_values(&rows(&[("Word", "")]), &[]));
    assert!(same_values(&[], &rows(&[("Word", "")])));
    assert!(same_values(
        &cat,
        &rows(&[("Meaning", "cat"), ("Word", "gato")])
    ));
    assert!(!same_values(&cat, &rows(&[("Word", "gato")])));
    assert!(!same_values(&rows(&[("Word", "gato")]), &cat));
}

#[component]
fn TemplatedEdit() -> impl IntoElement {
    typr::ui::tokens::install();
    view().child(editor().saved("stored").mode(EditorMode::Edit).template({
        let mut template = Template::new("<<Word>>\n---\n<<Meaning>>");
        template.fields = vec![TemplateField::new("Word", "gato")];
        template
    }))
}

#[test]
fn a_templated_card_shows_its_field_table_in_edit_mode_without_the_preview() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<TemplatedEdit>())).unwrap();
    app.wait_for("Fields")?;
    app.wait_for("label:Card source")?;
    assert!(!app.screen().shows("text:Preview"));
    Ok(())
}

fn refused_probe(mode: EditorMode) -> impl IntoElement {
    typr::ui::tokens::install();
    editor()
        .saved("Question\n---\nAnswer")
        .mode(mode)
        .save_error(Some("Disk full".into()))
}

#[component]
fn RefusedSplit() -> impl IntoElement {
    refused_probe(EditorMode::Split)
}

#[component]
fn RefusedPreview() -> impl IntoElement {
    refused_probe(EditorMode::Preview)
}

#[test]
fn a_refused_save_is_told_beside_the_toolbar_and_in_preview_mode() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<RefusedSplit>())).unwrap();
    app.set_viewport(Size {
        width: px(1000.0),
        height: px(800.0),
    })?;
    app.wait_for("text:Disk full")?;
    let error = app.screen().layout("text:Disk full")?.ok_or("no error")?;
    let attach = app
        .screen()
        .layout("role:button[Attach image…]")?
        .ok_or("no Attach button")?;
    assert!((error.bounds.origin.y.0 - attach.bounds.origin.y.0).abs() < 32.0);
    let mut app = Headless::start(EngineConfig::new(Root::of::<RefusedPreview>())).unwrap();
    app.wait_for("text:Disk full")?;
    Ok(())
}

#[test]
fn a_card_without_a_template_shows_no_field_table() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("Question")?;
    assert!(
        !app.screen().shows("Fields"),
        "an untemplated card has no field table"
    );
    Ok(())
}

#[component]
fn LeavingProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let left = signal(String::from("not left"));
    let saved = signal(String::from("not saved"));
    view()
        .gap_2()
        .child(text(move || {
            format!("left={} saved={}", left.get(), saved.get())
        }))
        .child(
            editor()
                .saved("saved text")
                .draft(Some(SharedString::from("saved text!")))
                .on_save(move |saved_card: &CardText| saved.set(saved_card.text.clone()))
                .on_leave(move || left.set("yes".to_owned()))
                .on_discard(move || left.set("yes".to_owned())),
        )
}

#[test]
fn leaving_a_dirty_editor_asks_and_stay_keeps_it() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<LeavingProbe>())).unwrap();
    app.wait_for("text:/left=not left/")?;
    app.press_key("escape")?;
    app.wait_for("Save this card before leaving?")?;
    app.press("role:button[Stay]")?;
    app.wait_for_gone(
        "Save this card before leaving?",
        std::time::Duration::from_secs(5),
    )?;
    app.wait_for("text:/left=not left/")?;
    Ok(())
}

#[test]
fn leaving_a_dirty_editor_can_discard() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<LeavingProbe>())).unwrap();
    app.wait_for("text:/left=not left/")?;
    app.press_key("escape")?;
    app.wait_for("Save this card before leaving?")?;
    app.press("role:button[Discard]")?;
    app.wait_for("text:/left=yes saved=not saved/")?;
    Ok(())
}

#[test]
fn leaving_a_dirty_editor_can_save_first() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<LeavingProbe>())).unwrap();
    app.wait_for("text:/left=not left/")?;
    app.press_key("escape")?;
    app.wait_for("Save this card before leaving?")?;
    app.press("role:button[Save and leave]")?;
    app.wait_for("text:/left=yes saved=saved text!/")?;
    Ok(())
}

#[component]
fn BlankLeaving() -> impl IntoElement {
    typr::ui::tokens::install();
    let saved = signal(String::from("not saved"));
    view()
        .gap_2()
        .child(text(move || format!("saved={}", saved.get())))
        .child(
            editor()
                .saved("saved text")
                .draft(Some(SharedString::from("  ")))
                .on_save(move |card: &CardText| saved.set(format!("[{}]", card.text))),
        )
}

#[test]
fn save_and_leave_sends_a_blank_card_to_be_refused() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<BlankLeaving>())).unwrap();
    app.wait_for("text:/saved=not saved/")?;
    app.press_key("escape")?;
    app.wait_for("Save this card before leaving?")?;
    app.press("role:button[Save and leave]")?;
    app.wait_for("text:/saved=\\[  \\]/")?;
    Ok(())
}

#[component]
fn CleanLeaving() -> impl IntoElement {
    typr::ui::tokens::install();
    let left = signal(String::from("not left"));
    view()
        .gap_2()
        .child(text(move || format!("left={}", left.get())))
        .child(
            editor()
                .saved("saved text")
                .on_leave(move || left.set("yes".to_owned())),
        )
}

#[test]
fn leaving_a_clean_editor_does_not_ask() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<CleanLeaving>())).unwrap();
    app.wait_for("text:/left=not left/")?;
    app.press_key("escape")?;
    app.wait_for("left=yes")?;
    assert!(!app.screen().shows("Save this card before leaving?"));
    Ok(())
}

#[component]
fn DiagramCard() -> impl IntoElement {
    typr::ui::tokens::install();
    let added = signal(String::from("none"));
    let merged = signal(String::from("none"));
    let removed = signal(String::from("none"));
    let cleared = signal(String::from("none"));
    view()
        .flex_1()
        .gap_2()
        .child(text(move || {
            format!(
                "added={} merged={} removed={} cleared={}",
                added.get(),
                merged.get(),
                removed.get(),
                cleared.get()
            )
        }))
        .child(
            editor()
                .saved("")
                .diagram({
                    let mut diagram = Diagram::new("cat.png");
                    diagram.caption = "the cat".to_owned();
                    diagram.rows = vec![
                        Cover::new(1, typr_core::model::MaskRect::new(0.1, 0.1, 0.2, 0.2)),
                        Cover::new(2, typr_core::model::MaskRect::new(0.6, 0.6, 0.2, 0.2)),
                    ];
                    diagram
                })
                .on_add_mask(move |added_mask: &MaskAdded| {
                    let mask = added_mask.mask;
                    added.set(format!("{} w={:.2} x={:.2}", mask.group, mask.w, mask.x))
                })
                .on_merge_masks(move |merge: &GroupMerge| {
                    merged.set(format!("{} n={}", merge.group, merge.rects.len()))
                })
                .on_remove_mask_group(move |group: &MaskGroup| {
                    removed.set(format!("group={}", group.group))
                })
                .on_clear_diagram(move || cleared.set("yes".to_owned())),
        )
}

#[test]
fn a_diagram_card_shows_its_picture_its_caption_and_its_groups() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DiagramCard>())).unwrap();
    app.wait_for("the cat")?;
    assert!(app.screen().shows("group 1"), "the first group's cover");
    assert!(app.screen().shows("group 2"), "the second group's cover");
    Ok(())
}

#[test]
fn a_drag_across_the_pane_adds_a_rectangle_to_the_last_group() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DiagramCard>())).unwrap();
    app.wait_for("the cat")?;
    let by = Point {
        x: px(80.0),
        y: px(60.0),
    };
    app.drag("text:diagram", by, DragOptions::default())?;
    app.wait_for("text:/added=2 /")?;
    let drawn = app.screen().texts().join(" ");
    assert!(!drawn.contains("w=0.00"), "the rectangle has size: {drawn}");
    Ok(())
}

#[test]
fn a_click_on_the_pane_adds_nothing() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DiagramCard>())).unwrap();
    app.wait_for("the cat")?;
    let nowhere = Point {
        x: px(0.0),
        y: px(0.0),
    };
    app.drag("text:diagram", nowhere, DragOptions::default())?;
    app.wait_for("text:/added=none/")?;
    Ok(())
}

#[test]
fn merging_a_picked_group_reports_its_rectangles_and_removing_it_reports_the_group()
-> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DiagramCard>())).unwrap();
    app.wait_for("the cat")?;
    app.press("role:button[Group 1, mask 1 of 1]")?;
    app.press("role:button[Merge group]")?;
    app.wait_for("text:/merged=1 n=1/")?;
    app.press("role:button[Group 2, mask 1 of 1]")?;
    app.press("role:button[Remove group]")?;
    app.wait_for("text:/removed=group=2/")?;
    Ok(())
}

#[test]
fn a_cover_says_which_group_it_belongs_to() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DiagramCard>())).unwrap();
    app.wait_for("the cat")?;
    assert_eq!(
        app.screen()
            .count("label:rectangle in group 1, mask 1 of 1")?,
        1,
        "the cover on group one says so"
    );
    assert_eq!(
        app.screen()
            .count("label:rectangle in group 2, mask 1 of 1")?,
        1
    );
    Ok(())
}

#[test]
fn the_diagram_clears_only_after_the_question() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DiagramCard>())).unwrap();
    app.wait_for("the cat")?;
    app.press("role:button[Clear the diagram…]")?;
    app.wait_for("Clear this diagram?")?;
    app.press("role:button[Stay]")?;
    app.wait_for_gone("Clear this diagram?", std::time::Duration::from_secs(5))?;
    app.wait_for("text:/cleared=none/")?;
    app.press("role:button[Clear the diagram…]")?;
    app.wait_for("Clear this diagram?")?;
    app.press("role:button[Clear]")?;
    app.wait_for("text:/cleared=yes/")?;
    Ok(())
}

#[component]
fn EmptyCard() -> impl IntoElement {
    typr::ui::tokens::install();
    view().flex_1().child(editor().saved(""))
}

#[component]
fn WrittenCard() -> impl IntoElement {
    typr::ui::tokens::install();
    view().flex_1().child(editor().saved("gato"))
}

#[test]
fn an_empty_card_offers_the_diagram_switch_and_a_written_one_does_not() -> Result<(), String> {
    let mut empty = Headless::start(EngineConfig::new(Root::of::<EmptyCard>())).unwrap();
    empty.wait_for("Make it a diagram…")?;
    let mut written = Headless::start(EngineConfig::new(Root::of::<WrittenCard>())).unwrap();
    written.wait_for("Save")?;
    assert!(
        !written.screen().shows("Make it a diagram…"),
        "switching a card with text would hide the text"
    );
    Ok(())
}

#[component]
fn CaretProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let value = signal("xyz".to_owned());
    let handle = typr::ui::editor::editor_handle();
    view()
        .flex_1()
        .gap_2()
        .child(text(move || value.get()))
        .child(
            typr::ui::button::button()
                .label("Insert")
                .on_press(move || {
                    typr::ui::editor::insert_at_caret(&handle, "!");
                }),
        )
        .child(typr::ui::editor::editor(value, |_| {}, Some(&handle)))
}

#[test]
fn a_reference_is_typed_at_the_caret_not_appended() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<CaretProbe>())).unwrap();
    app.wait_for("xyz")?;
    app.press("role:button[Insert]")?;
    // The editor opens with its caret at the start, so the text goes in front of what is there.
    app.wait_for("text:/^!xyz$/")?;
    Ok(())
}

#[component]
fn DynamicHolder() -> impl IntoElement {
    typr::ui::tokens::install();
    let tick = signal(String::from(""));
    let left = signal(String::from("not left"));
    view()
        .flex_1()
        .gap_2()
        .child(text(move || {
            format!("tick={} left={}", tick.get(), left.get())
        }))
        .child(dynamic(move || {
            let _ = tick.get();
            editor()
                .saved("saved text")
                .draft(Some(SharedString::from("saved text!")))
                .on_leave(move || left.set("yes".to_owned()))
                .into_element()
        }))
}

#[test]
fn a_dirty_editor_inside_dynamic_still_asks() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DynamicHolder>())).unwrap();
    app.wait_for("Unsaved")?;
    app.press_key("escape")?;
    app.wait_for("Save this card before leaving?")?;
    Ok(())
}

#[test]
fn the_way_back_asks_while_the_source_holds_the_keyboard() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<LeavingProbe>())).unwrap();
    app.wait_for("text:/left=not left/")?;
    // The focused code editor keeps Escape for itself, so the header's way back is the path that
    // always works.
    app.type_text("label:Card source", "?")?;
    app.press("role:button[Close]")?;
    app.wait_for("Save this card before leaving?")?;
    Ok(())
}

#[test]
fn attaching_a_second_picture_of_the_same_name_keeps_the_first() {
    let dir = tempfile::tempdir().expect("temp dir");
    let first = dir.path().join("one").join("cycle.png");
    let second = dir.path().join("two").join("cycle.png");
    std::fs::create_dir_all(first.parent().unwrap()).unwrap();
    std::fs::create_dir_all(second.parent().unwrap()).unwrap();
    std::fs::write(&first, b"first").unwrap();
    std::fs::write(&second, b"second").unwrap();

    let root = dir.path().join("attachments");
    let one = attach_image(&first, &root).expect("first");
    let two = attach_image(&second, &root).expect("second");
    assert_ne!(one, two);
    assert_eq!(std::fs::read(root.join(&one)).unwrap(), b"first");
    assert_eq!(std::fs::read(root.join(&two)).unwrap(), b"second");
}

#[test]
fn a_picture_with_spaces_and_brackets_in_its_name_is_found_and_resolved() {
    let name = "Screenshot (1).png";
    let markdown = format!("see {}", image_reference("shot", name));
    assert_eq!(typr::pages::editor::image_references(&markdown), [name]);
    let root = std::path::Path::new("/tmp/typr/attachments");
    assert_eq!(
        resolve_images(&markdown, root),
        "see ![shot](</tmp/typr/attachments/Screenshot (1).png>)"
    );
}

#[test]
fn a_data_folder_with_a_space_still_resolves_to_a_destination_the_renderer_reads() {
    let root = std::path::Path::new("/Users/me/Library/Application Support/typr/attachments");
    assert_eq!(
        resolve_images("![x](a.png)", root),
        "![x](</Users/me/Library/Application Support/typr/attachments/a.png>)"
    );
}

#[test]
fn a_picture_named_with_angle_brackets_is_referenced_by_a_name_that_resolves() {
    let dir = tempfile::tempdir().expect("temp dir");
    let source = dir.path().join("a <b>.png");
    std::fs::write(&source, b"png").expect("source");
    let root = dir.path().join("attachments");

    let name = attach_image(&source, &root).expect("attach");
    let markdown = image_reference("b", &name);
    let found = typr::pages::editor::image_references(&markdown);
    assert_eq!(found.len(), 1, "{markdown}");
    assert!(
        root.join(&found[0]).is_file(),
        "{markdown} names {:?}",
        found[0]
    );
}

#[component]
fn DirtyDeleteProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let deleted = signal(String::from("no"));
    view()
        .flex_1()
        .gap_2()
        .child(text(move || format!("deleted={}", deleted.get())))
        .child(
            editor()
                .saved("saved text")
                .draft(Some(SharedString::from("unsaved edit")))
                .on_delete(move || deleted.set("yes".to_owned())),
        )
}

#[test]
fn pressing_delete_in_a_dirty_editor_emits_delete_without_asking() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DirtyDeleteProbe>())).unwrap();
    app.wait_for("Unsaved")?;
    app.press("role:button[More]")?;
    app.press("role:menuitem[Delete card]")?;
    app.wait_for("text:/deleted=yes/")?;
    assert!(!app.screen().shows("Save this card before leaving?"));
    Ok(())
}

#[component]
fn DiagramHeaderProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let left = signal(String::from("no"));
    let deleted = signal(String::from("no"));
    view()
        .flex_1()
        .gap_2()
        .child(text(move || {
            format!("left={} deleted={}", left.get(), deleted.get())
        }))
        .child(
            editor()
                .saved("")
                .diagram(Diagram::new("cat.png"))
                .on_leave(move || left.set("yes".to_owned()))
                .on_delete(move || deleted.set("yes".to_owned())),
        )
}

#[test]
fn a_diagram_card_offers_close_and_delete() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<DiagramHeaderProbe>())).unwrap();
    app.wait_for("role:button[Close]")?;
    app.press("role:button[Close]")?;
    app.wait_for("text:/left=yes/")?;
    app.press("role:button[More]")?;
    app.press("role:menuitem[Delete card]")?;
    app.wait_for("text:/deleted=yes/")?;
    Ok(())
}

fn mode_probe(mode: EditorMode) -> impl IntoElement {
    typr::ui::tokens::install();
    editor().saved("Question\n---\nAnswer").mode(mode)
}

#[component]
fn EditMode() -> impl IntoElement {
    mode_probe(EditorMode::Edit)
}

#[component]
fn PreviewMode() -> impl IntoElement {
    mode_probe(EditorMode::Preview)
}

#[component]
fn SplitMode() -> impl IntoElement {
    mode_probe(EditorMode::Split)
}

#[component]
fn EmptySaves() -> impl IntoElement {
    typr::ui::tokens::install();
    let saved = signal(String::from("nothing saved"));
    view()
        .flex_1()
        .child(
            editor()
                .saved("")
                .on_save(move |card: &CardText| saved.set(card.text.replace('\n', "|"))),
        )
        .child(text(move || format!("saved={}", saved.get())))
}

#[test]
fn edit_mode_shows_only_the_source() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<EditMode>())).unwrap();
    app.wait_for("label:Card source")?;
    assert!(!app.screen().shows("text:Preview"));
    Ok(())
}

#[test]
fn preview_mode_shows_only_the_card() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<PreviewMode>())).unwrap();
    app.wait_for("text:Question")?;
    app.wait_for("text:Answer")?;
    assert_eq!(app.screen().count("label:Card source")?, 0);
    Ok(())
}

#[test]
fn split_mode_labels_the_preview_and_separates_sides() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<SplitMode>())).unwrap();
    app.wait_for("text:Preview")?;
    // The source also holds the words, so the sides are found as the surfaces they are drawn on.
    let mut sides: Vec<_> = app
        .screen()
        .layout_nodes()
        .into_iter()
        .filter(|node| node.test_id.as_deref() == Some("preview-side"))
        .collect();
    assert_eq!(sides.len(), 2, "one surface per side");
    sides.sort_by(|a, b| a.bounds.origin.y.0.total_cmp(&b.bounds.origin.y.0));
    let (question, answer) = (&sides[0], &sides[1]);
    assert!(answer.bounds.origin.y.0 >= question.bounds.origin.y.0 + question.bounds.size.height.0);
    app.wait_for("text:Question")?;
    Ok(())
}

#[test]
fn the_toolbar_buttons_are_small_and_not_stretched() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<EditMode>())).unwrap();
    app.set_viewport(Size {
        width: px(1000.0),
        height: px(800.0),
    })?;
    app.wait_for("role:button[Attach image…]")?;
    let button = app
        .screen()
        .layout("role:button[Attach image…]")?
        .ok_or("no Attach button")?;
    // A stretched button would fill the editor's width, which is most of the window.
    assert!(
        button.bounds.size.width.0 < 500.0,
        "{}",
        button.bounds.size.width.0
    );
    assert!(
        button.bounds.size.height.0 < 32.0,
        "{}",
        button.bounds.size.height.0
    );
    Ok(())
}

#[test]
fn add_side_and_hide_text_insert_at_the_caret() -> Result<(), String> {
    for (button, written) in [("+ Add side", "saved=|---|"), ("Hide text", "saved={{}}")] {
        let mut app = Headless::start(EngineConfig::new(Root::of::<EmptySaves>())).unwrap();
        app.wait_for(&format!("role:button[{button}]"))?;
        app.press(&format!("role:button[{button}]"))?;
        app.wait_for("Unsaved")?;
        app.press("role:button[Save]")?;
        app.wait_for(&format!("text:{written}"))?;
    }
    Ok(())
}

#[test]
fn the_toolbar_wraps_in_a_narrow_window() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<SplitMode>())).unwrap();
    app.set_viewport(Size {
        width: px(390.0),
        height: px(800.0),
    })?;
    app.wait_for("role:button[Attach image…]")?;
    for label in [
        "+ Add side",
        "Hide text",
        "Attach image…",
        "Make it a diagram…",
    ] {
        let Some(found) = app.screen().layout(&format!("role:button[{label}]"))? else {
            continue;
        };
        let right = found.bounds.origin.x.0 + found.bounds.size.width.0;
        assert!(right <= 390.0, "{label} ends at {right}");
    }
    Ok(())
}

#[component]
fn FieldsDraftProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let seen = signal(String::from("none"));
    view()
        .child(text(move || format!("fields={}", seen.get())))
        .child(
            editor()
                .saved("stored")
                .mode(EditorMode::Edit)
                .fields_draft(Some(vec![TemplateField::new("Word", "gato")]))
                .template({
                    let mut template = Template::new("<<Word>>");
                    template.fields = vec![TemplateField::new("Word", "casa")];
                    template
                })
                .on_fields(move |values: &FieldValues| {
                    let rows: Vec<String> = values
                        .fields
                        .iter()
                        .map(|f| format!("{}:{}", f.name, f.value))
                        .collect();
                    seen.set(rows.join(","));
                }),
        )
}

#[test]
fn expanding_keeps_an_unsaved_field_value() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<FieldsDraftProbe>())).unwrap();
    // The caller's stored fields win over the card's, and count as unsaved work.
    app.wait_for("text:/gato/")?;
    app.wait_for("Unsaved")?;
    app.type_text("text:gato", "!")?;
    app.wait_for("text:/fields=Word:gato!/")?;
    Ok(())
}

fn inspector_card(reverse: Option<bool>) -> Inspector {
    Inspector {
        tags: vec!["es".to_owned()],
        pinned: false,
        reverse,
        references: vec![],
        backlinks: vec![CardRef {
            id: 7,
            name: "Other card".to_owned(),
        }],
        history: vec![
            Record::new("review", "remembered", "2026-12-06 10:00", "2026-12-08").keyed("a", true),
            Record::new("review", "forgot", "2026-12-07 10:00", "2026-12-08").keyed("a", false),
            Record::new("review", "remembered", "2026-12-07 11:00", "2026-12-09").keyed("b", true),
        ],
    }
}

fn inspector_view(reverse: Option<bool>) -> impl IntoElement {
    typr::ui::tokens::install();
    let log = signal(String::new());
    let note = move |what: String| log.update(|l| l.push_str(&format!("{what};")));
    view()
        .flex_1()
        .gap_2()
        .child(text(move || format!("log={}", log.get())))
        .child(
            editor()
                .saved("plain note")
                .info_open(true)
                .inspector(Some(inspector_card(reverse)))
                .on_set_tags(move |tags: &Vec<String>| note(format!("tags={}", tags.join(","))))
                .on_open_card(move |id: &i64| note(format!("open={id}")))
                .on_reset_history(move |keys: &Vec<String>| {
                    note(format!("reset={}", keys.join(",")))
                })
                .on_set_pinned(move |on: &bool| note(format!("pinned={on}")))
                .on_set_reverse(move |r: &Option<bool>| note(format!("reverse={r:?}"))),
        )
}

#[component]
fn InspectorProbe() -> impl IntoElement {
    inspector_view(None)
}

#[component]
fn InspectorReverseOn() -> impl IntoElement {
    inspector_view(Some(true))
}

#[component]
fn InfoToggle() -> impl IntoElement {
    typr::ui::tokens::install();
    let open = signal(false);
    editor()
        .saved("plain note")
        .info_open(move || open.get())
        .inspector(Some(inspector_card(None)))
        .on_toggle_info(move || open.update(|o| *o = !*o))
}

#[test]
fn the_info_button_opens_the_drawer_with_its_sections() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<InfoToggle>())).unwrap();
    app.wait_for("role:button[Card info]")?;
    assert!(!app.screen().shows("Review history"));
    app.press("role:button[Card info]")?;
    for heading in ["Tags", "Card options", "Links", "Review history"] {
        app.wait_for(&format!("text:/^{heading}$/"))?;
    }
    let drawer = app
        .screen()
        .layout_nodes()
        .into_iter()
        .find(|node| node.test_id.as_deref() == Some("inspector"))
        .ok_or("no inspector drawer")?;
    assert!(
        (drawer.bounds.size.width.0 - 280.0).abs() <= 1.0,
        "{}",
        drawer.bounds.size.width.0
    );
    Ok(())
}

#[test]
fn a_tag_is_added_with_enter_and_removed_with_its_chip() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<InspectorProbe>())).unwrap();
    app.wait_for("role:button[Remove es]")?;
    app.type_text("label:Add tag", "verbs")?;
    app.press_key("enter")?;
    app.wait_for("text:/log=tags=es,verbs;/")?;
    app.press("role:button[Remove es]")?;
    app.wait_for("text:/tags=;/")?;
    Ok(())
}

#[test]
fn pin_switch_and_reverse_select_report() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<InspectorReverseOn>())).unwrap();
    app.wait_for("text:/^Pin to top$/")?;
    app.press("role:switch[Pin to top]")?;
    app.wait_for("text:/pinned=true;/")?;
    app.press("role:combobox[Reverse]")?;
    app.press("role:option[Off]")?;
    app.wait_for_gone("role:option[Off]", std::time::Duration::from_secs(5))?;
    app.wait_for("text:/reverse=Some\\(false\\);/")?;
    app.press("role:combobox[Reverse]")?;
    app.press("role:option[Inherit deck]")?;
    app.wait_for("text:/reverse=None;/")?;
    Ok(())
}

#[test]
fn a_backlink_opens_its_card() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<InspectorProbe>())).unwrap();
    app.wait_for("role:button[Other card]")?;
    app.press("role:button[Other card]")?;
    app.wait_for("text:/open=7;/")?;
    Ok(())
}

#[test]
fn reset_history_asks_then_reports_each_key() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<InspectorProbe>())).unwrap();
    app.wait_for("role:button[Reset history…]")?;
    app.press("role:button[Reset history…]")?;
    app.wait_for("Reset this card's history?")?;
    app.press("role:button[Cancel]")?;
    app.wait_for_gone(
        "Reset this card's history?",
        std::time::Duration::from_secs(5),
    )?;
    assert!(!app.screen().shows("reset="), "Cancel reported a reset");
    app.press("role:button[Reset history…]")?;
    app.wait_for("Reset this card's history?")?;
    app.press("role:button[Reset]")?;
    app.wait_for("text:/log=reset=a,b;/")?;
    Ok(())
}

#[test]
fn typing_h_in_the_source_does_not_open_the_inspector() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<InfoToggle>())).unwrap();
    app.wait_for("role:button[Card info]")?;
    app.type_text("label:Card source", "h")?;
    app.wait_for("Unsaved")?;
    app.settle();
    assert!(
        !app.screen().shows("Review history"),
        "h typed in the source opened the drawer"
    );
    // With the keyboard outside the text, the same key opens it.
    app.press("role:button[Preview]")?;
    app.press_key("h")?;
    app.wait_for("text:/^Review history$/")?;
    Ok(())
}

#[test]
fn typing_h_in_the_add_tag_field_does_not_close_the_inspector() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<InfoToggle>())).unwrap();
    app.wait_for("role:button[Card info]")?;
    app.press("role:button[Card info]")?;
    app.wait_for("text:/^Review history$/")?;
    app.type_text("label:Add tag", "h")?;
    app.settle();
    assert!(
        app.screen().shows("Review history"),
        "h typed in Add tag toggled the drawer"
    );
    Ok(())
}

#[test]
fn editor_split_keeps_horizontal_gutter_between_splitter_and_preview() -> Result<(), String> {
    let mut cfg = EngineConfig::new(Root::of::<SplitMode>());
    cfg.viewport = size(px(1200.0), px(900.0));
    let mut app = Headless::start(cfg).unwrap();
    app.wait_for("id:preview-pane >> text:Preview")?;
    app.wait_for("label:Card source")?;
    app.wait_for("id:preview-side")?;

    let source_pane = app
        .screen()
        .layout("id:source-pane")?
        .ok_or("missing source-pane")?;
    let card_source = app
        .screen()
        .layout("label:Card source")?
        .ok_or("missing Card source")?;
    let preview_pane = app
        .screen()
        .layout("id:preview-pane")?
        .ok_or("missing preview-pane")?;
    let preview_label = app
        .screen()
        .layout("id:preview-pane >> text:Preview")?
        .ok_or("missing Preview label")?;
    let preview_sides: Vec<_> = app
        .screen()
        .layout_nodes()
        .into_iter()
        .filter(|node| node.test_id.as_deref() == Some("preview-side"))
        .collect();
    assert!(!preview_sides.is_empty(), "missing preview-side");

    let source_right = source_pane.bounds.origin.x.0 + source_pane.bounds.size.width.0;
    let card_source_right = card_source.bounds.origin.x.0 + card_source.bounds.size.width.0;
    assert!(
        preview_pane.bounds.origin.x.0 >= source_right,
        "preview-pane overlaps source-pane: source_right={source_right}, preview_x={}",
        preview_pane.bounds.origin.x.0
    );
    let label_gap_from_splitter = preview_label.bounds.origin.x.0 - source_right;
    assert!(
        label_gap_from_splitter >= 12.0,
        "Preview label must have >= 12pt gutter from splitter (got {label_gap_from_splitter}pt)"
    );
    for preview_side in &preview_sides {
        let side_gap_from_splitter = preview_side.bounds.origin.x.0 - source_right;
        assert!(
            side_gap_from_splitter >= 12.0,
            "preview-side must have >= 12pt gutter from splitter (got {side_gap_from_splitter}pt)"
        );
    }
    let content_gap = preview_label.bounds.origin.x.0 - card_source_right;
    assert!(
        content_gap >= 16.0,
        "gap between source editor and preview label must be >= 16pt (got {content_gap}pt)"
    );
    Ok(())
}

#[test]
fn editor_header_controls_share_one_height_tier() -> Result<(), String> {
    let mut cfg = EngineConfig::new(Root::of::<ModalHeader>());
    cfg.viewport = size(px(1200.0), px(900.0));
    let mut app = Headless::start(cfg).unwrap();
    app.wait_for("role:button[Close]")?;

    let deck = app
        .screen()
        .layout("role:combobox[Deck]")?
        .ok_or("missing Deck select")?;
    let split_id = app
        .screen()
        .press_target("role:button[Split]")?
        .ok_or("missing Split target")?;
    let nodes = app.screen().layout_nodes();
    let split_node = nodes
        .iter()
        .find(|node| node.id == split_id)
        .ok_or("missing Split node")?;
    let modes_group = nodes
        .iter()
        .find(|node| node.id == split_node.parent)
        .ok_or("missing ToggleGroup parent of Split")?;
    let save = app
        .screen()
        .layout("role:button[Save]")?
        .ok_or("missing Save button")?;
    let close = app
        .screen()
        .layout("role:button[Close]")?
        .ok_or("missing Close button")?;
    let info = app
        .screen()
        .layout("role:button[Card info]")?
        .ok_or("missing Card info button")?;

    let controls = [
        ("Deck", deck.bounds),
        ("ToggleGroup", modes_group.bounds),
        ("Card info", info.bounds),
        ("Save", save.bounds),
        ("Close", close.bounds),
    ];
    for (name, bounds) in controls {
        assert!(
            (bounds.size.height.0 - 28.0).abs() <= 0.5,
            "{name} height must be 28pt tier (got {})",
            bounds.size.height.0
        );
    }
    let center_y = |b: Bounds<Points>| b.origin.y.0 + b.size.height.0 / 2.0;
    let base_cy = center_y(save.bounds);
    for (name, bounds) in controls {
        let cy = center_y(bounds);
        assert!(
            (cy - base_cy).abs() < 1.0,
            "{name} vertical center ({cy}) differs from Save ({base_cy}) by >= 1.0pt"
        );
    }
    Ok(())
}

#[test]
fn editor_narrow_720x520_fits_without_clipping_or_overlap() -> Result<(), String> {
    let mut cfg = EngineConfig::new(Root::of::<ModalHeader>());
    cfg.viewport = size(px(720.0), px(520.0));
    let mut app = Headless::start(cfg).unwrap();
    app.wait_for("role:button[Close]")?;
    app.wait_for("id:preview-pane >> text:Preview")?;

    for selector in [
        "role:combobox[Deck]",
        "role:button[Split]",
        "role:button[Save]",
        "role:button[Close]",
        "id:source-pane",
        "id:preview-pane",
    ] {
        let node = app
            .screen()
            .layout(selector)?
            .ok_or_else(|| format!("missing {selector} at 720x520"))?;
        assert!(
            node.bounds.origin.x.0 >= 0.0
                && node.bounds.origin.x.0 + node.bounds.size.width.0 <= 720.0
                && node.bounds.origin.y.0 >= 0.0
                && node.bounds.origin.y.0 + node.bounds.size.height.0 <= 520.0,
            "{selector} clipped outside 720x520: {:?}",
            node.bounds
        );
    }
    Ok(())
}

/// A diagram whose rectangles follow what the editor reports, as they follow the store, printed in
/// hundredths of the picture as `group:x,y,w,h`.
#[component]
fn KeyedDiagram() -> impl IntoElement {
    typr::ui::tokens::install();
    let cover = |group, x, y, w, h| Cover::new(group, typr_core::model::MaskRect::new(x, y, w, h));
    let rows = signal(vec![
        cover(1, 0.1, 0.1, 0.2, 0.2),
        cover(1, 0.7, 0.1, 0.2, 0.2),
    ]);
    // Moves wait here while the answers are held back, as they wait on the store.
    let late = signal(false);
    let queued = signal(Vec::<MaskMoved>::new());
    let answers = signal(0_u32);
    let refused = signal(0_u32);
    let answer = move || {
        let Some(moved) = queued.get_untracked().first().copied() else {
            return;
        };
        queued.update(|queued| {
            queued.remove(0);
        });
        if rows.with_untracked(|rows| rows.contains(&moved.from)) {
            rows.update(|rows| {
                for row in rows.iter_mut().filter(|row| **row == moved.from) {
                    *row = moved.to;
                }
            });
        } else {
            refused.update(|refused| *refused += 1);
        }
        answers.update(|answers| *answers += 1);
    };
    // A key answers, so the mask under test keeps the keyboard.
    on_key("k", move |_| answer());
    view()
        .flex_1()
        .child(
            view()
                .on_press(move || late.set(true))
                .child(text("hold answers")),
        )
        .child(text(move || {
            format!("answered={} refused={}", answers.get(), refused.get())
        }))
        .child(text(move || {
            let shown: Vec<String> = rows.with(|rows| {
                rows.iter()
                    .map(|c| {
                        let at = |v: f32| (v * 100.0).round();
                        format!(
                            "{}:{},{},{},{}",
                            c.group,
                            at(c.x),
                            at(c.y),
                            at(c.w),
                            at(c.h)
                        )
                    })
                    .collect()
            });
            format!("masks={};", shown.join(";"))
        }))
        .child(
            editor()
                .saved("")
                .diagram(move || {
                    let mut diagram = Diagram::new("cat.png");
                    diagram.rows = rows.get();
                    Some(diagram)
                })
                .mask_answers(move || answers.get())
                .on_add_mask(move |added: &MaskAdded| {
                    rows.update(|rows| {
                        let mut mask = added.mask;
                        if mask.group == 0 {
                            mask.group = rows.iter().map(|row| row.group).max().unwrap_or(0) + 1;
                        }
                        rows.push(mask);
                    })
                })
                .on_move_mask(move |moved: &MaskMoved| {
                    queued.update(|queued| queued.push(*moved));
                    if !late.get_untracked() {
                        answer();
                    }
                })
                .on_remove_mask(move |removed: &MaskRemoved| {
                    rows.update(|rows| rows.retain(|row| *row != removed.mask))
                }),
        )
}

/// The headless app reports keys to a focused view only as its Linux backend does; the macOS
/// backend reports them the same way.
fn start_with_view_keys(root: Root) -> Headless {
    let mut config = EngineConfig::new(root);
    config.environment.os = nsh_core::platform::Os::Linux;
    config.environment.idiom = nsh_core::platform::Idiom::Desktop;
    Headless::start(config).unwrap()
}

fn keyed_app() -> Result<Headless, String> {
    let mut app = start_with_view_keys(nsh_testing::windowed_root::<KeyedDiagram>());
    app.wait_for("role:button[Add mask]")?;
    Ok(app)
}

const BEFORE: &str = "masks=1:10,10,20,20;1:70,10,20,20";

fn masks_are(app: &mut Headless, added: &str) -> Result<(), String> {
    app.wait_for(&format!("{BEFORE}{added};"))
        .map(|_| ())
        .map_err(|error| format!("{error}: {}", app.screen().texts().join(" ")))
}

#[test]
fn the_keyboard_adds_moves_resizes_and_removes_a_mask() -> Result<(), String> {
    let mut app = keyed_app()?;
    app.press("role:button[Add mask]")?;
    masks_are(&mut app, ";2:40,40,20,20")?;
    // The new mask has the keyboard, and keeps it from one stored step to the next.
    app.press_key("right")?;
    app.press_key("right")?;
    app.press_key("down")?;
    masks_are(&mut app, ";2:42,41,20,20")?;
    app.press_key("shift+right")?;
    app.press_key("shift+up")?;
    masks_are(&mut app, ";2:42,41,21,19")?;
    app.press_key("delete")?;
    masks_are(&mut app, "")?;
    Ok(())
}

#[test]
fn arrow_keys_stop_at_the_edge_of_the_picture() -> Result<(), String> {
    let mut app = keyed_app()?;
    app.press("role:button[Add mask]")?;
    masks_are(&mut app, ";2:40,40,20,20")?;
    for _ in 0..45 {
        app.press_key("left")?;
        app.press_key("down")?;
    }
    masks_are(&mut app, ";2:0,80,20,20")?;
    for _ in 0..25 {
        app.press_key("shift+left")?;
        app.press_key("shift+down")?;
    }
    masks_are(&mut app, ";2:0,80,1,20")?;
    app.press_key("backspace")?;
    masks_are(&mut app, "")?;
    Ok(())
}

#[test]
fn a_second_added_mask_does_not_cover_the_first() -> Result<(), String> {
    let mut app = keyed_app()?;
    app.press("role:button[Add mask]")?;
    app.press("role:button[Add mask]")?;
    masks_are(&mut app, ";2:40,40,20,20;3:45,45,20,20")?;
    Ok(())
}

#[test]
fn the_keys_follow_the_keyboard_from_mask_to_mask() -> Result<(), String> {
    let mut app = keyed_app()?;
    app.press("role:button[Add mask]")?;
    masks_are(&mut app, ";2:40,40,20,20")?;
    app.press_key("shift+tab")?;
    app.press_key("delete")?;
    // The one before it in Tab order is the second mask of group 1, which now has the keys.
    app.wait_for("masks=1:10,10,20,20;2:40,40,20,20;")?;
    Ok(())
}

#[test]
fn keys_act_on_a_mask_only_while_it_has_the_keyboard() -> Result<(), String> {
    let mut app = keyed_app()?;
    app.press_key("right")?;
    app.press_key("delete")?;
    masks_are(&mut app, "")?;
    Ok(())
}

#[test]
fn group_buttons_are_named_apart_and_the_group_actions_wait_for_a_pick() -> Result<(), String> {
    let mut app = keyed_app()?;
    app.wait_for("role:button[Group 1, mask 1 of 2]")?;
    app.wait_for("role:button[Group 1, mask 2 of 2]")?;
    assert!(!app.screen().enabled("role:button[Merge group]")?);
    assert!(!app.screen().enabled("role:button[Remove group]")?);
    app.press("role:button[Group 1, mask 2 of 2]")?;
    assert!(app.screen().enabled("role:button[Merge group]")?);
    assert!(app.screen().enabled("role:button[Remove group]")?);
    Ok(())
}

#[test]
fn a_late_answer_does_not_take_back_a_later_step() -> Result<(), String> {
    let mut app = keyed_app()?;
    app.press("hold answers")?;
    app.press("role:button[Add mask]")?;
    masks_are(&mut app, ";2:40,40,20,20")?;
    app.press_key("right")?;
    app.press_key("right")?;
    app.press_key("k")?;
    app.press_key("right")?;
    app.press_key("k")?;
    app.press_key("k")?;
    app.wait_for("answered=3 refused=0")?;
    masks_are(&mut app, ";2:43,40,20,20")?;
    Ok(())
}
