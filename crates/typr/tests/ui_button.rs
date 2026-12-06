//! The ui button's contract: variants, disabled and focusable-when-disabled states, sync/async
//! actions with error tracking, and pending accessibility announcements.

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, SystemTime};

use nsh_core::Command;
use nsh_core::platform::{Idiom, Os};
use nsh_core::prelude::*;
use nsh_core::time::Clock;
use nsh_engine::{EngineConfig, Root};
use nsh_icon_lucide::Lucide;
use nsh_testing::Headless;
use typr::ui::button::{
    ButtonState, DEFAULT_PENDING_ANNOUNCEMENT, PENDING_ANNOUNCE_DELAY, Variant, button, icon_button,
};
use typr::ui::size::Size;
use typr::ui::surface::dashed_card;

#[derive(Clone, Default)]
struct Gate(Rc<RefCell<GateState>>);

#[derive(Default)]
struct GateState {
    result: Option<Result<(), &'static str>>,
    waker: Option<Waker>,
}

impl Gate {
    fn new() -> Self {
        Self::default()
    }

    fn resolve(&self, result: Result<(), &'static str>) {
        let waker = {
            let mut state = self.0.borrow_mut();
            state.result = Some(result);
            state.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    fn wait(&self) -> GateFuture {
        GateFuture(self.0.clone())
    }
}

struct GateFuture(Rc<RefCell<GateState>>);

impl Future for GateFuture {
    type Output = Result<(), &'static str>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut state = self.0.borrow_mut();
        if let Some(result) = state.result.take() {
            Poll::Ready(result)
        } else {
            state.waker = Some(cx.waker().clone());
            Poll::Pending
        }
    }
}

fn desktop_app<C: nsh_core::element::Component>() -> Headless
where
    C::Props: Default,
{
    let mut config = EngineConfig::new(Root::of::<C>());
    config.environment.os = Os::Web;
    config.environment.idiom = Idiom::Desktop;
    Headless::start(config).unwrap()
}

fn manual_app<C: nsh_core::element::Component>() -> Headless
where
    C::Props: Default,
{
    Headless::start(EngineConfig {
        clock: Clock::manual(SystemTime::UNIX_EPOCH),
        ..EngineConfig::new(Root::of::<C>())
    })
    .unwrap()
}

fn announcements(app: &Headless) -> Vec<String> {
    app.screen()
        .commands()
        .iter()
        .filter_map(|(_, command)| match command {
            Command::Announce(message) => Some(message.clone()),
            _ => None,
        })
        .collect()
}

#[component]
fn Probe() -> impl IntoElement {
    typr::ui::tokens::install();
    let count = signal(0_u32);
    view()
        .flex_row()
        .child(
            button()
                .variant(Variant::Primary)
                .label("Add")
                .on_press(move || count.update(|n| *n += 1)),
        )
        .child(text(move || format!("pressed {}", count.get())))
}

#[test]
fn a_press_on_the_primary_button_runs_its_action() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<Probe>())).unwrap();
    app.wait_for("pressed 0")?;
    app.press("role:button[Add]")?;
    app.wait_for("pressed 1")?;
    Ok(())
}

#[component]
fn DisabledProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let first = signal(0_u32);
    let locked = signal(0_u32);
    let last = signal(0_u32);
    view()
        .gap_2()
        .child(
            button()
                .label("First")
                .on_press(move || first.update(|n| *n += 1)),
        )
        .child(
            button()
                .label("Locked")
                .disabled(true)
                .on_press(move || locked.update(|n| *n += 1)),
        )
        .child(
            button()
                .label("Last")
                .on_press(move || last.update(|n| *n += 1)),
        )
        .child(text(move || {
            format!(
                "first={} locked={} last={}",
                first.get(),
                locked.get(),
                last.get()
            )
        }))
}

