//! The ui tree contract: data and `paths` modes, expand/collapse reasons and controlled
//! rejection, `None`/`Single`/`Multiple` selection modes, `Manual` vs `Automatic` activation,
//! WAI-ARIA keyboard navigation, typeahead and focus recovery, tri-state checkboxes across all
//! strategies, `current`/`pending`/`loading`/`render_item`, imperative `TreeApi`, and composable
//! `TreeItem`/`TreeGroup`/`TreeItemLabel`/`TreeItemIndicator`/`TreeItemCheckbox` with
//! `keep_mounted`.

use std::time::Duration;

use nsh_core::platform::Os;
use nsh_core::prelude::*;
use nsh_core::{AccessibilityCurrent, Checked};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use typr_ui::{
    button::button,
    input::input,
    tree::{
        Tree, TreeAction, TreeActivation, TreeApi, TreeCheckStrategy, TreeCheckedChange,
        TreeCheckedChangeReason, TreeCheckedState, TreeExpandedChange, TreeExpandedChangeReason,
        TreeHighlight, TreeItemData, TreeItemState, TreeMode, TreeValueChange,
        TreeValueChangeReason, tree, tree_group, tree_item, tree_item_checkbox,
        tree_item_indicator, tree_item_label,
    },
};

fn start<C: Component<Props = ()>>() -> Headless {
    let mut config = EngineConfig {
        viewport: Size::new(px(520.0), px(680.0)),
        ..EngineConfig::new(nsh_testing::windowed_root::<C>())
    };
    config.environment.os = Os::MacOs;
    let mut app = Headless::start(config).unwrap();
    app.first_render().unwrap();
    app
}

fn expand_reason_name(reason: TreeExpandedChangeReason) -> &'static str {
    match reason {
        TreeExpandedChangeReason::ItemPress => "item-press",
        TreeExpandedChangeReason::TriggerPress => "trigger-press",
        TreeExpandedChangeReason::ListNavigation => "list-navigation",
        TreeExpandedChangeReason::Imperative => "imperative",
    }
}

fn value_reason_name(reason: TreeValueChangeReason) -> &'static str {
    match reason {
        TreeValueChangeReason::ItemPress => "item-press",
        TreeValueChangeReason::ListNavigation => "list-navigation",
        TreeValueChangeReason::Imperative => "imperative",
    }
}

fn check_reason_name(reason: TreeCheckedChangeReason) -> &'static str {
    match reason {
        TreeCheckedChangeReason::ItemPress => "item-press",
        TreeCheckedChangeReason::Imperative => "imperative",
    }
}

fn sample_items() -> Vec<TreeItemData> {
    vec![
        TreeItemData::new("src", "src")
            .child(TreeItemData::new("src/main.rs", "main.rs"))
            .child(
                TreeItemData::new("src/ui", "ui")
                    .child(TreeItemData::new("src/ui/tree.rs", "tree.rs"))
                    .child(TreeItemData::new("src/ui/button.rs", "button.rs")),
            ),
        TreeItemData::new("docs", "docs")
            .child(TreeItemData::new("docs/guide.md", "guide.md"))
            .child(TreeItemData::new("docs/locked.md", "locked.md").disabled(true)),
        TreeItemData::new("readme", "README.md"),
    ]
}

#[component]
fn PathsAndExpandProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let expand_reason = signal(SharedString::from("none"));
    let selected = signal(SharedString::from("none"));
    let locked_expanded = signal(vec![SharedString::from("src")]);
    let lock_attempts = signal(0_u32);

    view()
        .flex_1()
        .gap_2()
        .p_4()
        .child(text(move || {
            format!(
                "reason={} sel={} locked_attempts={}",
                expand_reason.get(),
                selected.get(),
                lock_attempts.get()
            )
        }))
        .child(
            view().h(px(220.0)).child(
                tree()
                    .accessibility_label(Some("Paths".into()))
                    .paths(vec![
                        "README.md".into(),
                        "src/app.rs".into(),
                        "empty/".into(),
                    ])
                    .expand_on_press(false)
                    .on_value_change(move |ev: &TreeValueChange| {
                        selected.set(ev.value.clone().unwrap_or_else(|| "none".into()));
                    })
                    .on_expanded_change(move |ev: &TreeExpandedChange| {
                        expand_reason.set(expand_reason_name(ev.reason).into());
                    }),
            ),
        )
        .child(
            view().h(px(180.0)).child(
                tree()
                    .accessibility_label(Some("Controlled".into()))
                    .items(vec![
                        TreeItemData::new("ctrl-src", "ctrl-src")
                            .child(TreeItemData::new("ctrl-main", "ctrl-main.rs")),
                    ])
                    .expanded(move || Some(vec!["ctrl-src".into()]))
                    .on_expanded_change(move |_: &TreeExpandedChange| {
                        // Controlled tree refuses expansion change.
                        lock_attempts.update(|n| *n += 1);
                    }),
            ),
        )
}

