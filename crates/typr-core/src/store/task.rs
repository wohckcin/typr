//! The store task: one worker thread owns the `Connection`, the UI only ever sends commands.
//!
//! Every command carries an id and comes back as exactly one [`Event`], so "the grade is written
//! before the next card is shown" is a property of the protocol rather than a hope. When a
//! command arrives, the worker applies it, re-publishes the snapshot, records the event and wakes
//! the frame loop. `poll` returns only the events that arrived since the last call, which is what
//! lets `AppSpec::poll` report "nothing happened" and cost an idle frame nothing.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

use super::command::{Command, Event, Outcome, Store};
use super::db::Db;
use crate::error::StoreError;
use crate::model::Snapshot;
use crate::time::Clock;

/// What the worker calls once its answer is published and readable.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// The id an [`Event`] carries when it answers no request: the worker says what went wrong without
/// a caller having asked. The UI shows its error and matches it against nothing.
pub const UNPROMPTED: u64 = 0;

/// Everything the worker publishes for the UI thread.
struct Shared {
    snapshot: Mutex<Arc<Snapshot>>,
    events: Mutex<Vec<Event>>,
    waker: Waker,
}

/// How the worker's thread ended, readable after the [`Handle`] is gone.
///
/// `Drop for Handle` runs during the app's teardown, so nothing can ask the handle anything
/// afterwards. The application keeps a clone of this instead, and records it at quit.
#[derive(Clone, Default)]
pub struct WorkerStatus(Arc<Mutex<Option<Arc<StoreError>>>>);

impl WorkerStatus {
    /// The error the worker ended with, if it ended abnormally.
    pub fn ended(&self) -> Option<Arc<StoreError>> {
        lock(&self.0).as_ref().map(Arc::clone)
    }

    fn set(&self, error: StoreError) {
        *lock(&self.0) = Some(Arc::new(error));
    }
}

/// The UI's end of the store task.
pub struct Handle {
    tx: Mutex<Option<Sender<Message>>>,
    worker: Mutex<Option<JoinHandle<()>>>,
    shared: Arc<Shared>,
    status: WorkerStatus,
    next_id: AtomicU64,
}

struct Message {
    id: u64,
    command: Command,
}

impl Handle {
    /// Start the worker on an open database.
    pub fn spawn(
        db: Db,
        clock: Box<dyn Clock + Send + Sync>,
        waker: Waker,
    ) -> Result<Self, StoreError> {
        let snapshot = db.snapshot()?;
        let shared = Arc::new(Shared {
            snapshot: Mutex::new(Arc::new(snapshot)),
            events: Mutex::new(Vec::new()),
            waker,
        });
        let (tx, rx) = mpsc::channel();
        let status = WorkerStatus::default();
        let worker = {
            let shared = Arc::clone(&shared);
            let status = status.clone();
            std::thread::Builder::new()
                .name("typr-store".to_string())
                .spawn(move || work(db, rx, shared, clock, status))?
        };
        Ok(Self {
            tx: Mutex::new(Some(tx)),
            worker: Mutex::new(Some(worker)),
            shared,
            status,
            next_id: AtomicU64::new(0),
        })
    }

    /// How the worker's thread ends, observable after this handle is dropped.
    pub fn status(&self) -> WorkerStatus {
        self.status.clone()
    }

    /// Send the last flush and wait for it: the one place the frame thread blocks, because a
    /// grade acknowledged but not yet written is a lost grade.
    pub fn close(&self) {
        drop(lock(&self.tx).take());
        let worker = lock(&self.worker).take();
        if let Some(worker) = worker
            && let Err(payload) = worker.join()
        {
            // A panic that escaped the boundary inside the loop: record it rather than swallow it.
            self.status.set(StoreError::WorkerPanicked {
                message: panic_message(&payload),
            });
        }
    }

    /// Send a command and answer its id.
    ///
    /// A closed worker means a quit is in progress: the command cannot land, so the caller is told
    /// rather than left waiting for an answer that will never come.
    pub fn submit(&self, command: Command) -> Result<u64, StoreError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let sender = lock(&self.tx);
        let tx = sender.as_ref().ok_or(StoreError::Closed)?;
        #[expect(
            clippy::map_err_ignore,
            reason = "a SendError only means the worker is gone, which is Closed"
        )]
        tx.send(Message { id, command })
            .map_err(|_| StoreError::Closed)?;
        Ok(id)
    }
}

impl Drop for Handle {
    /// Dropping the handle is a quit: the worker drains what it was sent and the join waits for
    /// it. The app has no quit hook, so nothing else would ever call [`Handle::close`].
    fn drop(&mut self) {
        self.close();
    }
}

impl Store for Handle {
    fn snapshot(&self) -> Arc<Snapshot> {
        // Cloning the Arc keeps a grade from copying the whole library on the frame thread.
        Arc::clone(&lock(&self.shared.snapshot))
    }

    fn poll(&self) -> Vec<Event> {
        std::mem::take(&mut *lock(&self.shared.events))
    }

    fn submit(&self, command: Command) -> Result<u64, StoreError> {
        Handle::submit(self, command)
    }
}