#[test]
fn a_disabled_button_refuses_presses_and_leaves_tab_order() -> Result<(), String> {
    let mut app = desktop_app::<DisabledProbe>();
    app.wait_for("first=0 locked=0 last=0")?;
    assert!(!app.screen().enabled("role:button[Locked]")?);
    assert!(app.press("role:button[Locked]").is_err());
    app.press_key("tab")?;
    app.press_key("enter")?;
    app.press_key("tab")?;
    app.press_key("enter")?;
    app.wait_for("first=1 locked=0 last=1")?;
    Ok(())
}

#[component]
fn FocusableDisabledProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let disabled = signal(false);
    let error = signal(None::<SharedString>);
    let should_fail = signal(true);
    let before = signal(0_u32);
    let saves = signal(0_u32);
    let after = signal(0_u32);
    view()
        .gap_2()
        .child(
            button()
                .label("Before")
                .on_press(move || before.update(|n| *n += 1)),
        )
        .child(
            button()
                .test_id("save-btn")
                .accessible("Save")
                .disabled(disabled)
                .focusable_when_disabled(true)
                .error(error)
                .on_press(move || {
                    saves.update(|n| *n += 1);
                    if should_fail.get_untracked() {
                        error.set(Some("Save failed".into()));
                    } else {
                        error.set(None);
                    }
                })
                .render(|state: &ButtonState| {
                    text(format!(
                        "Save disabled={} error={}",
                        state.disabled,
                        state.error.as_deref().unwrap_or("none")
                    ))
                }),
        )
        .child(
            button()
                .label("After")
                .on_press(move || after.update(|n| *n += 1)),
        )
        .child(
            button()
                .label("Disable")
                .on_press(move || disabled.set(true)),
        )
        .child(text(move || {
            format!(
                "before={} saves={} after={}",
                before.get(),
                saves.get(),
                after.get()
            )
        }))
}

#[test]
fn focusable_when_disabled_stays_in_tab_order_refuses_presses_and_keeps_error() -> Result<(), String>
{
    let mut app = desktop_app::<FocusableDisabledProbe>();
    app.wait_for("before=0 saves=0 after=0")?;
    app.wait_for("Save disabled=false error=none")?;

    // Cause an error while enabled, then disable the button.
    app.press("id:save-btn")?;
    app.wait_for("before=0 saves=1 after=0")?;
    app.wait_for("Save disabled=false error=Save failed")?;
    app.press("role:button[Disable]")?;
    app.wait_for("Save disabled=true error=Save failed")?;

    // Tab lands on Before -> Save -> After without skipping Save.
    app.press_key("tab")?;
    app.press_key("enter")?;
    app.wait_for("before=1 saves=1 after=0")?;

    app.press_key("tab")?;
    app.press_key("enter")?;
    app.press("id:save-btn")?;
    app.wait_for("before=1 saves=1 after=0")?;
    app.wait_for("Save disabled=true error=Save failed")?;

    app.press_key("tab")?;
    app.press_key("enter")?;
    app.wait_for("before=1 saves=1 after=1")?;
    Ok(())
}

#[component]
fn SyncErrorProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let fail = signal(true);
    let error = signal(None::<SharedString>);
    let runs = signal(0_u32);
    view()
        .gap_2()
        .child(
            button()
                .test_id("submit-btn")
                .accessible("Submit")
                .error(error)
                .on_press(move || {
                    runs.update(|n| *n += 1);
                    if fail.get_untracked() {
                        error.set(Some("Validation error".into()));
                    } else {
                        error.set(None);
                    }
                })
                .render(|state: &ButtonState| {
                    text(format!(
                        "Submit error={}",
                        state.error.as_deref().unwrap_or("none")
                    ))
                }),
        )
        .child(button().label("Fix").on_press(move || fail.set(false)))
        .child(text(move || format!("runs={}", runs.get())))
}

