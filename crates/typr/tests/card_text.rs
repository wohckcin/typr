//! A picture is stored by its file name, so every screen that draws a card has to load it from the
//! attachments folder.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::OnceLock;

use nsh_base::text_view::{Document, TextView, text_view};
use nsh_core::image::loader::{Location, resolve};
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;
use typr::components::embed::embedded;
use typr::pages::editor::{Diagram, EditorMode, Template, TemplateField, editor, image_reference};
use typr::pages::notebook::sides_view;
use typr::pages::study::{Review, entry_for};
use typr::ui::text_view::extensions::{self, extensions};
use typr::ui::text_view::pictures::document;
use typr_core::model::{CardKind, CardSummary, MaskRect, MaskRow};
use typr_core::session::{Entry, Queue, Session};

mod common;
use common::study_with;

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

/// Every way a card can name a picture that is to be loaded: its alt, what is written, and the
/// address asked for, which is under the folder unless it is a web one. Only `http://` and
/// `https://` are: any other scheme is a file name.
const LOADED: [(&str, &str, &str); 12] = [
    (
        "web",
        "![web](https://example.com/a.png)",
        "https://example.com/a.png",
    ),
    (
        "caps",
        "![caps](HTTP://example.com/b.png)",
        "HTTP://example.com/b.png",
    ),
    ("titled", "![titled](<my cell (1).png> \"A title\")", NAME),
    ("byref", "![byref][r]\n\n[r]: <my cell (1).png>", NAME),
    (
        "tagged",
        "<img src=\"my cell (1).png\" alt=\"tagged\">",
        NAME,
    ),
    (
        "after",
        "![open](open.png and ![after](<my cell (1).png>)",
        NAME,
    ),
    ("colon", "![colon](Q1:Q2.png)", "Q1:Q2.png"),
    ("notes", "![notes](http:notes.png)", "http:notes.png"),
    (
        "uri",
        "![uri](file:///some/file.png)",
        "file:///some/file.png",
    ),
    (
        "data",
        "![data](data:image/png;base64,AAAA)",
        "data:image/png;base64,AAAA",
    ),
    ("nsh", "![nsh](nsh:some/file.png)", "nsh:some/file.png"),
    ("cid", "![cid](cid:part.png)", "cid:part.png"),
];

/// Every way a card can name a picture that must not be loaded.
const REFUSED: [(&str, &str); 6] = [
    ("abs", "![abs](/some/file.png)"),
    ("up", "![up](../file.png)"),
    ("tick", "a ` b ![tick](/some/file.png)"),
    ("esc", "\\`![esc](/some/file.png)`"),
    ("outref", "![outref][o]\n\n[o]: /some/file.png"),
    ("outtag", "<img src=\"/some/file.png\" alt=\"outtag\">"),
];