#[test]
fn paths_order_indicator_toggle_and_controlled_rejection_work() -> Result<(), String> {
    let mut app = start::<PathsAndExpandProbe>();
    app.wait_for("reason=none sel=none locked_attempts=0")?;
    app.wait_for("role:treeitem[empty]")?;
    app.wait_for("role:treeitem[README.md]")?;

    let texts: Vec<String> = app.screen().texts().iter().map(|t| t.to_string()).collect();
    let at = |label: &str| texts.iter().position(|t| t == label).unwrap_or(usize::MAX);
    assert!(at("src") < at("empty"), "folders sorted first: {texts:?}");
    assert!(
        at("empty") < at("README.md"),
        "empty folder before file: {texts:?}"
    );

    // `expand_on_press = false`: pressing row selects it, does NOT expand `src`.
    app.press("id:tree-row:src")?;
    app.wait_for("reason=none sel=src locked_attempts=0")?;
    assert!(!app.screen().shows("app.rs"));

    // Pressing indicator expands with `TriggerPress` without changing selection.
    app.press("id:tree-indicator:src")?;
    app.wait_for("role:treeitem[app.rs]")?;
    app.wait_for("reason=trigger-press sel=src locked_attempts=0")?;

    // Controlled tree refuses collapse when parent ignores `ExpandedChange`.
    app.wait_for("role:treeitem[ctrl-main.rs]")?;
    app.press("id:tree-row:ctrl-src")?;
    app.wait_for("text:/locked_attempts=1/")?;
    assert!(app.screen().shows("ctrl-main.rs"));
    Ok(())
}

#[component]
fn SelectionModesProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let single_val = signal(SharedString::from("none"));
    let single_reason = signal(SharedString::from("none"));
    let auto_val = signal(SharedString::from("none"));
    let multi_vals = signal(Vec::<SharedString>::new());
    let none_actions = signal(0_u32);
    let none_sel = signal(0_u32);
    let highlight = signal(SharedString::from("none"));

    view()
        .flex_1()
        .gap_2()
        .p_4()
        .child(text(move || {
            format!(
                "single={}:{} auto={} multi={:?} none_act={} none_sel={} hi={}",
                single_val.get(),
                single_reason.get(),
                auto_val.get(),
                multi_vals
                    .get()
                    .iter()
                    .map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(","),
                none_actions.get(),
                none_sel.get(),
                highlight.get()
            )
        }))
        .child(
            view().h(px(140.0)).child(
                tree()
                    .accessibility_label(Some("Manual Single".into()))
                    .items(vec![
                        TreeItemData::new("man-src", "man-src")
                            .child(TreeItemData::new("man-main", "man-main.rs")),
                        TreeItemData::new("man-docs", "man-docs"),
                    ])
                    .default_expanded(vec!["man-src".into()])
                    .expand_on_press(false)
                    .activation(TreeActivation::Manual)
                    .on_highlight(move |ev: &TreeHighlight| {
                        highlight.set(format!("{}:{}", ev.value, ev.index).into());
                    })
                    .on_value_change(move |ev: &TreeValueChange| {
                        single_val.set(ev.value.clone().unwrap_or_else(|| "none".into()));
                        single_reason.set(value_reason_name(ev.reason).into());
                    }),
            ),
        )
        .child(
            view().h(px(120.0)).child(
                tree()
                    .accessibility_label(Some("Auto Single".into()))
                    .items(vec![
                        TreeItemData::new("auto-src", "auto-src"),
                        TreeItemData::new("auto-docs", "auto-docs"),
                    ])
                    .activation(TreeActivation::Automatic)
                    .on_value_change(move |ev: &TreeValueChange| {
                        auto_val.set(ev.value.clone().unwrap_or_else(|| "none".into()));
                    }),
            ),
        )
        .child(
            view().h(px(140.0)).child(
                tree()
                    .accessibility_label(Some("Multi Tree".into()))
                    .mode(TreeMode::Multiple)
                    .items(vec![
                        TreeItemData::new("m-a", "m-a"),
                        TreeItemData::new("m-b", "m-b"),
                        TreeItemData::new("m-c", "m-c"),
                    ])
                    .on_value_change(move |ev: &TreeValueChange| {
                        multi_vals.set(ev.values.clone());
                    }),
            ),
        )
        .child(
            view().h(px(100.0)).child(
                tree()
                    .accessibility_label(Some("Action Only".into()))
                    .mode(TreeMode::None)
                    .items(vec![TreeItemData::new("only-act", "Action Item")])
                    .on_value_change(move |_: &TreeValueChange| none_sel.update(|n| *n += 1))
                    .on_action(move |_: &TreeAction| none_actions.update(|n| *n += 1)),
            ),
        )
}

