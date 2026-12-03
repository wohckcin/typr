//! UI behaviour with no toolkit in it: the state machines and change protocol the `typr-ui`
//! components drive. Built without features it depends on nothing, so it tests without a window.

pub mod attrs;
pub mod change;
pub mod roving_focus;
pub mod selection;
pub mod tree;
pub mod tree_collection;
pub mod typeahead;

pub use attrs::{Attrs, KeyIntent, Role};
pub use change::{Change, Controllable, Key, Outcome};
pub use roving_focus::{Move, step};
pub use tree::{Modifiers, TreeChange, TreeIntent, TreeOptions, TreePrimitive};
pub use tree_collection::{
    TreeActivation, TreeCheckStrategy, TreeCheckedChangeReason, TreeCheckedState, TreeCollection,
    TreeCollectionNode, TreeExpandedChangeReason, TreeMode, TreeNode, TreePosition, TreeRow,
    TreeValueChangeReason, create_tree_collection, toggle_tree_checked, tree_checked_states,
    tree_data_nodes, tree_from_paths, visible_tree_rows,
};
pub use typeahead::Typeahead;