fn every_source() -> String {
    LOADED
        .iter()
        .map(|(_, written, _)| *written)
        .chain(REFUSED.iter().map(|(_, written)| *written))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Whether `alt` is text on the page, in view or not.
fn drawn_as_text(app: &Headless, alt: &str) -> bool {
    app.screen().layout_nodes().into_iter().any(|node| {
        node.text.is_some_and(|t| {
            t.text
                .text
                .split(|c: char| !c.is_alphanumeric())
                .any(|w| w == alt)
        })
    })
}

/// Which pictures wait for a loader and which show their alt text at once, then that each waiting
/// one was asked for the right address. The headless app loads nothing and reaches no network.
fn loads_each_source_from_its_place(app: &mut Headless) -> Result<(), String> {
    app.settle();
    let mut wrong = Vec::new();
    for (alt, _, _) in LOADED {
        if drawn_as_text(app, alt) {
            wrong.push(format!("{alt} was refused"));
        }
    }
    for (alt, _) in REFUSED {
        if !drawn_as_text(app, alt) {
            wrong.push(format!("{alt} went to a loader"));
        }
    }
    let addresses: BTreeSet<String> = LOADED
        .iter()
        .map(|(_, _, asked)| {
            if asked.contains("//example.com") {
                (*asked).to_owned()
            } else {
                root().join(asked).display().to_string()
            }
        })
        .collect();
    for address in addresses {
        if let Err(error) = app.fail_images(&address) {
            wrong.push(error);
        }
    }
    for (alt, _, _) in LOADED {
        app.settle();
        if !drawn_as_text(app, alt) {
            wrong.push(format!("{alt} was asked for somewhere else"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    Ok(())
}

#[component]
fn EveryNote() -> impl IntoElement {
    typr::ui::tokens::install();
    sides_view(&every_source(), &root())
}

#[component]
fn EveryStudy() -> impl IntoElement {
    study_of(Entry::sides(1, [every_source(), "back".to_owned()], 0))
}

#[component]
fn EveryPreview() -> impl IntoElement {
    typr::ui::tokens::install();
    view().child(
        editor()
            // The preview alone: the source field would show every alt as written.
            .mode(EditorMode::Preview)
            .saved(every_source())
            .attachments(root().display().to_string()),
    )
}

#[test]
fn the_notebook_loads_each_source_from_its_place() -> Result<(), String> {
    loads_each_source_from_its_place(&mut start::<EveryNote>())
}

#[test]
fn study_loads_each_source_from_its_place() -> Result<(), String> {
    loads_each_source_from_its_place(&mut start::<EveryStudy>())
}

#[test]
fn the_editor_preview_loads_each_source_from_its_place() -> Result<(), String> {
    loads_each_source_from_its_place(&mut start::<EveryPreview>())
}
/// The source of every picture the view is given.
fn sources(markdown: &str, root: &std::path::Path) -> Vec<String> {
    format!("{:?}", document(markdown, root))
        .split("Image { src: \"")
        .skip(1)
        .map(|rest| rest.split('"').next().unwrap_or_default().to_owned())
        .collect()
}

/// The document as the view read it from the text itself.
fn as_written(markdown: &str) -> Document {
    TextView::parse(markdown.to_owned(), None, Some(extensions()))
}

#[test]
fn text_with_no_stored_picture_is_left_as_read() {
    for written in [
        "wow![note] then [page](page)",
        "![a][ref] and [page](page)",
        "\\![a](page)",
        "![a `](page)` b",
        "![[Plate]] and [a page](page)",
        "`![x](a.png)`\n\n```\n![y](b.png)\n```\n",
        "![web](https://example.com/a.png \"titled\")",
    ] {
        assert_eq!(document(written, &root()), as_written(written), "{written}");
    }
}

#[test]
fn a_picture_is_found_in_every_place_that_can_hold_one() {
    let written = [
        "# ![a](a.png)",
        "> ![b](b.png)",
        "> [!NOTE]\n> ![c](c.png)",
        "- one\n  - ![d](d.png)",
        "- [ ] ![e](e.png)",
        "| ![f](f.png) |\n| --- |\n| ![g](g.png) |",
        "**_~~![h](h.png)~~_**",
        "[![i](i.png)](page)",
        "<details><summary><img src=\"j.png\"></summary>\n\n![k](k.png)\n\n</details>",
        "<u><mark><sup><sub><small><img src=\"l.png\"></small></sub></sup></mark></u>",
        "<p><span style=\"color: red\"><img src=\"m.png\"></span></p>",
        "note[^1]\n\n[^1]: ![n](n.png)",
    ]
    .join("\n\n");
    let root = std::path::Path::new("/Users/me/Application Support/attachments");
    let expected: Vec<String> = "abcdefghijklmn"
        .chars()
        .map(|name| format!("{}/{name}.png", root.display()))
        .collect();
    let mut found = sources(&written, root);
    found.sort();
    assert_eq!(found, expected);
}

#[test]
fn only_http_and_files_under_the_folder_are_sources() {
    let root = std::path::Path::new("/tmp/typr/attachments");
    let written = "![a](<Screenshot (1).png>) ![b](//host/b.png) ![c](C:/c.png) ![d](cid:d) \
                   ![e](a/../../e.png) ![f](file:../../f.png) ![g](Https://host/g.png)";
    assert_eq!(
        sources(written, root),
        [
            "/tmp/typr/attachments/Screenshot (1).png",
            "cid:refused",
            "/tmp/typr/attachments/C:/c.png",
            "/tmp/typr/attachments/cid:d",
            "cid:refused",
            "cid:refused",
            "Https://host/g.png",
        ]
    );
    assert_eq!(
        sources("![a](a.png)", std::path::Path::new("")),
        ["cid:refused"]
    );
}

/// The loader takes an absolute path as it is, so nothing in a name is decoded or cut off.
#[test]
fn a_stored_name_reaches_the_loader_as_a_path() {
    let root = std::path::Path::new("/tmp/typr/attachments");
    for name in ["Q1:Q2.png", "a%20b.png", "a#b.png", "a?b.png"] {
        let found = sources(&image_reference("a", name), root);
        assert!(
            matches!(
                found.first().and_then(|src| resolve(src, None)),
                Some(Location::File(ref path)) if *path == root.join(name)
            ),
            "{name}: {found:?}"
        );
    }
}

/// One of every block and inline the parser makes. An nsh upgrade that adds one belongs here.
const EVERY_KIND: &str = "# Heading\n\n\
Plain **strong** *emphasis* ~~struck~~ <u>under</u> <mark>marked</mark> ==also== \
<span style=\"color: red\">red</span> x<sup>2</sup> H<sub>2</sub>O <small>small</small> \
`code` <kbd>K</kbd> [link](page) $a+b$ ![web](https://example.com/a.png) note[^1]\\\n\
broken line.\n\n\
> quoted\n\n> [!TIP]\n> alert\n\n\
- bullet\n- [x] task\n\n1. ordered\n\n\
```rust\nfn main() {}\n```\n\n\
$$\nx^2\n$$\n\n\
| a | b |\n| :-- | --: |\n| 1 | 2 |\n\n\
---\n\n\
<details open><summary>more</summary>\n\ninside\n\n</details>\n\n\
[^1]: footnote";

#[test]
fn every_kind_of_block_is_read_as_the_view_reads_it() {
    let read = document(EVERY_KIND, &root());
    assert_eq!(read, as_written(EVERY_KIND));
    let shown = format!("{read:?}");
    for kind in [
        "Paragraph",
        "Heading",
        "Blockquote",
        "List",
        "CodeBlock",
        "Math",
        "Table",
        "Rule",
        "Details",
        "Text",
        "Strong",
        "Emphasis",
        "Strikethrough",
        "Underline",
        "Highlight",
        "Custom",
        "TextStyle",
        "Superscript",
        "Small",
        "Subscript",
        "Code",
        "Keyboard",
        "Link",
        "Image",
        "Break",
        "FootnoteReference",
        "Footnote",
    ] {
        assert!(shown.contains(kind), "no {kind} in {shown}");
    }
}

/// The view as it was, reading the text itself.
#[component]
fn FromText() -> impl IntoElement {
    use typr::ui::typography::TypographyExt;

    typr::ui::tokens::install();
    text_view()
        .markdown(Some(SharedString::from(EVERY_KIND)))
        .extensions(extensions())
        .render_custom(extensions::render)
        .text_sm()
        .role_prose()
        .text_color(typr::ui::tokens::foreground)
}

#[component]
fn FromDocument() -> impl IntoElement {
    typr::ui::tokens::install();
    typr::ui::text_view::text_view().source(EVERY_KIND)
}

fn nodes_of(app: &mut Headless) -> Vec<String> {
    // The built-in syntax highlighter loads syntect grammars on a blocking thread on first use,
    // so `settle` can return before the Rust code block receives its highlighted spans.
    app.wait_until(
        "code block highlighted",
        std::time::Duration::from_secs(10),
        |screen| {
            screen.layout_nodes().iter().any(|node| {
                node.text
                    .as_ref()
                    .is_some_and(|t| t.text.text == "fn main() {}" && t.text.spans.len() > 1)
            })
        },
    )
    .expect("code block should highlight");
    app.settle();
    app.screen()
        .layout_nodes()
        .into_iter()
        .map(|node| {
            let text = format!("{:?}", node.text);
            // A text's background names the view it is on, which differs from app to app.
            let text = text
                .split("node: ")
                .enumerate()
                .map(|(i, part)| match i {
                    0 => part,
                    _ => part.trim_start_matches(|c: char| c.is_ascii_digit()),
                })
                .collect::<Vec<_>>()
                .join("node: ");
            format!("{:?} {:?} {text}", node.kind, node.bounds)
        })
        .collect()
}

#[test]
fn every_kind_of_block_draws_the_same_from_the_parsed_document() {
    let from_text = nodes_of(&mut start::<FromText>());
    assert!(from_text.len() > 40, "{}", from_text.len());
    let from_document = nodes_of(&mut start::<FromDocument>());
    for (at, (a, b)) in from_document.iter().zip(&from_text).enumerate() {
        assert_eq!(a, b, "node {at}");
    }
    assert_eq!(from_document.len(), from_text.len());
}
