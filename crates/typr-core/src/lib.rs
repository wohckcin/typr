//! The headless backend of `typr`: domain model, spaced-repetition scheduling, study sessions,
//! card syntax, library rules, SQLite persistence, and import/export.
//!
//! `typr-core` depends on no windowing or UI toolkit (`nsh-*`) and reads no ambient OS directories,
//! system clocks, or local timezones. Front ends supply storage paths, timestamps, and timezone
//! offsets explicitly:
//!
//! - [`model`]: pure value types (`Snapshot`, `Deck`, `CardSummary`, `Settings`, `ViewSpec`).
//! - [`error`]: [`error::StoreError`] and domain validation errors.
//! - [`time`]: `Clock` abstraction and study-day rollover math (`04:00` local).
//! - [`content`]: card syntax (`sides`, `hidden` cloze, `template`, `reference`, `embed`/`plain`).
//! - [`schedule`]: `Scheduler` trait, `FixedMultiplier`, and FSRS-5 (`schedule::fsrs`).
//! - [`session`]: interactive study `Session` state machine and `Queue`.
//! - [`library`]: card/deck edit rules, `Inbox` filters, and `due_counts`.
//! - [`store`]: synchronous [`store::Db`] and async worker [`store::Handle`] (`Store` trait).
//! - [`transfer`]: `.typr` export, attachment storage, Mochi archive, CSV, and Markdown I/O.

pub mod content;
pub mod error;
pub mod library;
pub mod model;
pub mod schedule;
pub mod session;
pub mod store;
pub mod time;
pub mod transfer;

pub(crate) mod shuffle;