#[test]
fn selection_modes_manual_automatic_multiple_and_none_work() -> Result<(), String> {
    let mut app = start::<SelectionModesProbe>();
    app.wait_for("role:treeitem[Action Item]")?;

    // Mode::None activates without selecting.
    app.press("role:treeitem[Action Item]")?;
    app.wait_for("text:/none_act=1/")?;
    assert!(
        !app.screen()
            .accessibility_state("role:treeitem[Action Item]")?
            .selected
    );
    app.wait_for("text:/none_sel=0/")?;

    // Manual Single: pressing `man-src` selects it (`ItemPress`) and focuses the tree.
    app.press("id:tree-row:man-src")?;
    app.wait_for("text:/single=man-src:item-press/")?;

    // Arrow down in Manual mode moves highlight WITHOUT selecting.
    app.press_key("down")?;
    app.wait_for("text:/hi=man-main:1/")?;
    app.wait_for("text:/single=man-src:item-press/")?;

    // Space selects the highlighted item in Manual mode.
    app.press_key("space")?;
    app.wait_for("text:/single=man-main:item-press/")?;

    // Automatic Single: pressing `auto-src`, then ArrowDown immediately selects `auto-docs`.
    app.press("id:tree-row:auto-src")?;
    app.wait_for("text:/auto=auto-src/")?;
    app.press_key("down")?;
    app.wait_for("text:/auto=auto-docs/")?;

    // Multiple mode: pressing items toggles them; `mod+a` selects/clears all enabled visible items.
    app.press("id:tree-row:m-a")?;
    app.press("id:tree-row:m-c")?;
    app.wait_for("text:/multi=\"m-a,m-c\"/")?;

    app.press_key("mod+a")?;
    app.wait_for("text:/multi=\"m-a,m-b,m-c\"/")?;
    app.press_key("mod+a")?;
    app.wait_for("text:/multi=\"\"/")?;

    Ok(())
}

