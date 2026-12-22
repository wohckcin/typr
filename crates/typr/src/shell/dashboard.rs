//! Dashboard state and store refresh controller for `Screen::Dashboard`.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

use nsh_core::prelude::*;
use typr_core::model::{DayActivity, Id, Snapshot};
use typr_core::store::{Command, Outcome};
use typr_core::time::{Clock, SystemClock};

use crate::pages::dashboard::{DashboardAction, current_study_year, dashboard};

use super::screen::Screen;
use super::store_bridge::StoreBridge;

/// The new cards the store can still serve today across the library, asked again when the snapshot
/// or the study day changes; `None` until it first answers.
pub(super) fn new_available(
    bridge: StoreBridge,
    snapshot_signal: Signal<Snapshot>,
    today: Memo<i64>,
) -> Signal<Option<usize>> {
    let new_available = signal(None);
    let offset_ms = crate::day_offset::local_offset_ms();
    effect(move || {
        snapshot_signal.with(|_| ());
        today.get();
        bridge.submit(
            Command::NewPrompts {
                now_ms: SystemClock.now_ms(),
                offset_ms,
                seed: 0,
                deck: None,
            },
            false,
            Some(Box::new(move |result| {
                if let Ok(Outcome::New(prompts)) = result {
                    let distinct = prompts
                        .into_iter()
                        .map(|prompt| prompt.card)
                        .collect::<HashSet<Id>>()
                        .len();
                    new_available.set(Some(distinct));
                }
            })),
        );
    });
    new_available
}

/// Owns live activity history and selected year for the Home Dashboard, refreshing whenever the
/// Dashboard opens, the year or study day changes, or the snapshot moves.
#[derive(Clone)]
pub(super) struct DashboardController {
    snapshot_signal: Signal<Snapshot>,
    activity: Signal<Vec<DayActivity>>,
    new_available: Signal<Option<usize>>,
    year: Signal<i32>,
    now: Signal<i64>,
}

impl DashboardController {
    /// Creates a Dashboard controller and installs its store refresh effect.
    pub(super) fn new(
        bridge: StoreBridge,
        snapshot_signal: Signal<Snapshot>,
        screen: Signal<Screen>,
        now: Signal<i64>,
        today: Memo<i64>,
        new_available: Signal<Option<usize>>,
    ) -> Self {
        let offset_ms = crate::day_offset::local_offset_ms();
        let activity = signal(Vec::new());
        let year = signal(current_study_year(now.get_untracked(), offset_ms));
        let generation = Rc::new(Cell::new(0_u64));

        {
            let bridge = bridge.clone();
            let generation = Rc::clone(&generation);
            effect(move || {
                let current_screen = screen.get();
                let _revision = snapshot_signal.with(|s| s.revision);
                let _selected_year = year.get();
                today.get();

                if !matches!(current_screen, Screen::Dashboard) {
                    return;
                }

                let seq = generation.get().wrapping_add(1);
                generation.set(seq);

                let gen_activity = Rc::clone(&generation);
                bridge.submit(
                    Command::DailyActivity {
                        from_ms: i64::MIN,
                        to_ms: i64::MAX,
                        offset_ms,
                    },
                    false,
                    Some(Box::new(move |result| {
                        if gen_activity.get() != seq {
                            return;
                        }
                        if let Ok(Outcome::DailyActivity(rows)) = result {
                            activity.set(rows);
                        }
                    })),
                );
            });
        }

        Self {
            snapshot_signal,
            activity,
            new_available,
            year,
            now,
        }
    }

    /// Switches the heatmap calendar year.
    pub(super) fn select_year(&self, year: i32) {
        self.year.set(year);
    }

    /// Renders the Dashboard page bound to live signals.
    pub(super) fn render(
        &self,
        closed: Memo<bool>,
        on_action: impl Fn(DashboardAction) + Clone + 'static,
    ) -> impl IntoElement {
        let now = self.now;
        dashboard(
            self.snapshot_signal,
            self.activity,
            self.new_available,
            self.year,
            closed,
            move || now.get(),
            crate::day_offset::local_offset_ms(),
            on_action,
        )
    }
}
