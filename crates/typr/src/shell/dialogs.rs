//! The dialogs over the shell: which are open, and what they hold.

use std::rc::Rc;

use nsh_core::prelude::*;
use typr_core::model::{Id, SettingKey};
use typr_core::store::Command;

use crate::keymap::Surface;
use crate::pages::editor::{escape_suppressed_ms, monotonic_ms};
use crate::pages::keymap::{Mode, panel};
use crate::pages::settings::{SettingsContext, TransferAction, Values, settings};
use crate::ui::{
    button::{Variant, action},
    dialog, tokens,
};

use super::{LiveSettings, Shell, deck_name};

/// The shell's overlays: which are open, and when one was last dismissed.
#[derive(Clone, Copy)]
pub(super) struct Overlays {
    pub(super) settings: Signal<bool>,
    pub(super) palette: Signal<bool>,
    pub(super) shortcuts: Signal<bool>,
    pub(super) reset: Signal<bool>,
    pub(super) empty_trash: Signal<bool>,
    /// The editor's own dialog.
    pub(super) editor: Signal<bool>,
    /// When an overlay was last dismissed by Escape or backdrop, on the monotonic clock.
    pub(super) dismissed_ms: Signal<Option<i64>>,
    /// Whether a shell-owned overlay is open; it also suppresses the editor's own Escape and history
    /// handlers.
    pub(super) outer_open: Memo<bool>,
    /// Whether any overlay is open, the editor's own included.
    pub(super) open: Memo<bool>,
    /// The card and prompt whose history `Reset` is asking about.
    pub(super) reset_prompt: Signal<Option<(Id, String)>>,
}

impl Overlays {
    pub(super) fn new() -> Self {
        let settings = signal(false);
        let palette = signal(false);
        let shortcuts = signal(false);
        let reset = signal(false);
        let empty_trash = signal(false);
        let editor = signal(false);
        let dismissed_ms = signal(None);
        let outer_open = computed(move || {
            settings.get() || palette.get() || shortcuts.get() || reset.get() || empty_trash.get()
        });
        let open = computed(move || outer_open.get() || editor.get());
        Self {
            settings,
            palette,
            shortcuts,
            reset,
            empty_trash,
            editor,
            dismissed_ms,
            outer_open,
            open,
            reset_prompt: signal(None),
        }
    }

    /// Whether the keys belong to an overlay: one is open, or the Escape that closed it is still
    /// being heard.
    pub(super) fn is_active(&self) -> bool {
        self.open.get_untracked()
            || escape_suppressed_ms(self.dismissed_ms.get_untracked(), monotonic_ms())
    }

    /// [`Self::is_active`], as the controllers ask it.
    pub(super) fn blocker(self) -> Rc<dyn Fn() -> bool> {
        Rc::new(move || self.is_active())
    }

    pub(super) fn record_dismissal(&self) {
        self.dismissed_ms.set(Some(monotonic_ms()));
    }

    /// Closes `target` for an Escape or a backdrop press.
    pub(super) fn dismiss(self, target: Signal<bool>) -> impl Fn() + Copy + 'static {
        move || {
            target.set(false);
            self.record_dismissal();
        }
    }

    /// Closes `target` once it has done what it was opened for.
    pub(super) fn close(self, target: Signal<bool>) -> impl Fn() + Copy + 'static {
        move || {
            target.set(false);
            self.dismissed_ms.set(None);
        }
    }
}