#[test]
fn a_sync_error_is_recorded_and_cleared_on_the_next_accepted_press() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<SyncErrorProbe>())).unwrap();
    app.wait_for("runs=0")?;
    app.wait_for("Submit error=none")?;
    app.press("id:submit-btn")?;
    app.wait_for("runs=1")?;
    app.wait_for("Submit error=Validation error")?;

    app.press("role:button[Fix]")?;
    app.press("id:submit-btn")?;
    app.wait_for("runs=2")?;
    app.wait_for("Submit error=none")?;
    Ok(())
}

#[component]
fn AsyncProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let pending = signal(false);
    let error = signal(None::<SharedString>);
    let gate = stored(Gate::new());
    let runs = signal(0_u32);
    let after = signal(0_u32);
    view()
        .gap_2()
        .child(
            button()
                .test_id("async-btn")
                .accessible("Run action")
                .pending(pending)
                .error(error)
                .on_press(move || {
                    runs.update(|n| *n += 1);
                    batch(|| {
                        pending.set(true);
                        error.set(None);
                    });
                    let next_gate = Gate::new();
                    gate.replace(next_gate.clone());
                    spawn(async move {
                        let res = next_gate.wait().await;
                        batch(|| {
                            pending.try_set(false);
                            if let Err(err) = res {
                                error.try_set(Some(err.into()));
                            }
                        });
                    });
                })
                .render(|state: &ButtonState| {
                    let label = if state.pending {
                        "Working…"
                    } else if state.error.is_some() {
                        "Retry"
                    } else {
                        "Run"
                    };
                    text(format!(
                        "{label} disabled={} pending={} error={}",
                        state.disabled,
                        state.pending,
                        state.error.as_deref().unwrap_or("none")
                    ))
                }),
        )
        .child(
            button()
                .label("After")
                .on_press(move || after.update(|n| *n += 1)),
        )
        .child(
            button()
                .label("ResolveOk")
                .on_press(move || gate.with(|g| g.resolve(Ok(())))),
        )
        .child(
            button()
                .label("ResolveErr")
                .on_press(move || gate.with(|g| g.resolve(Err("Network down")))),
        )
        .child(text(move || {
            format!("runs={} after={}", runs.get(), after.get())
        }))
}

#[test]
fn an_async_button_tracks_pending_keeps_focus_ignores_represses_and_handles_errors()
-> Result<(), String> {
    let mut app = desktop_app::<AsyncProbe>();
    app.wait_for("runs=0 after=0")?;
    app.wait_for("Run disabled=false pending=false error=none")?;

    // Focus with Tab and trigger with Enter.
    app.press_key("tab")?;
    app.press_key("enter")?;
    app.wait_for("runs=1 after=0")?;
    app.wait_for("Working… disabled=false pending=true error=none")?;
    assert!(app.screen().accessibility_state("id:async-btn")?.busy);

    // Focus stays on the pending button and Enter / pointer presses do nothing.
    app.press_key("enter")?;
    app.press("id:async-btn")?;
    app.wait_for("runs=1 after=0")?;

    // Tab advances from the still-focused pending button to After.
    app.press_key("tab")?;
    app.press_key("enter")?;
    app.wait_for("runs=1 after=1")?;

    // Resolve with error -> pending clears, error is set, render sees Retry.
    app.press("role:button[ResolveErr]")?;
    app.wait_for("Retry disabled=false pending=false error=Network down")?;
    assert!(!app.screen().accessibility_state("id:async-btn")?.busy);

    // Next press clears error immediately and settles cleanly on Ok.
    app.press("id:async-btn")?;
    app.wait_for("runs=2 after=1")?;
    app.wait_for("Working… disabled=false pending=true error=none")?;
    app.press("role:button[ResolveOk]")?;
    app.wait_for("Run disabled=false pending=false error=none")?;
    Ok(())
}