#[component]
fn KeyboardNavigationProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let api_ref: ComponentRef<Tree> = component_ref();
    let expanded = signal(Vec::<SharedString>::new());
    let highlight = signal(SharedString::from("none"));
    let selected = signal(SharedString::from("none"));
    let actions = signal(0_u32);
    let focusable_disabled = signal(true);

    view()
        .flex_1()
        .gap_2()
        .p_4()
        .child(text(move || {
            format!(
                "exp={} hi={} sel={} act={} fdis={}",
                expanded
                    .get()
                    .iter()
                    .map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(","),
                highlight.get(),
                selected.get(),
                actions.get(),
                focusable_disabled.get()
            )
        }))
        .child(
            view().flex_row().gap_2().child(
                button()
                    .label("SkipDisabled")
                    .on_press(move || focusable_disabled.set(false)),
            ),
        )
        .child(
            view().h(px(280.0)).child(
                tree()
                    .component_ref(&api_ref)
                    .accessibility_label(Some("Nav Tree".into()))
                    .items(vec![
                        TreeItemData::new("src", "src")
                            .child(TreeItemData::new("src/a.rs", "alpha.rs"))
                            .child(
                                TreeItemData::new("src/ui", "ui")
                                    .child(TreeItemData::new("src/ui/leaf.rs", "leaf.rs")),
                            ),
                        TreeItemData::new("docs", "docs")
                            .child(TreeItemData::new("docs/g.md", "guide.md")),
                        TreeItemData::new("disabled-item", "Blocked").disabled(true),
                        TreeItemData::new("zebra", "Zebra"),
                    ])
                    .activation(TreeActivation::Automatic)
                    .focusable_when_disabled(move || focusable_disabled.get())
                    .on_expanded_change(move |ev: &TreeExpandedChange| {
                        expanded.set(ev.expanded.clone());
                    })
                    .on_highlight(move |ev: &TreeHighlight| {
                        highlight.set(ev.value.clone());
                    })
                    .on_value_change(move |ev: &TreeValueChange| {
                        selected.set(ev.value.clone().unwrap_or_else(|| "none".into()));
                    })
                    .on_action(move |_: &TreeAction| actions.update(|n| *n += 1)),
            ),
        )
        .child(button().label("FocusTree").on_press(move || {
            if let Some(a) = api_ref.api::<TreeApi>() {
                a.focus(Some("src".into()));
            }
        }))
}

#[test]
fn keyboard_navigation_deep_expand_star_typeahead_and_recovery_work() -> Result<(), String> {
    let mut app = start::<KeyboardNavigationProbe>();
    app.press("role:button[FocusTree]")?;
    app.wait_for("text:/hi=none sel=none act=0/")?;

    // ArrowUp at top does NOT wrap.
    app.press_key("up")?;
    app.wait_for("text:/sel=none/")?;

    // ArrowRight expands `src`; second ArrowRight steps into first child `src/a.rs`.
    app.press_key("right")?;
    app.wait_for("text:/exp=src /")?;
    app.press_key("right")?;
    app.wait_for("text:/hi=src\\/a\\.rs sel=src\\/a\\.rs/")?;

    // Typeahead `'z'` jumps to `Zebra`; End/Home work; ArrowDown at bottom does NOT wrap.
    app.press_key("z")?;
    app.wait_for("text:/hi=zebra sel=zebra/")?;
    app.press_key("down")?;
    app.wait_for("text:/sel=zebra/")?;
    app.press_key("home")?;
    app.wait_for("text:/hi=src sel=src/")?;

    // Alt+Right expands `src` and nested `src/ui`.
    app.press_key("alt+right")?;
    app.wait_for("role:treeitem[leaf.rs]")?;

    // Arrow down to `leaf.rs`, then Left moves to parent `src/ui`, then Alt+Left collapses deep.
    app.press_key("down")?;
    app.press_key("down")?;
    app.press_key("down")?;
    app.wait_for("text:/sel=src\\/ui\\/leaf\\.rs/")?;
    app.press_key("left")?;
    app.wait_for("text:/sel=src\\/ui /")?;
    app.press_key("alt+left")?;
    app.wait_for_gone("leaf.rs", Duration::from_secs(2))?;

    // Move up to `src` then Left collapses `src`; `shift+8` (`*`) expands all top-level branches.
    app.press_key("left")?;
    app.wait_for("text:/sel=src /")?;
    app.press_key("shift+8")?;
    app.wait_for("role:treeitem[guide.md]")?;

    // Focusable disabled: End -> Zebra, Up -> disabled-item (highlighted, NOT selected).
    app.press_key("end")?;
    app.wait_for("text:/sel=zebra/")?;
    app.press_key("up")?;
    app.wait_for("text:/hi=disabled-item/")?;
    app.wait_for("text:/sel=zebra/")?;

    // Flip `focusable_when_disabled = false`: disabled item is skipped cleanly.
    app.press("role:button[SkipDisabled]")?;
    app.press("role:button[FocusTree]")?;
    app.press_key("end")?;
    app.wait_for("text:/hi=zebra/")?;
    app.press_key("up")?;
    app.wait_for("text:/hi=docs\\/g\\.md/")?;

    Ok(())
}

