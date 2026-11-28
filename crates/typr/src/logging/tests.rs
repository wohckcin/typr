use super::*;

use std::io::Write;
use std::sync::{Arc, Mutex};
use tracing_subscriber::fmt::MakeWriter;

#[derive(Clone)]
struct SharedWriter(Arc<Mutex<Vec<u8>>>);

impl Write for SharedWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for SharedWriter {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

#[test]
fn directive_defaults_to_warn_scopes_bare_levels_and_keeps_full_directives() {
    assert_eq!(directive_from(None), "typr=warn");
    assert_eq!(directive_from(Some("  ")), "typr=warn");
    assert_eq!(directive_from(Some("nonsense")), "typr=warn");
    assert_eq!(directive_from(Some("info")), "typr=info");
    assert_eq!(directive_from(Some("TRACE")), "typr=trace");
    assert_eq!(
        directive_from(Some("typr=debug,nsh=info")),
        "typr=debug,nsh=info"
    );
}

#[test]
fn filter_hides_info_below_warn_and_other_targets_for_bare_level() {
    let buf = Arc::new(Mutex::new(Vec::new()));
    let subscriber = tracing_subscriber::registry()
        .with(filter_from(Some("info")))
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(SharedWriter(Arc::clone(&buf))),
        );
    tracing::subscriber::with_default(subscriber, || {
        tracing::info!(target: "typr::test", "interesting typr info");
        tracing::info!(target: "other_crate", "noisy dependency info");
    });
    let output = String::from_utf8(
        buf.lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone(),
    )
    .expect("utf8");
    assert!(output.contains("interesting typr info"), "{output}");
    assert!(!output.contains("noisy dependency info"), "{output}");

    let warn_buf = Arc::new(Mutex::new(Vec::new()));
    let warn_subscriber = tracing_subscriber::registry()
        .with(filter_from(None))
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(SharedWriter(Arc::clone(&warn_buf))),
        );
    tracing::subscriber::with_default(warn_subscriber, || {
        tracing::info!(target: "typr::test", "filtered out info");
        tracing::warn!(target: "typr::test", "kept warning");
    });
    let warn_output = String::from_utf8(
        warn_buf
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone(),
    )
    .expect("utf8");
    assert!(!warn_output.contains("filtered out info"), "{warn_output}");
    assert!(warn_output.contains("kept warning"), "{warn_output}");
}

#[test]
fn a_description_walks_the_whole_chain() {
    use typr_core::store::StoreError;

    let error = StoreError::Io(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "denied",
    ));
    let described = describe(&error);
    assert!(
        described.starts_with("a file operation on the library failed"),
        "{described}"
    );
    assert!(described.contains("denied"), "{described}");
    assert_eq!(
        described.matches("denied").count(),
        1,
        "the cause appears once: {described}"
    );
}

#[test]
fn installing_writes_events_to_the_daily_log_and_shutdown_flushes() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = install(dir.path(), filter_from(Some("info"))).expect("installed");
    assert_eq!(install(dir.path(), filter_from(Some("info"))).unwrap(), path);

    tracing::warn!(target: "typr", "the library stopped");
    tracing::info!(target: "typr", command = "CreateDeck", "store command completed");
    shutdown();

    let entries: Vec<PathBuf> = std::fs::read_dir(dir.path())
        .expect("read logs dir")
        .map(|entry| entry.expect("dir entry").path())
        .collect();
    assert_eq!(entries.len(), 1, "one daily log file: {entries:?}");
    let written = std::fs::read_to_string(&entries[0]).expect("read the log");
    assert!(
        written.contains("the library stopped"),
        "the warning reached the file: {written}"
    );
    assert!(
        written.contains("CreateDeck") && written.contains("store command completed"),
        "the structured info event reached the file: {written}"
    );
}
