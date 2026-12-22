//! A picture is stored by its file name, so every screen that draws a card has to load it from the
//! attachments folder.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::OnceLock;

use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::components::card_text::resolve_images;
use typr::components::embed::embedded;
use typr::pages::editor::{Diagram, Template, TemplateField, editor, image_reference};
use typr::pages::notebook::sides_view;
use typr::pages::study::{Review, entry_for, study_with};
use typr_core::model::{CardKind, CardSummary, MaskRect, MaskRow};
use typr_core::session::{Entry, Queue, Session};

const NAME: &str = "my cell (1).png";

/// The attachments folder with the one picture in it, shared by the probes.
fn root() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("typr card text {}", std::process::id()));
        std::fs::create_dir_all(&root).expect("attachments");
        std::fs::write(root.join(NAME), b"png").expect("picture");
        root
    })
    .clone()
}

fn picture(alt: &str) -> String {
    image_reference(alt, NAME)
}

/// The view asked for the file under the folder: failing exactly that path shows its alt text.
fn loads_from_the_folder(app: &mut Headless, alt: &str) -> Result<(), String> {
    app.settle();
    assert!(!app.screen().shows(alt), "{alt} was never asked to load");
    app.fail_images(&root().join(NAME).display().to_string())?;
    app.wait_for(&format!("text:{alt}"))
}

fn start<C: Component>() -> Headless
where
    C::Props: Default,
{
    Headless::start(EngineConfig::new(Root::of::<C>())).unwrap()
}

#[component]
fn Note() -> impl IntoElement {
    typr::ui::tokens::install();
    sides_view(&picture("note-alt"), &root())
}

#[component]
fn Embed() -> impl IntoElement {
    typr::ui::tokens::install();
    embedded(
        "See ![[Plate]]",
        vec![("Plate".to_owned(), picture("embed-alt"))],
        "Note".to_owned(),
        &root(),
    )
}

#[component]
fn Beside() -> impl IntoElement {
    typr::ui::tokens::install();
    embedded(
        &format!("![[Nowhere]] {}", picture("beside-alt")),
        Vec::new(),
        "Note".to_owned(),
        &root(),
    )
}

fn study_of(entry: Entry) -> impl IntoElement {
    typr::ui::tokens::install();
    let review = Review {
        attachments: root(),
        ..Review::default()
    };
    study_with(
        Rc::new(RefCell::new(Session::new(Queue::Due, vec![entry]))),
        review,
        |_, _, _| Ok(()),
        || {},
        || {},
    )
}

#[component]
fn Sides() -> impl IntoElement {
    study_of(Entry::sides(
        1,
        [picture("prompt-alt"), picture("answer-alt")],
        0,
    ))
}

#[component]
fn Hidden() -> impl IntoElement {
    let mut card = CardSummary::default();
    card.id = 1;
    card.markdown = format!("The plate: {{{{{}}}}}", picture("hidden-alt"));
    study_of(entry_for(&card, "cloze:0", 0).expect("a hidden text prompt"))
}

#[component]
fn Face() -> impl IntoElement {
    let mut card = CardSummary::default();
    card.id = 1;
    card.kind = CardKind::Diagram;
    card.image = Some(NAME.to_owned());
    card.masks = vec![MaskRow::new(1, MaskRect::new(0.1, 0.1, 0.2, 0.2))];
    study_of(entry_for(&card, "mask:1", 0).expect("a diagram group"))
}

#[component]
fn Preview() -> impl IntoElement {
    typr::ui::tokens::install();
    view().child(
        editor()
            .saved(picture("preview-alt"))
            .attachments(root().display().to_string()),
    )
}

#[component]
fn Templated() -> impl IntoElement {
    typr::ui::tokens::install();
    let mut template = Template::new("<<Plate>>");
    template.fields = vec![TemplateField::new("Plate", picture("template-alt"))];
    view().child(
        editor()
            .saved("stored")
            .template(template)
            .attachments(root().display().to_string()),
    )
}

#[component]
fn Drawn() -> impl IntoElement {
    typr::ui::tokens::install();
    view().flex_1().child(
        editor()
            .saved("")
            .diagram(Diagram::new(NAME))
            .attachments(root().display().to_string()),
    )
}

#[test]
fn a_notebook_note_loads_its_picture() -> Result<(), String> {
    loads_from_the_folder(&mut start::<Note>(), "note-alt")
}

#[test]
fn an_embedded_card_loads_its_picture() -> Result<(), String> {
    loads_from_the_folder(&mut start::<Embed>(), "embed-alt")
}

#[test]
fn a_picture_beside_an_embed_loads() -> Result<(), String> {
    loads_from_the_folder(&mut start::<Beside>(), "beside-alt")
}

#[test]
fn study_loads_the_pictures_of_the_prompt_and_the_answer() -> Result<(), String> {
    let mut app = start::<Sides>();
    app.wait_for("role:button[Show answer]")?;
    app.press("role:button[Show answer]")?;
    app.settle();
    assert!(!app.screen().shows("answer-alt"));
    loads_from_the_folder(&mut app, "prompt-alt")?;
    app.wait_for("text:answer-alt")
}

#[test]
fn study_loads_a_picture_inside_hidden_text() -> Result<(), String> {
    let mut app = start::<Hidden>();
    app.wait_for("role:button[Show answer]")?;
    app.press("role:button[Show answer]")?;
    loads_from_the_folder(&mut app, "hidden-alt")
}

#[test]
fn study_loads_the_picture_of_a_diagram_face() -> Result<(), String> {
    loads_from_the_folder(&mut start::<Face>(), NAME)
}

#[test]
fn the_editor_preview_loads_its_picture() -> Result<(), String> {
    loads_from_the_folder(&mut start::<Preview>(), "preview-alt")
}

#[test]
fn a_templated_card_loads_the_picture_of_a_field() -> Result<(), String> {
    loads_from_the_folder(&mut start::<Templated>(), "template-alt")
}

#[test]
fn the_diagram_editor_loads_its_picture() -> Result<(), String> {
    loads_from_the_folder(&mut start::<Drawn>(), NAME)
}

#[test]
fn an_image_written_as_code_is_left_as_written() {
    let written = "`![x](a.png)`\n\n```\n![y](b.png)\n```\n";
    assert_eq!(resolve_images(written, &root()), written);
}

#[test]
fn a_link_after_an_embed_is_not_taken_for_a_picture() {
    let written = "![[Plate]] and [a page](page)";
    assert_eq!(resolve_images(written, &root()), written);
}

/// The band centers its children, so the card's text has to be told not to outgrow it. A code line
/// stands in for a wide picture, which has no size headless.
#[test]
fn wide_content_stays_inside_study_s_card() {
    let mut app = start::<Wide>();
    app.settle();
    let band = app
        .screen()
        .layout("id:prompt-band")
        .unwrap()
        .expect("the prompt")
        .bounds;
    let block = app
        .screen()
        .layout_nodes()
        .into_iter()
        .rfind(|node| node.scroll.is_some())
        .expect("the code block")
        .bounds;
    assert!(
        block.origin.x >= band.origin.x && block.size.width <= band.size.width,
        "{block:?} outside {band:?}"
    );
}

#[component]
fn Wide() -> impl IntoElement {
    study_of(Entry::sides(
        1,
        [
            format!("```\n{}\n```", "wide ".repeat(40)),
            "back".to_owned(),
        ],
        0,
    ))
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