#[component]
fn CheckboxProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let checked = signal(Vec::<SharedString>::new());
    let reason = signal(SharedString::from("none"));
    let selected = signal(SharedString::from("none"));

    view()
        .flex_1()
        .gap_2()
        .p_4()
        .child(text(move || {
            format!(
                "checked={} reason={} sel={}",
                checked
                    .get()
                    .iter()
                    .map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(","),
                reason.get(),
                selected.get()
            )
        }))
        .child(
            view().h(px(260.0)).child(
                tree()
                    .items(sample_items())
                    .default_expanded(vec!["src".into(), "src/ui".into()])
                    .checkable(true)
                    .check_strategy(TreeCheckStrategy::Trunk)
                    .on_value_change(move |ev: &TreeValueChange| {
                        selected.set(ev.value.clone().unwrap_or_else(|| "none".into()));
                    })
                    .on_checked_change(move |ev: &TreeCheckedChange| {
                        checked.set(ev.checked.clone());
                        reason.set(check_reason_name(ev.reason).into());
                    }),
            ),
        )
}

#[test]
fn tri_state_checkboxes_cascade_indeterminate_and_stay_separate_from_selection()
-> Result<(), String> {
    let mut app = start::<CheckboxProbe>();
    app.wait_for("role:treeitem[tree.rs]")?;

    // Check `tree.rs` via checkbox: leaves `src` and `src/ui` indeterminate without selecting.
    app.press("id:tree-checkbox:src/ui/tree.rs")?;
    app.wait_for("checked=src/ui/tree.rs reason=item-press sel=none")?;
    assert_eq!(
        app.screen()
            .accessibility_state("id:tree-row:src/ui")?
            .checked,
        Some(Checked::Mixed)
    );
    assert_eq!(
        app.screen().accessibility_state("id:tree-row:src")?.checked,
        Some(Checked::Mixed)
    );

    // Check sibling `button.rs`: `src/ui` becomes Trunk representative, `src` remains mixed.
    app.press("id:tree-checkbox:src/ui/button.rs")?;
    app.wait_for("checked=src/ui reason=item-press sel=none")?;
    assert_eq!(
        app.screen()
            .accessibility_state("id:tree-row:src/ui")?
            .checked,
        Some(Checked::True)
    );
    assert_eq!(
        app.screen().accessibility_state("id:tree-row:src")?.checked,
        Some(Checked::Mixed)
    );

    // Move to `main.rs` via keyboard and press Space -> completes `src` under `Trunk` strategy!
    app.press_key("home")?;
    app.press_key("down")?;
    app.press_key("space")?;
    app.wait_for("checked=src reason=item-press sel=none")?;
    assert_eq!(
        app.screen().accessibility_state("id:tree-row:src")?.checked,
        Some(Checked::True)
    );

    Ok(())
}

#[component]
fn CurrentPendingAndRenderProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let current = signal(Some(SharedString::from("src/ui/tree.rs")));
    let actions = signal(0_u32);

    view()
        .flex_1()
        .gap_2()
        .p_4()
        .child(text(move || format!("actions={}", actions.get())))
        .child(
            button()
                .label("SwitchCurrent")
                .on_press(move || current.set(Some("docs/guide.md".into()))),
        )
        .child(
            view().h(px(260.0)).child(
                tree()
                    .items(sample_items())
                    .current(move || current.get())
                    .pending(vec!["readme".into()])
                    .loading(vec!["docs".into()])
                    .render_item(|state: &TreeItemState| {
                        text(format!(
                            "custom:{}:lvl={}:cur={}:busy={}",
                            state.value,
                            state.level,
                            state.current,
                            state.loading || state.pending
                        ))
                    })
                    .on_action(move |_: &TreeAction| actions.update(|n| *n += 1)),
            ),
        )
}

