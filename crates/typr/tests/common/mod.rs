//! The study screen over a store that answers at once, for tests that have no worker.

#![allow(dead_code)] // each test binary uses its own part of this

use std::cell::RefCell;
use std::rc::Rc;

use nsh_core::prelude::*;
use typr::pages::study::{GradeRefused, Review, study_async};
use typr_core::model::{Grade, Id};
use typr_core::session::Session;
use typr_core::time::{Clock, SystemClock};

pub fn study(
    session: Rc<RefCell<Session>>,
    on_grade: impl Fn(Id, String, Grade) -> Result<(), GradeRefused> + Clone + 'static,
    on_leave: impl Fn() + Clone + 'static,
    on_settings: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    study_with(session, Review::default(), on_grade, on_leave, on_settings)
}

pub fn study_with(
    session: Rc<RefCell<Session>>,
    review: Review,
    on_grade: impl Fn(Id, String, Grade) -> Result<(), GradeRefused> + Clone + 'static,
    on_leave: impl Fn() + Clone + 'static,
    on_settings: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let answering = Rc::clone(&session);
    study_async(
        session,
        signal(0),
        signal(false),
        review,
        move |id, key, grade| {
            on_grade(id, key, grade).ok()?;
            // The answer arrives before the screen hears the id, so it is taken here.
            let mut session = answering.borrow_mut();
            session.sent(id as u64);
            session.acknowledge(id as u64, SystemClock.now_ms());
            Some(id as u64)
        },
        on_leave,
        on_settings,
    )
}
