//! Every setting a library holds, as a key the store can validate and a value it can read back.
//!
//! The database stores settings as text, because a library may arrive from a build with fewer or
//! more of them. Text is a storage detail: the rest of the app names a [`SettingKey`] and a typed
//! [`SettingValue`], so a misspelt key or a value of the wrong shape cannot be stored, and the
//! ranges below are checked on the way in and on the way out.

use super::{
    DEFAULT_WEIGHTS, InterfaceStyle, MAX_RETENTION, MIN_RETENTION, SchedulerKind, Theme,
    are_weights, weight_text,
};
use crate::time::{DAY_MS, MINUTE_MS};

/// The narrowest and widest library-wide new-card cap. Zero pauses new cards; a thousand is far
/// beyond any study day a person finishes.
pub const MIN_NEW_PER_DAY: u32 = 0;
pub const MAX_NEW_PER_DAY: u32 = 1_000;

/// The shortest and longest wait a learning or relearning step can ask for.
pub const MIN_LEARNING_STEP_MINUTES: u32 = 1;
pub const MAX_LEARNING_STEP_MINUTES: u32 = 1_440;

/// The shortest and longest cap on a scheduled interval.
pub const MIN_MAX_INTERVAL_DAYS: u32 = 1;
pub const MAX_MAX_INTERVAL_DAYS: u32 = 3_650;

/// The body text size the editor and review use, in points.
pub const MIN_PREVIEW_FONT_SIZE: u32 = 10;
pub const MAX_PREVIEW_FONT_SIZE: u32 = 28;

/// Why a setting key or value was refused.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{value} is not a valid value for {key}")]
#[non_exhaustive]
pub struct SettingError {
    pub key: &'static str,
    pub value: String,
}

/// One setting, named.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingKey {
    NewPerDay,
    LearningStepMinutes,
    MaxIntervalDays,
    Scheduler,
    Retention,
    Weights,
    ReverseDefault,
    Theme,
    InterfaceStyle,
    PreviewFontSize,
    AutoHideWindowControls,
}

/// A setting's value, typed so a caller cannot hand a flag to a number.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingValue {
    Number(u32),
    Flag(bool),
    Scheduler(SchedulerKind),
    Weights(Vec<f64>),
    Theme(Theme),
    InterfaceStyle(InterfaceStyle),
}

/// Settings the user can change.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Settings {
    pub new_per_day: u32,
    pub learning_step_minutes: u32,
    pub max_interval_days: u32,
    pub reverse_default: bool,
    pub scheduler: SchedulerKind,
    pub retention: u32,
    pub weights: Vec<f64>,
    pub theme: Theme,
    pub interface_style: InterfaceStyle,
    pub preview_font_size: u32,
    /// Hide the window controls until the pointer reaches the window's top edge.
    pub auto_hide_window_controls: bool,
}

impl Settings {
    pub const DEFAULT_NEW_PER_DAY: u32 = 20;
    pub const DEFAULT_LEARNING_STEP_MINUTES: u32 = 10;
    pub const DEFAULT_MAX_INTERVAL_DAYS: u32 = 365;
    pub const DEFAULT_RETENTION: u32 = 90;
    pub const DEFAULT_PREVIEW_FONT_SIZE: u32 = 14;

    /// How long a learning step waits, in milliseconds.
    pub fn learning_step_ms(&self) -> i64 {
        i64::from(self.learning_step_minutes) * MINUTE_MS
    }

    /// The furthest a remembered card can be scheduled, in milliseconds.
    pub fn max_interval_ms(&self) -> i64 {
        i64::from(self.max_interval_days) * DAY_MS
    }

    /// The value of `key` in this library.
    pub fn value(&self, key: SettingKey) -> SettingValue {
        key.value(self)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            new_per_day: Self::DEFAULT_NEW_PER_DAY,
            learning_step_minutes: Self::DEFAULT_LEARNING_STEP_MINUTES,
            max_interval_days: Self::DEFAULT_MAX_INTERVAL_DAYS,
            reverse_default: false,
            scheduler: SchedulerKind::default(),
            retention: Self::DEFAULT_RETENTION,
            weights: DEFAULT_WEIGHTS.to_vec(),
            theme: Theme::default(),
            interface_style: InterfaceStyle::default(),
            preview_font_size: Self::DEFAULT_PREVIEW_FONT_SIZE,
            auto_hide_window_controls: false,
        }
    }
}