#[test]
fn current_pending_loading_and_custom_render_item_work() -> Result<(), String> {
    let mut app = start::<CurrentPendingAndRenderProbe>();
    // `current` auto-expands `src` and `src/ui` on mount and marks `aria-current="page"`.
    app.wait_for("text:custom:src/ui/tree.rs:lvl=3:cur=true:busy=false")?;
    assert_eq!(
        app.screen()
            .accessibility_state("id:tree-row:src/ui/tree.rs")?
            .current,
        Some(AccessibilityCurrent::Page)
    );

    // `pending` sets `busy = true` and suppresses `on_action`.
    assert!(app.screen().accessibility_state("id:tree-row:readme")?.busy);
    assert!(app.screen().accessibility_state("id:tree-row:docs")?.busy);
    app.press("id:tree-row:readme")?;
    app.wait_for("actions=0")?;

    // Changing `current` auto-expands `docs`.
    app.press("role:button[SwitchCurrent]")?;
    app.wait_for("text:custom:docs/guide.md:lvl=2:cur=true:busy=false")?;

    Ok(())
}

#[component]
fn ControllerProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let api_ref: ComponentRef<Tree> = component_ref();
    let status = signal(SharedString::from("init"));
    let highlight = signal(SharedString::from("none"));

    view()
        .flex_1()
        .gap_2()
        .p_4()
        .child(text(move || {
            format!("status={} hi={}", status.get(), highlight.get())
        }))
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_1()
                .child(button().label("ExpandAll").on_press(move || {
                    if let Some(a) = api_ref.api::<TreeApi>() {
                        let changed = a.expand_all();
                        status.set(format!("exp_all={changed}:{}", a.expanded().len()).into());
                    }
                }))
                .child(button().label("CollapseAll").on_press(move || {
                    if let Some(a) = api_ref.api::<TreeApi>() {
                        let changed = a.collapse_all();
                        status.set(format!("col_all={changed}:{}", a.expanded().len()).into());
                    }
                }))
                .child(button().label("RevealTree").on_press(move || {
                    if let Some(a) = api_ref.api::<TreeApi>() {
                        a.reveal("src/ui/tree.rs".into());
                        let open = a.is_expanded("src".into()) && a.is_expanded("src/ui".into());
                        status.set(format!("revealed={open}").into());
                    }
                }))
                .child(button().label("ImperativeOps").on_press(move || {
                    if let Some(a) = api_ref.api::<TreeApi>() {
                        a.set_values(vec!["src".into(), "readme".into()]);
                        a.set_checked(vec!["src/main.rs".into()]);
                        let checked_src = match a.checked_state("src".into()) {
                            TreeCheckedState::Indeterminate => "mixed",
                            TreeCheckedState::Checked => "true",
                            TreeCheckedState::Unchecked => "false",
                        };
                        status.set(
                            format!(
                                "vals={}:chk={}:{}",
                                a.values().join("+"),
                                a.checked().join("+"),
                                checked_src
                            )
                            .into(),
                        );
                    }
                })),
        )
        .child(
            view().h(px(260.0)).child(
                tree()
                    .component_ref(&api_ref)
                    .mode(TreeMode::Multiple)
                    .checkable(true)
                    .items(sample_items())
                    .on_highlight(move |ev: &TreeHighlight| highlight.set(ev.value.clone())),
            ),
        )
}

#[test]
fn imperative_tree_api_drives_expansion_selection_checks_and_reveal() -> Result<(), String> {
    let mut app = start::<ControllerProbe>();
    app.wait_for("status=init hi=none")?;

    app.press("role:button[ExpandAll]")?;
    app.wait_for("text:/status=exp_all=true:3/")?;
    app.wait_for("id:tree-row:src/ui/tree.rs")?;

    app.press("role:button[CollapseAll]")?;
    app.wait_for("text:/status=col_all=true:0/")?;
    app.wait_for_gone("id:tree-row:src/ui/tree.rs", Duration::from_secs(2))?;

    app.press("role:button[RevealTree]")?;
    app.wait_for("status=revealed=true hi=src/ui/tree.rs")?;
    app.wait_for("id:tree-row:src/ui/tree.rs")?;

    app.press("role:button[ImperativeOps]")?;
    app.wait_for("text:/status=vals=src\\+readme:chk=src\\/main\\.rs:mixed/")?;

    Ok(())
}