#[component]
fn AnnounceDefaultProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let pending = signal(false);
    let gate = stored(Gate::new());
    view()
        .gap_2()
        .child(button().label("Save").pending(pending).on_press(move || {
            pending.set(true);
            let next_gate = Gate::new();
            gate.replace(next_gate.clone());
            spawn(async move {
                assert!(next_gate.wait().await.is_ok());
                pending.try_set(false);
            });
        }))
        .child(
            button()
                .label("Finish")
                .on_press(move || gate.with(|g| g.resolve(Ok(())))),
        )
}

#[test]
fn pending_announcement_fires_after_one_second_and_not_on_settle() -> Result<(), String> {
    let mut app = manual_app::<AnnounceDefaultProbe>();
    app.wait_for("role:button[Save]")?;

    app.press("role:button[Save]")?;
    app.fast_forward(PENDING_ANNOUNCE_DELAY - Duration::from_millis(1))?;
    assert!(announcements(&app).is_empty());

    app.fast_forward(Duration::from_millis(1))?;
    assert_eq!(announcements(&app), vec![DEFAULT_PENDING_ANNOUNCEMENT]);

    app.clear_commands();
    app.press("role:button[Finish]")?;
    app.fast_forward(Duration::from_secs(1))?;
    assert!(announcements(&app).is_empty());
    Ok(())
}

#[test]
fn fast_settling_action_cancels_pending_announcement() -> Result<(), String> {
    let mut app = manual_app::<AnnounceDefaultProbe>();
    app.wait_for("role:button[Save]")?;

    app.press("role:button[Save]")?;
    app.fast_forward(Duration::from_millis(500))?;
    app.press("role:button[Finish]")?;
    app.fast_forward(Duration::from_secs(2))?;
    assert!(announcements(&app).is_empty());
    Ok(())
}

#[component]
fn AnnounceCustomAndEmptyProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let show = signal(true);
    let custom_pending = signal(false);
    let silent_pending = signal(false);
    view()
        .gap_2()
        .child(when(show, move || {
            button()
                .label("Custom")
                .pending(custom_pending)
                .pending_announcement("Saving card")
                .on_press(move || {
                    custom_pending.set(true);
                    spawn(async move {
                        timer(Duration::from_secs(5)).await;
                        custom_pending.try_set(false);
                    });
                })
        }))
        .child(
            button()
                .label("Silent")
                .pending(silent_pending)
                .pending_announcement("")
                .on_press(move || {
                    silent_pending.set(true);
                    spawn(async move {
                        timer(Duration::from_secs(5)).await;
                        silent_pending.try_set(false);
                    });
                }),
        )
        .child(button().label("Hide").on_press(move || show.set(false)))
}

#[test]
fn custom_empty_and_unmounted_pending_announcements() -> Result<(), String> {
    // Custom announcement speaks the configured message.
    let mut app = manual_app::<AnnounceCustomAndEmptyProbe>();
    app.wait_for("role:button[Custom]")?;
    app.press("role:button[Custom]")?;
    app.fast_forward(PENDING_ANNOUNCE_DELAY)?;
    assert_eq!(announcements(&app), vec!["Saving card"]);

    // Empty announcement speaks nothing.
    app.clear_commands();
    app.press("role:button[Silent]")?;
    app.fast_forward(PENDING_ANNOUNCE_DELAY)?;
    assert!(announcements(&app).is_empty());

    // Unmounting before 1s cancels the timer so nothing is announced.
    let mut unmounted = manual_app::<AnnounceCustomAndEmptyProbe>();
    unmounted.wait_for("role:button[Custom]")?;
    unmounted.press("role:button[Custom]")?;
    unmounted.fast_forward(Duration::from_millis(400))?;
    unmounted.press("role:button[Hide]")?;
    unmounted.wait_for_gone("role:button[Custom]", Duration::from_secs(1))?;
    unmounted.fast_forward(Duration::from_secs(2))?;
    assert!(announcements(&unmounted).is_empty());
    Ok(())
}

