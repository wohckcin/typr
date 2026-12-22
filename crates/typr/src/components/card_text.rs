//! A card's text and picture as every screen draws them: a picture is named by its file alone and
//! lives under the attachments root. Draw card content with [`card_text`] or [`card_picture`], never
//! with a bare text view, or its pictures go missing.

use std::path::{Component, Path, PathBuf};

use nsh_core::prelude::*;
use typr_core::content::{code_ranges, destination};

use crate::ui::text_view::text_view;
use crate::ui::tokens;

/// The markdown `source` as prose, its pictures loaded from `root`.
pub fn card_text<S: Fn() -> SharedString + 'static>(
    root: &Path,
    source: S,
) -> impl IntoElement + Styled + use<S> {
    let root = root.to_owned();
    // A parent that centers its children sizes this by its widest picture without the limit.
    text_view()
        .source(move || SharedString::from(resolve_images(&source(), &root)))
        .max_w(relative(1.0))
}

/// The picture `name` in a frame of its own shape (4:3 until it is measured), so that a rectangle
/// given as fractions of the frame covers the same part of the picture on every screen. A picture
/// that cannot be shown leaves its name.
pub fn card_picture(root: &Path, name: &str) -> View {
    let path = local(root, name)
        .filter(|path| path.is_file())
        .map(|path| path.display().to_string());
    let failed = signal(path.is_none());
    let ratio = signal(4.0_f32 / 3.0);
    let mut frame = view()
        .w_full()
        .flex_shrink_0()
        .relative()
        .overflow_hidden()
        .bg(tokens::muted)
        .aspect_ratio(move || ratio.get());
    if let Some(path) = path {
        let measured = path.clone();
        spawn(async move {
            if let Ok(size) = image_size(measured).await
                && size.width.0 > 0
                && size.height.0 > 0
            {
                ratio.set(size.width.0 as f32 / size.height.0 as f32);
            }
        });
        frame = frame.child(
            image(path)
                .absolute()
                .inset(tokens::flush())
                .object_fit(ResizeMode::Stretch)
                .on_error(move |_: &str| failed.set(true)),
        );
    }
    let name = name.to_owned();
    frame.child(when(failed, move || {
        text(name.clone())
            .text_sm()
            .text_color(tokens::muted_foreground)
    }))
}

/// Where `src` is under `root`; `None` for no root, no name, an absolute path or a `..` segment.
fn local(root: &Path, src: &str) -> Option<PathBuf> {
    let src = src.trim();
    let inside = !root.as_os_str().is_empty()
        && !src.is_empty()
        && !Path::new(src).is_absolute()
        && !Path::new(src)
            .components()
            .any(|c| c == Component::ParentDir);
    inside.then(|| root.join(src))
}

/// The card's text with `![alt](name)` rewritten to the absolute path under `root`, so the renderer
/// loads the copy beside the library. A reference that escapes `root` (an absolute path, a `..`
/// segment) or names nothing is left as written, which draws the renderer's placeholder. Code and
/// embeds (`![[name]]`) are not pictures.
pub fn resolve_images(markdown: &str, root: &Path) -> String {
    let code = code_ranges(markdown);
    let mut out = String::with_capacity(markdown.len());
    let mut rest = markdown;
    while let Some(at) = rest.find("![") {
        out.push_str(&rest[..at]);
        let after = &rest[at..];
        let offset = markdown.len() - after.len();
        if after.starts_with("![[") || code.iter().any(|range| range.contains(&offset)) {
            out.push_str("![");
            rest = &after[2..];
            continue;
        }
        let Some(close) = after.find("](") else {
            out.push_str(after);
            return out;
        };
        let tail = &after[close + 2..];
        let Some((src, used)) = destination::read(tail) else {
            out.push_str(after);
            return out;
        };
        out.push_str(&after[..close + 2]);
        match local(root, src) {
            Some(path) => out.push_str(&destination::write(&path.display().to_string())),
            None => out.push_str(&tail[..used - 1]),
        }
        out.push(')');
        rest = &tail[used..];
    }
    out.push_str(rest);
    out
}