fn work(
    db: Db,
    rx: Receiver<Message>,
    shared: Arc<Shared>,
    clock: Box<dyn Clock + Send + Sync>,
    status: WorkerStatus,
) {
    while let Ok(message) = rx.recv() {
        let mut batch = Vec::new();
        // The id is copied out before `apply` consumes the message: if that call panics, this is
        // the only place the answer can still be addressed to. It follows the batch, so a panic on
        // the third of five is answered against the third.
        let in_flight = std::cell::Cell::new(message.id);
        // Coalesce: apply everything already queued before paying for the snapshot re-read, so a
        // bulk import costs one read rather than one per row.
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            let mut dirty = apply(&db, &*clock, message, &mut batch);
            while let Ok(next) = rx.try_recv() {
                in_flight.set(next.id);
                dirty |= apply(&db, &*clock, next, &mut batch);
            }
            dirty
        }));
        let dirty = match outcome {
            Ok(wrote) => wrote,
            Err(payload) => {
                // `AssertUnwindSafe` is sound here because the boundary never reuses what the
                // panic may have left half-touched: it answers the ids and stops the loop. The
                // database is consistent because `Db::apply` runs one transaction per command.
                let message = panic_message(&payload);
                batch.push(Event {
                    id: in_flight.get(),
                    result: Err(StoreError::WorkerPanicked {
                        message: message.clone(),
                    }),
                });
                // Everything still queued was accepted, so every one of those sends answered with
                // an id. Those messages die with the receiver, so they are answered here.
                while let Ok(orphan) = rx.try_recv() {
                    batch.push(Event {
                        id: orphan.id,
                        result: Err(StoreError::Closed),
                    });
                }
                // Last, so the failure line ends up saying what actually happened.
                batch.push(Event {
                    id: UNPROMPTED,
                    result: Err(StoreError::WorkerPanicked {
                        message: message.clone(),
                    }),
                });
                lock(&shared.events).extend(batch);
                (shared.waker)();
                status.set(StoreError::WorkerPanicked { message });
                return;
            }
        };
        if dirty && let Some(error) = publish(&db, &shared) {
            batch.push(Event {
                id: UNPROMPTED,
                result: Err(error),
            });
        }
        lock(&shared.events).extend(batch);
        (shared.waker)();
    }
}

/// The text a panic payload carries, or its type when it carries none.
fn panic_message(payload: &Box<dyn std::any::Any + Send>) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        return (*text).to_string();
    }
    if let Some(text) = payload.downcast_ref::<String>() {
        return text.clone();
    }
    // A payload that is neither `&str` nor `String` carries no readable text, and its concrete
    // type is erased behind `dyn Any`, so the record says what it can.
    "panic with a payload that carries no message".to_string()
}

/// Apply one command and record its answer. Returns whether the command wrote to the library.
fn apply(db: &Db, clock: &dyn Clock, message: Message, batch: &mut Vec<Event>) -> bool {
    let result = db.apply(&message.command, clock.now_ms());
    let wrote = result.as_ref().is_ok_and(Outcome::writes);
    batch.push(Event {
        id: message.id,
        result,
    });
    wrote
}

/// Re-read the library and publish it with the next revision.
///
/// A snapshot that cannot be read must not turn a committed command into a failure — the caller
/// would retry work the database has already done — so the error comes back to be reported as an
/// [`UNPROMPTED`] event and the UI shows it.
fn publish(db: &Db, shared: &Shared) -> Option<StoreError> {
    match db.snapshot() {
        Ok(mut snapshot) => {
            let mut published = lock(&shared.snapshot);
            snapshot.revision = published.revision + 1;
            *published = Arc::new(snapshot);
            None
        }
        Err(error) => Some(error),
    }
}

/// Take a lock the worker may have left poisoned.
///
/// A panic while the lock was held would otherwise turn every later frame into a panic too. What
/// sits behind these locks is a published snapshot and a queue of answers, and both are safe to
/// read after a panic: the snapshot is either the last published library or the one being built.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use super::{Handle, UNPROMPTED, lock};
    use crate::store::{Command, Db, Store};
    use crate::time::SystemClock;

    #[test]
    fn a_poisoned_lock_is_still_usable() {
        let mutex = Arc::new(Mutex::new(7));
        let poison = Arc::clone(&mutex);
        let poisoned = std::thread::spawn(move || {
            let _guard = poison.lock().expect("first lock");
            panic!("leave the lock poisoned");
        })
        .join();

        assert!(poisoned.is_err(), "the thread really did panic");
        assert_eq!(
            *lock(&mutex),
            7,
            "the frame keeps reading what the worker left"
        );
    }

    #[test]
    fn a_library_that_cannot_be_read_back_is_reported_not_swallowed() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        let path = dir.path().join("typr.sqlite3");
        let db = Db::open(&path).expect("open");
        let store = Handle::spawn(db, Box::new(SystemClock), Arc::new(|| {})).expect("spawn");

        // A second connection drops a table the snapshot reads, so the next publish fails.
        Db::open(&path)
            .expect("reopen")
            .drop_card_table_for_test()
            .expect("break it");

        store
            .submit(Command::CreateDeck {
                parent: None,
                name: "Chemistry".to_string(),
            })
            .expect("sent");
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut events = Vec::new();
        while events.len() < 2 && Instant::now() < deadline {
            events.extend(store.poll());
            std::thread::sleep(Duration::from_millis(2));
        }

        let reported = events
            .iter()
            .find(|event| event.id == UNPROMPTED)
            .expect("the read-back failure came back as an event");
        assert!(
            reported.result.is_err(),
            "the failure is an error, not a silent success"
        );
        assert!(
            events
                .iter()
                .any(|event| event.id != UNPROMPTED && event.result.is_ok()),
            "the command itself still succeeded"
        );
    }
}