/// The Settings dialog. `live` holds the settings the shell applies as they change.
pub(super) fn settings_dialog(shell: &Rc<Shell>, live: LiveSettings) -> impl IntoElement + use<> {
    let shell = Rc::clone(shell);
    let overlays = shell.overlays;
    let snapshot = shell.workspace.snapshot;
    let live_decks = shell.listing.live_decks;
    let results = shell.results;
    let on_close = overlays.close(overlays.settings);
    let on_cancel: Rc<dyn Fn()> = Rc::new(overlays.dismiss(overlays.settings));
    dialog::dialog_modal(
        overlays.settings,
        tokens::settings_modal_width(),
        tokens::settings_modal_min_height(),
        overlays.dismiss(overlays.settings),
        move || {
            let current_settings = snapshot.with_untracked(|s| s.settings.clone());
            let mut values = Values::from_settings(&current_settings);
            values.theme = live.theme;
            values.interface_style = live.interface_style;
            values.auto_hide_window_controls = live.auto_hide_window_controls;
            let mut ctx = SettingsContext::new(shell.library.clone());
            ctx.decks.set(live_decks.get_untracked());
            let ctx_decks = ctx.decks;
            effect(move || {
                let next = live_decks.get();
                if ctx_decks.with_untracked(|current| *current != next) {
                    ctx_decks.set(next);
                }
            });
            ctx.stopped = shell.stopped;
            ctx.slow = shell.slow;
            ctx.on_cancel = Some(Rc::clone(&on_cancel));
            let bridge_setting = shell.bridge.clone();
            let bridge_transfer = shell.bridge.clone();
            let attachments = shell.library.attachments.clone();
            settings(
                values,
                ctx,
                move |key, value| {
                    // `bind_theme` and `bind_interface_style` persist and apply those keys.
                    if !matches!(key, SettingKey::Theme | SettingKey::InterfaceStyle) {
                        bridge_setting.apply(Command::SetSetting { key, value });
                    }
                },
                move |action| match action {
                    TransferAction::ImportArchive => {
                        bridge_transfer.spawn_import(attachments.clone(), results)
                    }
                    TransferAction::ExportLibrary => bridge_transfer.spawn_export(results),
                    TransferAction::ImportCsv(deck) => {
                        bridge_transfer.spawn_deck_import(deck, false, results)
                    }
                    TransferAction::ExportCsv(deck) => {
                        let name = deck_name(&snapshot, deck);
                        bridge_transfer.spawn_deck_export(deck, name, false, results);
                    }
                    TransferAction::ImportMarkdown(deck) => {
                        bridge_transfer.spawn_deck_import(deck, true, results)
                    }
                    TransferAction::ExportMarkdown(deck) => {
                        let name = deck_name(&snapshot, deck);
                        bridge_transfer.spawn_deck_export(deck, name, true, results);
                    }
                },
                on_close,
            )
        },
    )
}

/// Asks before a prompt's history is reset.
pub(super) fn reset_dialog(shell: &Shell) -> impl IntoElement + use<> {
    let overlays = shell.overlays;
    let results = shell.results;
    let bridge = shell.bridge.clone();
    let close_reset = overlays.close(overlays.reset);
    dialog::dialog_flush_dismissed(
        overlays.reset,
        overlays.dismiss(overlays.reset),
        move || {
            let bridge = bridge.clone();
            let confirm_close = close_reset;
            let cancel_close = close_reset;
            view()
                .child(dialog::confirm_body(
                    text("Reset this card's history?")
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(tokens::foreground),
                ))
                .child(dialog::dialog_footer(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(action(Variant::Default, "Cancel", cancel_close))
                                .child(dialog::cancel_keycap()),
                        )
                        .child(action(Variant::Danger, "Reset", move || {
                            confirm_close();
                            let Some((card, key)) = overlays.reset_prompt.get_untracked() else {
                                return;
                            };
                            let command = Command::ResetHistory { card, key };
                            bridge.submit(
                                command,
                                true,
                                Some(Box::new(move |result| {
                                    if result.is_err() {
                                        results.push("The history was not reset.".into());
                                    }
                                })),
                            );
                        })),
                ))
        },
    )
}

/// The keyboard shortcuts.
pub(super) fn shortcuts_dialog(overlays: Overlays) -> impl IntoElement + use<> {
    let dismiss = overlays.close(overlays.shortcuts);
    let cancel = overlays.dismiss(overlays.shortcuts);
    dialog::dialog_dismissed(overlays.shortcuts, cancel, move || {
        panel(
            Surface::Library,
            Mode::Panel,
            move |_: &SharedString| dismiss(),
            cancel,
        )
    })
}