impl SettingKey {
    pub const ALL: [SettingKey; 11] = [
        SettingKey::NewPerDay,
        SettingKey::LearningStepMinutes,
        SettingKey::MaxIntervalDays,
        SettingKey::Scheduler,
        SettingKey::Retention,
        SettingKey::Weights,
        SettingKey::ReverseDefault,
        SettingKey::Theme,
        SettingKey::InterfaceStyle,
        SettingKey::PreviewFontSize,
        SettingKey::AutoHideWindowControls,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            SettingKey::NewPerDay => "new_per_day",
            SettingKey::LearningStepMinutes => "learning_step_minutes",
            SettingKey::MaxIntervalDays => "max_interval_days",
            SettingKey::Scheduler => "scheduler",
            SettingKey::Retention => "retention",
            SettingKey::Weights => "fsrs_weights",
            SettingKey::ReverseDefault => "reverse_default",
            SettingKey::Theme => "theme",
            SettingKey::InterfaceStyle => "interface_style",
            SettingKey::PreviewFontSize => "preview_font_size",
            SettingKey::AutoHideWindowControls => "auto_hide_window_controls",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "new_per_day" => Some(SettingKey::NewPerDay),
            "learning_step_minutes" => Some(SettingKey::LearningStepMinutes),
            "max_interval_days" => Some(SettingKey::MaxIntervalDays),
            "scheduler" => Some(SettingKey::Scheduler),
            "retention" => Some(SettingKey::Retention),
            "fsrs_weights" => Some(SettingKey::Weights),
            "reverse_default" => Some(SettingKey::ReverseDefault),
            "theme" => Some(SettingKey::Theme),
            "interface_style" => Some(SettingKey::InterfaceStyle),
            "preview_font_size" => Some(SettingKey::PreviewFontSize),
            "auto_hide_window_controls" => Some(SettingKey::AutoHideWindowControls),
            _ => None,
        }
    }

    /// A value no library has ever written for this key.
    pub fn default_value(self) -> SettingValue {
        match self {
            SettingKey::NewPerDay => SettingValue::Number(Settings::DEFAULT_NEW_PER_DAY),
            SettingKey::LearningStepMinutes => {
                SettingValue::Number(Settings::DEFAULT_LEARNING_STEP_MINUTES)
            }
            SettingKey::MaxIntervalDays => {
                SettingValue::Number(Settings::DEFAULT_MAX_INTERVAL_DAYS)
            }
            SettingKey::Scheduler => SettingValue::Scheduler(SchedulerKind::default()),
            SettingKey::Retention => SettingValue::Number(Settings::DEFAULT_RETENTION),
            SettingKey::Weights => SettingValue::Weights(DEFAULT_WEIGHTS.to_vec()),
            SettingKey::ReverseDefault | SettingKey::AutoHideWindowControls => {
                SettingValue::Flag(false)
            }
            SettingKey::Theme => SettingValue::Theme(Theme::default()),
            SettingKey::InterfaceStyle => SettingValue::InterfaceStyle(InterfaceStyle::default()),
            SettingKey::PreviewFontSize => {
                SettingValue::Number(Settings::DEFAULT_PREVIEW_FONT_SIZE)
            }
        }
    }

    /// The value this key holds in `settings`.
    pub fn value(self, settings: &Settings) -> SettingValue {
        match self {
            SettingKey::NewPerDay => SettingValue::Number(settings.new_per_day),
            SettingKey::LearningStepMinutes => SettingValue::Number(settings.learning_step_minutes),
            SettingKey::MaxIntervalDays => SettingValue::Number(settings.max_interval_days),
            SettingKey::Scheduler => SettingValue::Scheduler(settings.scheduler),
            SettingKey::Retention => SettingValue::Number(settings.retention),
            SettingKey::Weights => SettingValue::Weights(settings.weights.clone()),
            SettingKey::ReverseDefault => SettingValue::Flag(settings.reverse_default),
            SettingKey::Theme => SettingValue::Theme(settings.theme),
            SettingKey::InterfaceStyle => SettingValue::InterfaceStyle(settings.interface_style),
            SettingKey::PreviewFontSize => SettingValue::Number(settings.preview_font_size),
            SettingKey::AutoHideWindowControls => {
                SettingValue::Flag(settings.auto_hide_window_controls)
            }
        }
    }

    /// Read stored text as this key's value, refusing anything [`validate`](Self::validate) would.
    pub fn parse_value(self, text: &str) -> Result<SettingValue, SettingError> {
        let refused = || SettingError {
            key: self.as_str(),
            value: text.to_string(),
        };
        let value = match self {
            #[expect(clippy::map_err_ignore, reason = "the value is in SettingError")]
            SettingKey::NewPerDay
            | SettingKey::LearningStepMinutes
            | SettingKey::MaxIntervalDays
            | SettingKey::Retention
            | SettingKey::PreviewFontSize => {
                SettingValue::Number(text.parse::<u32>().map_err(|_| refused())?)
            }
            SettingKey::Scheduler => {
                SettingValue::Scheduler(SchedulerKind::parse(text).ok_or_else(refused)?)
            }
            SettingKey::Weights => {
                #[expect(clippy::map_err_ignore, reason = "the value is in SettingError")]
                let parsed = text
                    .split(',')
                    .map(|part| part.trim().parse::<f64>())
                    .collect::<Result<Vec<f64>, _>>()
                    .map_err(|_| refused())?;
                SettingValue::Weights(parsed)
            }
            SettingKey::ReverseDefault | SettingKey::AutoHideWindowControls => match text {
                "0" => SettingValue::Flag(false),
                "1" => SettingValue::Flag(true),
                _ => return Err(refused()),
            },
            SettingKey::Theme => SettingValue::Theme(Theme::parse(text).ok_or_else(refused)?),
            SettingKey::InterfaceStyle => {
                SettingValue::InterfaceStyle(InterfaceStyle::parse(text).ok_or_else(refused)?)
            }
        };
        self.validate(&value)?;
        Ok(value)
    }

    /// Whether this key accepts this value.
    pub fn validate(self, value: &SettingValue) -> Result<(), SettingError> {
        let accepted = match (self, value) {
            (SettingKey::NewPerDay, SettingValue::Number(n)) => {
                in_range(*n, MIN_NEW_PER_DAY, MAX_NEW_PER_DAY)
            }
            (SettingKey::LearningStepMinutes, SettingValue::Number(n)) => {
                in_range(*n, MIN_LEARNING_STEP_MINUTES, MAX_LEARNING_STEP_MINUTES)
            }
            (SettingKey::MaxIntervalDays, SettingValue::Number(n)) => {
                in_range(*n, MIN_MAX_INTERVAL_DAYS, MAX_MAX_INTERVAL_DAYS)
            }
            (SettingKey::Scheduler, SettingValue::Scheduler(_)) => true,
            (SettingKey::Retention, SettingValue::Number(n)) => {
                in_range(*n, MIN_RETENTION, MAX_RETENTION)
            }
            (SettingKey::Weights, SettingValue::Weights(weights)) => are_weights(weights),
            (
                SettingKey::ReverseDefault | SettingKey::AutoHideWindowControls,
                SettingValue::Flag(_),
            ) => true,
            (SettingKey::Theme, SettingValue::Theme(_)) => true,
            (SettingKey::InterfaceStyle, SettingValue::InterfaceStyle(_)) => true,
            (SettingKey::PreviewFontSize, SettingValue::Number(n)) => {
                in_range(*n, MIN_PREVIEW_FONT_SIZE, MAX_PREVIEW_FONT_SIZE)
            }
            _ => false,
        };
        if accepted {
            Ok(())
        } else {
            Err(SettingError {
                key: self.as_str(),
                value: value.text(),
            })
        }
    }

    /// Store this key's value into `settings`. The caller has already validated the pair.
    pub(crate) fn assign(self, settings: &mut Settings, value: SettingValue) {
        match (self, value) {
            (SettingKey::NewPerDay, SettingValue::Number(n)) => settings.new_per_day = n,
            (SettingKey::LearningStepMinutes, SettingValue::Number(n)) => {
                settings.learning_step_minutes = n;
            }
            (SettingKey::MaxIntervalDays, SettingValue::Number(n)) => {
                settings.max_interval_days = n
            }
            (SettingKey::Scheduler, SettingValue::Scheduler(kind)) => settings.scheduler = kind,
            (SettingKey::Retention, SettingValue::Number(n)) => settings.retention = n,
            (SettingKey::Weights, SettingValue::Weights(weights)) => settings.weights = weights,
            (SettingKey::ReverseDefault, SettingValue::Flag(on)) => settings.reverse_default = on,
            (SettingKey::AutoHideWindowControls, SettingValue::Flag(on)) => {
                settings.auto_hide_window_controls = on
            }
            (SettingKey::Theme, SettingValue::Theme(theme)) => settings.theme = theme,
            (SettingKey::InterfaceStyle, SettingValue::InterfaceStyle(style)) => {
                settings.interface_style = style
            }
            (SettingKey::PreviewFontSize, SettingValue::Number(n)) => {
                settings.preview_font_size = n
            }
            _ => {}
        }
    }
}

impl SettingValue {
    /// The text the settings row holds. It is what [`SettingKey::parse_value`] accepts.
    pub fn text(&self) -> String {
        match self {
            SettingValue::Number(n) => n.to_string(),
            SettingValue::Flag(on) => if *on { "1" } else { "0" }.to_string(),
            SettingValue::Scheduler(kind) => kind.as_str().to_string(),
            SettingValue::Weights(weights) => weight_text(weights),
            SettingValue::Theme(theme) => theme.as_str().to_string(),
            SettingValue::InterfaceStyle(style) => style.as_str().to_string(),
        }
    }
}

fn in_range(value: u32, min: u32, max: u32) -> bool {
    (min..=max).contains(&value)
}
