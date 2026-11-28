# `tracing` + `tracing-subscriber` Logging and Events — Design

- **Intent:** Replace `typr`'s hand-rolled `log::Log` file logger with standard `tracing` + `tracing-subscriber` + `tracing-appender`, writing to both stderr and daily rolling log files in `<data_root>/logs/`, and emit structured runtime events.
- **Goals:**
  - Replace all custom logging plumbing in [logging/mod.rs](../../crates/typr/src/logging/mod.rs) (no custom `Sink`, channel, writer thread, timestamp formatter, or size-rotation code) with `tracing_subscriber::Registry` + `EnvFilter` + two `fmt` layers:
    1. **stderr** (`fmt::layer().compact()`)
    2. **daily rolling files** under `<data_root>/logs/` via `tracing_appender::rolling::Builder` (`Rotation::DAILY`, `filename_prefix("typr")`, `filename_suffix("log")`, bounded to `max_log_files(7)`) wrapped in `tracing_appender::non_blocking` (non-ANSI, flushed by dropping its `WorkerGuard` in `logging::shutdown()`).
  - Keep `describe()` (full error cause chain) as a utility.
  - Read filter from `TYPR_LOG`, falling back to `RUST_LOG`, defaulting to `typr=warn`: bare levels like `TYPR_LOG=info` scope to `typr=info` (keeping dependency logs quiet), while full `EnvFilter` directives (`typr=debug,nsh=info`) pass through as written.
  - Replace `log` with `tracing`, `tracing-subscriber` (`env-filter`, `fmt`), and `tracing-appender` in `crates/typr/Cargo.toml`; migrate all existing `log::*` calls to `tracing::*`.
  - Add structured `tracing` events:
    - **Store (`StoreBridge`):** command submitted (`debug`), completed with `command` and `duration_ms` (`debug`), slow command (`warn`), refused/worker error (`warn`/`error`).
    - **UI (`shell`):** theme changes, sidebar selection, deck create/delete, keymap commands, editor open/new/save/delete/discard, study session start/grade/leave (`info`/`debug`).
- **Non-Goals:** Adding any logging crate to `typr-core`, or changing the Diagnostics or Settings UI (Settings already opens the `logs` folder).
- **Constraints:**
  - `typr-core` stays free of logging crates ([diagnostics/spec.md](../diagnostics/spec.md), [project-structure/spec.md](../project-structure/spec.md)).
  - File writes stay non-blocking on the UI thread and flush cleanly on `logging::shutdown()`.
  - `logging::install` stays idempotent (a second call in the same process does not panic).
- **Approaches considered:**
  - **A — `tracing-subscriber` + `tracing-appender::non_blocking` with custom startup size-rotation:** Keeps single `typr.log` / `typr.log.1` files, but retains custom file rotation code.
  - **B (chosen) — `tracing-subscriber` + `tracing-appender` daily rolling files:** Zero custom file-rotation or logger plumbing; bounded daily files (`max_log_files(7)`) inside `<data_root>/logs/`.
- **Builder notes:** `DEFAULT_FILTER = "typr=warn"`, `MAX_LOG_FILES = 7`, `filter_from_env()` / `directive_from()` / `filter_from()`, updated `logging::tests` verifying `EnvFilter` scoping, `describe`, and end-to-end daily rolling file flush.
