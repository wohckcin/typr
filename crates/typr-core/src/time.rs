//! Time, clocks, and the study day.
//!
//! Scheduling decisions take a `&dyn Clock` (or explicit `now_ms` + UTC `offset_ms`) rather than
//! reading the wall clock or machine timezone, so tests and alternative front ends stay deterministic.
//! A study day rolls over at 04:00 local time so late-night sessions stay on the same day.

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// One minute in milliseconds.
pub const MINUTE_MS: i64 = 60_000;

/// One day in milliseconds.
pub const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// When one study day becomes the next, counted from local midnight.
pub const ROLLOVER_MS: i64 = 4 * 60 * 60 * 1000;

/// The length of a learning step: a new card's first success, and a failure's relearning step.
pub const LEARNING_STEP_MS: i64 = 10 * MINUTE_MS;

/// A source of the current time.
pub trait Clock {
    /// Milliseconds since the Unix epoch.
    fn now_ms(&self) -> i64;
}

/// The real clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
            .unwrap_or(0)
    }
}

/// A clock a test moves by hand.
#[derive(Debug)]
pub struct TestClock(AtomicI64);

impl TestClock {
    pub fn new(now_ms: i64) -> Self {
        Self(AtomicI64::new(now_ms))
    }

    /// Move time forward by `ms` milliseconds.
    pub fn advance(&self, ms: i64) {
        self.0.fetch_add(ms, Ordering::Relaxed);
    }
}

impl Clock for TestClock {
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::Relaxed)
    }
}

/// Whether something due at `due_at_ms` is due to `clock`.
pub fn is_due(clock: &dyn Clock, due_at_ms: i64) -> bool {
    due_at_ms <= clock.now_ms()
}

/// Which study day `at_ms` falls on, counting from the epoch.
pub fn study_day(at_ms: i64, offset_ms: i64) -> i64 {
    (at_ms + offset_ms - ROLLOVER_MS).div_euclid(DAY_MS)
}

/// The first and last instant of a study day, as `[from, to)`.
pub fn study_day_bounds(day: i64, offset_ms: i64) -> (i64, i64) {
    let from = day * DAY_MS + ROLLOVER_MS - offset_ms;
    (from, from + DAY_MS)
}

/// How many study days before `now_ms` a prompt fell due, which is what a session's `Entry` orders
/// and reshuffles by.
pub fn overdue_days(now_ms: i64, due_at: i64, offset_ms: i64) -> i64 {
    (study_day(now_ms, offset_ms) - study_day(due_at, offset_ms)).max(0)
}

#[cfg(test)]
mod tests {
    use super::{
        Clock, DAY_MS, LEARNING_STEP_MS, ROLLOVER_MS, SystemClock, TestClock, is_due, overdue_days,
        study_day, study_day_bounds,
    };

    /// 2026-01-11T00:00:00Z as milliseconds, in a fixed UTC offset so the test never depends on the
    /// machine's zone.
    const MIDNIGHT: i64 = 1_768_089_600_000;

    #[test]
    fn a_prompt_ten_minutes_out_is_not_due_until_the_clock_reaches_it() {
        let clock = TestClock::new(1_700_000_000_000);
        let due_at = clock.now_ms() + LEARNING_STEP_MS;

        assert!(!is_due(&clock, due_at));
        clock.advance(LEARNING_STEP_MS);
        assert!(is_due(&clock, due_at));
    }

    #[test]
    fn a_prompt_due_exactly_now_is_due() {
        let clock = TestClock::new(1_700_000_000_000);
        assert!(is_due(&clock, clock.now_ms()));
    }

    #[test]
    fn the_system_clock_reports_a_plausible_time() {
        // Later than 2020-01-01 and earlier than 2100-01-01, in milliseconds.
        let now = SystemClock.now_ms();
        assert!(
            now > 1_577_836_800_000 && now < 4_102_444_800_000,
            "now_ms = {now}"
        );
    }

    #[test]
    fn a_moment_just_after_midnight_belongs_to_the_previous_study_day() {
        let just_after_midnight = MIDNIGHT + 30 * 60 * 1000;
        let late_evening = MIDNIGHT - 10 * 60 * 1000;
        assert_eq!(
            study_day(just_after_midnight, 0),
            study_day(late_evening, 0)
        );
    }

    #[test]
    fn the_study_day_turns_over_at_four() {
        let before_four = MIDNIGHT + ROLLOVER_MS - 60_000;
        let at_four = MIDNIGHT + ROLLOVER_MS;
        assert_eq!(study_day(at_four, 0), study_day(before_four, 0) + 1);
    }

    #[test]
    fn bounds_wrap_the_moments_of_one_day() {
        let moment = MIDNIGHT + 13 * 60 * 60 * 1000;
        let day = study_day(moment, 0);
        let (from, to) = study_day_bounds(day, 0);
        assert!(from <= moment && moment < to, "{from} <= {moment} < {to}");
        assert_eq!(to - from, DAY_MS);
        assert_eq!(study_day(from, 0), day);
        assert_eq!(study_day(to - 1, 0), day);
        assert_eq!(study_day(to, 0), day + 1);
    }

    #[test]
    fn an_offset_moves_the_boundary_with_the_clock() {
        // 02:00 UTC is 04:00 at UTC+2: the same instant lands on the next study day.
        let two_am = MIDNIGHT + 2 * 60 * 60 * 1000;
        assert_eq!(
            study_day(two_am, 0),
            study_day(two_am, 2 * 60 * 60 * 1000) - 1
        );
    }

    #[test]
    fn a_prompts_overdue_is_counted_in_study_days() {
        const HOUR: i64 = 3_600_000;
        let noon = 1_768_132_800_000;
        // Due at 09:00 and at 11:00 the same day: one study day, whatever the hours between.
        assert_eq!(overdue_days(noon, noon - 3 * HOUR, 0), 0);
        assert_eq!(overdue_days(noon, noon - HOUR, 0), 0);
        // Due the previous afternoon, and three days back.
        assert_eq!(overdue_days(noon, noon - 20 * HOUR, 0), 1);
        assert_eq!(overdue_days(noon, noon - 72 * HOUR, 0), 3);
        // Not due yet is not overdue.
        assert_eq!(overdue_days(noon, noon + HOUR, 0), 0);
    }
}
