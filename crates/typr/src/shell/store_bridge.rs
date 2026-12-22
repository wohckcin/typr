//! Async bridge between the background `"typr-store"` worker and the UI thread, plus transfer
//! entry points (import/export).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker as TaskWaker};

use nsh_core::file_dialog::{OpenDialog, SaveDialog};
use nsh_core::prelude::*;
use typr_core::error::StoreError;
use typr_core::model::{Id, Snapshot};
use typr_core::store::{Command, Db, Handle, Outcome, Store, UNPROMPTED, Waker};
use typr_core::time::{Clock, SystemClock};

use crate::pages::diagnostics::SlowCommand;
use crate::ui::toast::Toasts;

/// How long a store command may take before the diagnostics screen lists it, in milliseconds.
const SLOW_COMMAND_MS: u32 = 100;

/// Bridges notifications from the background `"typr-store"` thread onto the NSH UI async executor.
pub struct WakeSignal {
    inner: Mutex<WakeInner>,
}

struct WakeInner {
    pending: bool,
    closed: bool,
    waker: Option<TaskWaker>,
}

impl WakeSignal {
    /// A fresh wake bridge with no pending events.
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(WakeInner {
                pending: false,
                closed: false,
                waker: None,
            }),
        }
    }

    /// A [`Waker`] callback suitable for [`Handle::spawn`].
    pub fn waker(self: &Arc<Self>) -> Waker {
        let signal = Arc::clone(self);
        Arc::new(move || signal.notify())
    }

    fn notify(&self) {
        let waker = {
            let mut inner = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            inner.pending = true;
            inner.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    fn close(&self) {
        let waker = {
            let mut inner = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            inner.closed = true;
            inner.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    fn next(self: &Arc<Self>) -> WakeNext {
        WakeNext(Arc::clone(self))
    }
}

impl Default for WakeSignal {
    fn default() -> Self {
        Self::new()
    }
}

struct WakeNext(Arc<WakeSignal>);

impl Future for WakeNext {
    type Output = bool;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<bool> {
        let mut inner = self
            .0
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if inner.pending {
            inner.pending = false;
            return Poll::Ready(true);
        }
        if inner.closed {
            return Poll::Ready(false);
        }
        inner.waker = Some(cx.waker().clone());
        Poll::Pending
    }
}

/// Closes the wake bridge when the shell unmounts so its event loop exits cleanly.
pub(super) struct WakeGuard(Arc<WakeSignal>);

impl Drop for WakeGuard {
    fn drop(&mut self) {
        self.0.close();
    }
}

pub(super) type DoneCallback = Box<dyn FnOnce(Result<Outcome, StoreError>)>;

struct PendingCommand {
    name: &'static str,
    republish: bool,
    on_done: Option<DoneCallback>,
}

/// Owns command submission and worker event draining for one shell instance.
#[derive(Clone)]
pub(super) struct StoreBridge {
    handle: Option<Rc<Handle>>,
    pending: Rc<RefCell<HashMap<u64, PendingCommand>>>,
    snapshot_signal: Signal<Snapshot>,
    stopped: Signal<bool>,
    results: Toasts,
    /// Whether the open editor has already been told that its draft was refused.
    draft_told: Rc<Cell<bool>>,
}

impl StoreBridge {
    /// Creates a bridge and starts the UI-thread drain loop when a worker handle is present.
    ///
    /// Returns the guard that keeps the handle and wake loop alive for the lifetime of the shell's
    /// reactive owner.
    pub(super) fn new(
        store: Option<(Rc<Handle>, Arc<WakeSignal>)>,
        snapshot_signal: Signal<Snapshot>,
        stopped: Signal<bool>,
        slow: Signal<Vec<SlowCommand>>,
        results: Toasts,
    ) -> (Self, Option<(Rc<Handle>, WakeGuard)>) {
        let (handle, wake) = match store {
            Some((handle, wake)) => (Some(handle), Some(wake)),
            None => (None, None),
        };
        let pending: Rc<RefCell<HashMap<u64, PendingCommand>>> =
            Rc::new(RefCell::new(HashMap::new()));

        let draft_told = Rc::new(Cell::new(false));

        if let (Some(handle_rc), Some(wake_arc)) = (&handle, &wake) {
            let weak = Rc::downgrade(handle_rc);
            let pending = Rc::clone(&pending);
            let wake_loop = Arc::clone(wake_arc);
            let draft_told = Rc::clone(&draft_told);
            let drain = move |handle: &Handle| {
                drain_events(
                    handle,
                    &pending,
                    snapshot_signal,
                    stopped,
                    slow,
                    results,
                    &draft_told,
                );
            };
            spawn(async move {
                while wake_loop.next().await {
                    let Some(handle) = weak.upgrade() else {
                        break;
                    };
                    drain(&handle);
                }
                if let Some(handle) = weak.upgrade() {
                    drain(&handle);
                }
            });
        }

        let owner = handle.clone().zip(wake.map(WakeGuard));
        let bridge = Self {
            handle,
            pending,
            snapshot_signal,
            stopped,
            results,
            draft_told,
        };
        (bridge, owner)
    }

    /// Submits one command to the background store worker, returning its command id when accepted.
    pub(super) fn submit(
        &self,
        command: Command,
        republish: bool,
        on_done: Option<DoneCallback>,
    ) -> Option<u64> {
        let handle = self.handle.as_ref()?;
        let name = command.name();
        match handle.submit(command) {
            Ok(id) => {
                tracing::debug!(id, command = name, "store command submitted");
                self.pending.borrow_mut().insert(
                    id,
                    PendingCommand {
                        name,
                        republish,
                        on_done,
                    },
                );
                Some(id)
            }
            Err(error) => {
                note_refusal(&error, self.stopped);
                match on_done {
                    Some(callback) => callback(Err(error)),
                    None => tell_unhandled(self.results, name, &error, &self.draft_told),
                }
                None
            }
        }
    }

    /// Whether there is a store to answer a command.
    pub(super) fn has_store(&self) -> bool {
        self.handle.is_some()
    }

    /// An editor has opened: a refused draft is news again.
    pub(super) fn rearm_draft_notice(&self) {
        self.draft_told.set(false);
    }

    /// Toasts "<what>: <reason>" for a refusal, unless the stopped notice already says it.
    pub(super) fn tell(&self, what: &str, error: &StoreError) {
        tell(self.results, what, error);
    }

    /// Toasts a refusal the store was never asked about.
    pub(super) fn say(&self, what: &'static str) {
        self.results.push(what.into());
    }

    /// Submits a command and refreshes `snapshot_signal` when it finishes writing.
    pub(super) fn apply(&self, command: Command) {
        self.submit(command, true, None);
    }

    /// Submits a command without republishing the snapshot signal when it finishes.
    pub(super) fn quiet_apply(&self, command: Command) {
        self.submit(command, false, None);
    }

    /// Republishes the worker's latest snapshot immediately.
    pub(super) fn reopen(&self) {
        if let Some(handle) = self.handle.as_ref() {
            self.snapshot_signal.set((*handle.snapshot()).clone());
        }
    }

    /// Republishes the worker's latest snapshot when its revision moved ahead of the UI signal.
    pub(super) fn reopen_if_stale(&self) {
        if let Some(handle) = self.handle.as_ref() {
            let latest = handle.snapshot();
            let current = self.snapshot_signal.with_untracked(|s| s.revision);
            if latest.revision != current {
                self.snapshot_signal.set((*latest).clone());
            }
        }
    }

    /// Opens the save dialog and exports the library on the store worker.
    pub(super) fn spawn_export(&self, results: Toasts) {
        let bridge = self.clone();
        spawn(async move {
            match pick_save_path(SaveDialog::new().file_name("typr-library.sqlite3")).await {
                Ok(Some(path)) => {
                    let target = path.clone();
                    bridge.submit(
                        Command::ExportLibrary { target: path },
                        false,
                        Some(Box::new(move |result| {
                            results.push(export_line(result, &target).into());
                        })),
                    );
                }
                Ok(None) => {}
                Err(why) => results.push(why.into()),
            }
        });
    }

    /// Opens the save dialog and writes one deck's cards to it as CSV or Markdown.
    pub(super) fn spawn_deck_export(
        &self,
        deck: Id,
        name: String,
        markdown: bool,
        results: Toasts,
    ) {
        let bridge = self.clone();
        spawn(async move {
            let file = format!("{name}.{}", if markdown { "md" } else { "csv" });
            match pick_save_path(SaveDialog::new().file_name(file)).await {
                Ok(Some(target)) => {
                    let shown = target.clone();
                    let command = if markdown {
                        Command::ExportMarkdown { deck, target }
                    } else {
                        Command::ExportCsv { deck, target }
                    };
                    bridge.submit(
                        command,
                        false,
                        Some(Box::new(move |result| {
                            results.push(export_line(result, &shown).into());
                        })),
                    );
                }
                Ok(None) => {}
                Err(why) => results.push(why.into()),
            }
        });
    }

    /// Opens the file picker and imports cards into one deck from CSV or Markdown.
    pub(super) fn spawn_deck_import(&self, deck: Id, markdown: bool, results: Toasts) {
        let bridge = self.clone();
        spawn(async move {
            match pick_paths(OpenDialog::files()).await {
                Ok(Some(paths)) => {
                    let Some(source) = paths.into_iter().next() else {
                        return;
                    };
                    let shown = source.clone();
                    let command = if markdown {
                        Command::ImportMarkdown { deck, source }
                    } else {
                        Command::ImportCsv { deck, source }
                    };
                    bridge.submit(
                        command,
                        true,
                        Some(Box::new(move |result| {
                            results.push(import_line(result, &shown).into());
                        })),
                    );
                }
                Ok(None) => {}
                Err(why) => results.push(why.into()),
            }
        });
    }

    /// Opens the file picker and imports a Mochi archive on the store worker.
    pub(super) fn spawn_import(&self, attachments: PathBuf, results: Toasts) {
        let bridge = self.clone();
        spawn(async move {
            match pick_paths(OpenDialog::files()).await {
                Ok(Some(paths)) => {
                    let Some(archive) = paths.into_iter().next() else {
                        return;
                    };
                    let label_path = archive.clone();
                    // Through the one store worker: a stoppage is flagged and the snapshot re-read.
                    bridge.submit(
                        import_command(&archive, &attachments),
                        true,
                        Some(Box::new(move |result| {
                            results.push(import_line(result, &label_path).into());
                        })),
                    );
                }
                Ok(None) => {}
                Err(why) => results.push(why.into()),
            }
        });
    }
}

/// Logs a refused command, and stops the library when the refusal is fatal.
fn note_refusal(error: &StoreError, stopped: Signal<bool>) {
    let why = crate::logging::describe(error);
    if error.is_fatal() {
        stopped.set(true);
        tracing::error!(error = %why, "store refused a command");
    } else {
        tracing::warn!(error = %why, "store refused a command");
    }
}

fn tell(results: Toasts, what: &str, error: &StoreError) {
    if !error.is_fatal() {
        results.push(format!("{what}: {}", crate::logging::describe(error)).into());
    }
}

/// Tells a refusal no handler will hear. Drafts are written per keystroke, so they tell once.
fn tell_unhandled(results: Toasts, name: &str, error: &StoreError, draft_told: &Cell<bool>) {
    if !matches!(name, "SetDraft" | "SetFieldDraft") || !draft_told.replace(true) {
        tell(results, "Not done", error);
    }
}

fn drain_events(
    handle: &Handle,
    pending: &RefCell<HashMap<u64, PendingCommand>>,
    snapshot_signal: Signal<Snapshot>,
    stopped: Signal<bool>,
    slow: Signal<Vec<SlowCommand>>,
    results: Toasts,
    draft_told: &Cell<bool>,
) {
    for event in handle.poll() {
        if event.id == UNPROMPTED {
            if let Err(error) = event.result {
                let why = crate::logging::describe(&error);
                if error.is_fatal() {
                    stopped.set(true);
                    tracing::error!(error = %why, "store worker reported an error");
                } else {
                    // A snapshot that could not be re-read: the worker keeps running.
                    tracing::warn!(error = %why, "store worker reported an error");
                    results.push(format!("The library could not be re-read: {why}").into());
                }
            }
            continue;
        }
        let entry = pending.borrow_mut().remove(&event.id);
        let (republish, on_done) = match entry {
            Some(entry) => {
                match &event.result {
                    Ok(_) => {
                        let millis = u32::try_from(event.elapsed.as_millis()).unwrap_or(u32::MAX);
                        if millis >= SLOW_COMMAND_MS {
                            tracing::warn!(
                                id = event.id,
                                command = entry.name,
                                duration_ms = millis,
                                "slow store command"
                            );
                            slow.update(|list| {
                                list.push(SlowCommand {
                                    name: entry.name.into(),
                                    millis,
                                })
                            });
                        } else {
                            tracing::debug!(
                                id = event.id,
                                command = entry.name,
                                duration_ms = millis,
                                "store command completed"
                            );
                        }
                    }
                    Err(error) => {
                        note_refusal(error, stopped);
                        if entry.on_done.is_none() {
                            tell_unhandled(results, entry.name, error, draft_told);
                        }
                    }
                }
                (entry.republish, entry.on_done)
            }
            None => (true, None),
        };
        if republish && event.result.as_ref().is_ok_and(Outcome::writes) {
            snapshot_signal.set((*handle.snapshot()).clone());
        }
        if let Some(callback) = on_done {
            callback(event.result);
        }
    }
}

/// Exports the library to `target` and gives the line the diagnostics screen states.
pub fn export_to(db: &Db, target: &Path) -> String {
    export_line(
        db.apply(
            &Command::ExportLibrary {
                target: target.to_path_buf(),
            },
            SystemClock.now_ms(),
        ),
        target,
    )
}

fn export_line(result: Result<Outcome, StoreError>, target: &Path) -> String {
    match result {
        Ok(_) => format!("Exported to {}", target.display()),
        Err(error) => crate::logging::describe(&error),
    }
}

/// Imports the Mochi archive at `archive` and gives the line the diagnostics screen states: what
/// arrived, or why the file was refused.
pub fn import_from(db: &Db, archive: &Path, attachments: &Path) -> String {
    let command = import_command(archive, attachments);
    import_line(db.apply(&command, SystemClock.now_ms()), archive)
}

fn import_command(archive: &Path, attachments: &Path) -> Command {
    Command::ImportArchive {
        archive: archive.to_path_buf(),
        attachments: attachments.to_path_buf(),
    }
}

fn import_line(result: Result<Outcome, StoreError>, archive: &Path) -> String {
    match result {
        Ok(Outcome::Imported(report)) => format!(
            "Imported {} decks, {} cards, {} reviews and {} pictures from {}",
            report.decks,
            report.cards,
            report.reviews,
            report.images,
            archive
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("the archive")
        ),
        Ok(_) => "Imported".to_owned(),
        Err(error) => crate::logging::describe(&error),
    }
}
