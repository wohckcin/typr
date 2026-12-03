//! UI behaviour with no toolkit in it: the state machines and change protocol the `typr-ui`
//! components drive. Built without features it depends on nothing, so it tests without a window.

pub mod attrs;
pub mod change;
pub mod checkbox;
pub mod command;
pub mod input;
pub mod roving_focus;
pub mod select;
pub mod selection;
pub mod switch;
pub mod tabs;
pub mod text_match;
pub mod toggle;
pub mod tree;
pub mod tree_collection;
pub mod typeahead;

pub use attrs::{Attrs, KeyIntent, Role};
pub use change::{Change, Controllable, Key, Outcome};
pub use checkbox::CheckboxPrimitive;
pub use command::{
    CommandPrimitive, CommandQueryChange, CommandQueryChangeReason, CommandValueChange,
    CommandValueChangeReason,
};
pub use input::{InputIntent, InputPrimitive, InputValueChangeReason, can_clear};
pub use roving_focus::{Move, step};
pub use select::{
    ResolvedValue, SelectPrimitive, SelectQueryChange, SelectQueryChangeReason, SelectValueChange,
    SelectValueChangeReason, resolve_value_state,
};
pub use switch::SwitchPrimitive;
pub use tabs::{
    TabsChange, TabsDirection, TabsOrientation, TabsPrimitive, TabsValueChangeReason,
    direction_between, first_enabled_value,
};
pub use text_match::{Filter, filter, filter_any, fuzzy_score};
pub use toggle::{
    ToggleGroupOrientation, ToggleGroupPrimitive, ToggleGroupValueChangeReason,
    TogglePressedChangeReason, TogglePrimitive, next_group_value, normalize_group_value,
};
pub use tree::{Modifiers, TreeChange, TreeIntent, TreeOptions, TreePrimitive};
pub use tree_collection::{
    TreeActivation, TreeCheckStrategy, TreeCheckedChangeReason, TreeCheckedState, TreeCollection,
    TreeCollectionNode, TreeExpandedChangeReason, TreeMode, TreeNode, TreePosition, TreeRow,
    TreeValueChangeReason, create_tree_collection, toggle_tree_checked, tree_checked_states,
    tree_data_nodes, tree_from_paths, visible_tree_rows,
};
pub use typeahead::Typeahead;