#[component]
fn InvertedProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let count = signal(0_u32);
    view()
        .flex_row()
        .child(
            button()
                .variant(Variant::Inverted)
                .label("Continue")
                .on_press(move || count.update(|n| *n += 1)),
        )
        .child(text(move || format!("inverted={}", count.get())))
}

#[test]
fn a_press_on_the_inverted_button_runs_its_action() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<InvertedProbe>())).unwrap();
    app.wait_for("inverted=0")?;
    app.press("role:button[Continue]")?;
    app.wait_for("inverted=1")?;
    Ok(())
}

#[component]
fn IconButtonProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let added = signal(0_u32);
    let locked = signal(0_u32);
    let busy_count = signal(0_u32);
    let pending = signal(false);
    view()
        .gap_2()
        .child(
            icon_button()
                .icon(Lucide::Plus)
                .accessible("Add card")
                .variant(Variant::Default)
                .size(Size::Md)
                .on_press(move || added.update(|n| *n += 1)),
        )
        .child(
            icon_button()
                .icon(Lucide::Lock)
                .accessible("Locked action")
                .disabled(true)
                .on_press(move || locked.update(|n| *n += 1)),
        )
        .child(
            icon_button()
                .icon(Lucide::RefreshCw)
                .accessible("Sync now")
                .pending(pending)
                .on_press(move || {
                    busy_count.update(|n| *n += 1);
                    pending.set(true);
                }),
        )
        .child(text(move || {
            format!(
                "added={} locked={} busy={}",
                added.get(),
                locked.get(),
                busy_count.get()
            )
        }))
}

#[test]
fn icon_button_exposes_accessible_label_and_respects_disabled_and_pending() -> Result<(), String> {
    let mut app = desktop_app::<IconButtonProbe>();
    app.wait_for("added=0 locked=0 busy=0")?;

    app.press("role:button[Add card]")?;
    app.wait_for("added=1 locked=0 busy=0")?;

    assert!(!app.screen().enabled("role:button[Locked action]")?);
    assert!(app.press("role:button[Locked action]").is_err());
    app.wait_for("added=1 locked=0 busy=0")?;

    app.press("role:button[Sync now]")?;
    app.wait_for("added=1 locked=0 busy=1")?;
    assert!(
        app.screen()
            .accessibility_state("role:button[Sync now]")?
            .busy
    );
    app.press("role:button[Sync now]")?;
    app.wait_for("added=1 locked=0 busy=1")?;
    Ok(())
}

#[component]
fn DashedCardProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let created = signal(0_u32);
    let locked = signal(0_u32);
    view()
        .gap_2()
        .child(
            dashed_card()
                .label("New card")
                .icon(Some(Lucide::Plus.into()))
                .on_press(move || created.update(|n| *n += 1)),
        )
        .child(
            dashed_card()
                .label("Disabled card")
                .disabled(true)
                .on_press(move || locked.update(|n| *n += 1)),
        )
        .child(text(move || {
            format!("created={} locked={}", created.get(), locked.get())
        }))
}

#[test]
fn dashed_card_exposes_button_role_and_fires_on_press() -> Result<(), String> {
    let mut app = desktop_app::<DashedCardProbe>();
    app.wait_for("created=0 locked=0")?;
    app.press("role:button[New card]")?;
    app.wait_for("created=1 locked=0")?;

    assert!(!app.screen().enabled("role:button[Disabled card]")?);
    assert!(app.press("role:button[Disabled card]").is_err());
    app.wait_for("created=1 locked=0")?;
    Ok(())
}

