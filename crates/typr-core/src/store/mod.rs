//! The store: one SQLite file, one writer thread, and `Store` as the only door.
//!
//! Views never touch a `Connection`: they submit a command and read the snapshot the store task
//! publishes. `db` holds the SQL and runs synchronously, so tests exercise it without a thread;
//! `task` is the single worker that owns the file.

mod command;
mod db;
mod schema;
mod task;

pub use command::{Command, Event, Outcome, Store};
pub use db::Db;
pub use schema::{CURRENT_VERSION, SchemaFacts};
pub use task::{Handle, UNPROMPTED, Waker, WorkerStatus};

#[cfg(test)]
mod tests;
