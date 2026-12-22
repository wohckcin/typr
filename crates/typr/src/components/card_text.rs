//! A card's text and picture as every screen draws them: a picture is named by its file alone and
//! lives under the attachments root. Draw card content with [`card_text`] or [`card_picture`], never
//! with a bare text view, or its pictures go missing.

use std::path::Path;

use nsh_core::prelude::*;

use crate::ui::text_view::{pictures::local, text_view};
use crate::ui::tokens;

/// The markdown `source` as prose, its pictures loaded from `root`.
pub fn card_text<S: Fn() -> SharedString + 'static>(
    root: &Path,
    source: S,
) -> impl IntoElement + Styled + use<S> {
    let root = SharedString::from(root.display().to_string());
    // A parent that centers its children sizes this by its widest picture without the limit.
    text_view().source(source).root(root).max_w(relative(1.0))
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