#[component]
fn ControlledRevealProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let api_ref: ComponentRef<Tree> = component_ref();
    let expanded = signal(Vec::<SharedString>::new());
    let highlight = signal(SharedString::from("none"));

    view()
        .flex_1()
        .gap_2()
        .p_4()
        .child(text(move || format!("hi={}", highlight.get())))
        .child(button().label("RevealLeaf").on_press(move || {
            if let Some(a) = api_ref.api::<TreeApi>() {
                a.reveal("src/ui/tree.rs".into());
            }
        }))
        .child(
            view().h(px(260.0)).child(
                tree()
                    .component_ref(&api_ref)
                    .items(sample_items())
                    .expanded(move || Some(expanded.get()))
                    .on_expanded_change(move |ev: &TreeExpandedChange| {
                        expanded.set(ev.expanded.clone());
                    })
                    .on_highlight(move |ev: &TreeHighlight| highlight.set(ev.value.clone())),
            ),
        )
}

#[test]
fn reveal_highlights_through_a_controlled_expanded_prop() -> Result<(), String> {
    let mut app = start::<ControlledRevealProbe>();
    app.wait_for("hi=none")?;
    app.press("role:button[RevealLeaf]")?;
    app.wait_for("id:tree-row:src/ui/tree.rs")?;
    app.wait_for("hi=src/ui/tree.rs")?;
    Ok(())
}

#[component]
fn ComposedCounter() -> impl IntoElement {
    let count = signal(0_u32);
    view().flex_row().gap_2().child(
        button()
            .label(move || format!("MountedCount:{}", count.get()))
            .on_press(move || count.update(|n| *n += 1)),
    )
}

#[component]
fn ComposedProbe() -> impl IntoElement {
    typr_ui::tokens::install();
    let expanded = signal(Vec::<SharedString>::new());
    let checked = signal(Vec::<SharedString>::new());

    view()
        .flex_1()
        .gap_2()
        .p_4()
        .child(text(move || {
            format!(
                "exp={} chk={}",
                expanded
                    .get()
                    .iter()
                    .map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(","),
                checked
                    .get()
                    .iter()
                    .map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            )
        }))
        .child(
            view().h(px(300.0)).child(
                tree()
                    .accessibility_label(Some("Composed".into()))
                    .checkable(true)
                    .default_expanded(vec!["folder".into()])
                    .on_expanded_change(move |ev: &TreeExpandedChange| {
                        expanded.set(ev.expanded.clone());
                    })
                    .on_checked_change(move |ev: &TreeCheckedChange| {
                        checked.set(ev.checked.clone());
                    })
                    .child(
                        tree_item()
                            .value("folder")
                            .label("Folder")
                            .child(tree_item_indicator())
                            .child(tree_item_checkbox())
                            .child(tree_item_label())
                            .child(
                                tree_group().keep_mounted(Some(true)).child(
                                    tree_item()
                                        .value("child")
                                        .label("Child")
                                        .child(tree_item_checkbox())
                                        .child(tree_item_label())
                                        .child(composed_counter()),
                                ),
                            ),
                    )
                    .child(
                        tree_item()
                            .value("leaf")
                            .label("Leaf")
                            .child(tree_item_checkbox())
                            .child(tree_item_label())
                            .child(input().placeholder("KeepFocus")),
                    ),
            ),
        )
}

#[test]
fn composable_tree_parts_and_keep_mounted_preserve_child_state() -> Result<(), String> {
    let mut app = start::<ComposedProbe>();
    app.wait_for("role:button[MountedCount:0]")?;
    app.press("role:button[MountedCount:0]")?;
    app.wait_for("role:button[MountedCount:1]")?;

    // Check `child` via composed `TreeItemCheckbox`.
    app.press("id:tree-checkbox:child")?;
    app.wait_for("text:/chk=child/")?;

    // Collapse `folder` via indicator -> hides child visually, keeps state when re-expanded!
    app.press("id:tree-indicator:folder")?;
    app.wait_for("text:/exp= chk=child/")?;
    app.wait_for_gone("role:button[MountedCount:1]", Duration::from_secs(2))?;

    app.press("id:tree-indicator:folder")?;
    app.wait_for("role:button[MountedCount:1]")?;

    Ok(())
}