#[component]
fn IconAnnounceProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let default_pending = signal(false);
    let custom_pending = signal(false);
    let silent_pending = signal(false);
    let gate = stored(Gate::new());
    view()
        .gap_2()
        .child(
            icon_button()
                .icon(Lucide::RefreshCw)
                .accessible("Default sync")
                .pending(default_pending)
                .on_press(move || {
                    default_pending.set(true);
                    let next_gate = Gate::new();
                    gate.replace(next_gate.clone());
                    spawn(async move {
                        assert!(next_gate.wait().await.is_ok());
                        default_pending.try_set(false);
                    });
                }),
        )
        .child(
            icon_button()
                .icon(Lucide::RefreshCw)
                .accessible("Custom sync")
                .pending(custom_pending)
                .pending_announcement("Syncing deck")
                .on_press(move || {
                    custom_pending.set(true);
                    spawn(async move {
                        timer(Duration::from_secs(5)).await;
                        custom_pending.try_set(false);
                    });
                }),
        )
        .child(
            icon_button()
                .icon(Lucide::RefreshCw)
                .accessible("Silent sync")
                .pending(silent_pending)
                .pending_announcement("")
                .on_press(move || {
                    silent_pending.set(true);
                    spawn(async move {
                        timer(Duration::from_secs(5)).await;
                        silent_pending.try_set(false);
                    });
                }),
        )
        .child(
            button()
                .label("FinishIcon")
                .on_press(move || gate.with(|g| g.resolve(Ok(())))),
        )
}

#[test]
fn icon_button_announces_pending_after_one_second_with_custom_and_empty_messages()
-> Result<(), String> {
    let mut app = manual_app::<IconAnnounceProbe>();
    app.wait_for("role:button[Default sync]")?;

    app.press("role:button[Default sync]")?;
    app.fast_forward(PENDING_ANNOUNCE_DELAY - Duration::from_millis(1))?;
    assert!(announcements(&app).is_empty());

    app.fast_forward(Duration::from_millis(1))?;
    assert_eq!(announcements(&app), vec![DEFAULT_PENDING_ANNOUNCEMENT]);

    app.clear_commands();
    app.press("role:button[FinishIcon]")?;
    app.fast_forward(Duration::from_secs(1))?;
    assert!(announcements(&app).is_empty());

    app.press("role:button[Custom sync]")?;
    app.fast_forward(PENDING_ANNOUNCE_DELAY)?;
    assert_eq!(announcements(&app), vec!["Syncing deck"]);

    app.clear_commands();
    app.press("role:button[Silent sync]")?;
    app.fast_forward(PENDING_ANNOUNCE_DELAY)?;
    assert!(announcements(&app).is_empty());
    Ok(())
}

#[component]
fn TileProbe() -> impl IntoElement {
    typr::ui::tokens::install();
    let said = signal(String::from("idle"));
    view().flex_1().child(text(move || said.get())).child(
        typr::ui::button::tile()
            .label("Card")
            .on_press(move || said.set("opened".into()))
            .on_shift_press(move || said.set("toggled".into()))
            .child(text("body")),
    )
}

fn tile_app() -> Result<Headless, String> {
    let mut config = EngineConfig::new(nsh_testing::windowed_root::<TileProbe>());
    config.environment.os = Os::MacOs;
    let mut app = Headless::start(config).unwrap();
    app.first_render()?;
    app.set_viewport(typr::ui::tokens::window_size())?;
    app.wait_for("text:idle")?;
    Ok(app)
}

#[test]
fn a_shift_click_on_a_tile_is_a_shift_press() -> Result<(), String> {
    let mut app = tile_app()?;
    app.hold_keys("shift", true)?;
    app.hover("role:button[Card]")?;
    app.press("role:button[Card]")?;
    app.wait_for("text:toggled")
}

#[test]
fn a_key_press_on_a_tile_after_a_shift_hover_opens_it() -> Result<(), String> {
    let mut app = tile_app()?;
    app.hold_keys("shift", true)?;
    app.hover("role:button[Card]")?;
    app.hold_keys("shift", false)?;
    // The pointer leaves the tile, then the keyboard takes it.
    app.hover("text:idle")?;
    app.press_key("tab")?;
    app.press_key("enter")?;
    app.wait_for("text:opened")
}
