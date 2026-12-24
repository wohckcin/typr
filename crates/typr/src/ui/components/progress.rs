//! Linear progress bar: `nsh_base::progress` styled with Mochi's track and tone fills.

use nsh_base::progress as base_progress;
use nsh_core::element::Prop;
use nsh_core::prelude::*;

use crate::ui::{motion, tokens};

/// The fill tone of a [`Progress`] indicator bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PropEnum)]
pub enum ProgressTone {
    /// Quiet neutral fill (`tokens::progress_fill`).
    #[default]
    Muted,
    /// High-contrast fill (`tokens::progress_fill_strong`).
    Strong,
    /// Overdue or warning fill (`tokens::progress_fill_red`).
    Danger,
    /// Completed mastery fill (`tokens::success`).
    Success,
}

/// Props for [`Progress`].
#[derive(Clone, PartialEq, Props)]
#[non_exhaustive]
pub struct ProgressProps {
    /// Progress percentage (`0.0..=100.0`; `NaN` and out-of-bounds values clamp cleanly).
    #[prop(default)]
    pub value: Prop<f32>,
    /// Visual tone of the filled indicator.
    #[prop(default)]
    pub tone: Prop<ProgressTone>,
    /// Whether total extent is unknown.
    #[prop(default)]
    pub indeterminate: Prop<bool>,
    /// Accessible name read by screen readers.
    #[prop(default)]
    pub accessibility_label: Prop<Option<SharedString>>,
}

/// A Mochi `6pt` rounded progress bar over `nsh_base::progress`.
#[component]
pub fn Progress(props: ProgressProps) -> impl IntoElement {
    let tone = props.tone;
    let fill = move || match tone.get() {
        ProgressTone::Muted => tokens::progress_fill(),
        ProgressTone::Strong => tokens::progress_fill_strong(),
        ProgressTone::Danger => tokens::progress_fill_red(),
        ProgressTone::Success => tokens::success(),
    };
    base_progress()
        .value(props.value)
        .indeterminate(props.indeterminate)
        .accessibility_label(props.accessibility_label)
        .w_full()
        .track_style(|s| {
            s.w_full()
                .h(px(6.0))
                .rounded_full()
                .overflow_hidden()
                .bg(tokens::progress_track)
        })
        .indicator_style(move |s| {
            let s = s
                .h_full()
                .rounded_full()
                .bg(fill)
                .style_when(move || props.indeterminate.get(), |s| s.w(relative(0.4)));
            if reduce_motion() {
                s
            } else {
                s.transition_all().duration(motion::FAST)
            }
        })
}

/// Decorative `6pt` empty track matching [`Progress`] geometry without exposing a progressbar role,
/// used to keep non-studyable deck cards aligned with studyable peers in the same row.
pub fn empty_progress_track() -> impl IntoElement {
    view()
        .w_full()
        .h(px(6.0))
        .rounded_full()
        .bg(tokens::progress_track)
}
