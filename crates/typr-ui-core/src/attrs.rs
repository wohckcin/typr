//! What a primitive asks the toolkit to show about a part: its role and accessibility state, and
//! how its keystrokes are bound. typr-ui maps these onto the toolkit's own setters.

use crate::TreeCheckedState;

/// A part's accessibility role, mapped one-to-one onto the toolkit's roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Tree,
    TreeItem,
    Group,
    TabPanel,
    Tab,
    TabList,
    Switch,
    Checkbox,
    Button,
    TextField,
}

/// A part's role and state. `None` leaves a state unset (an item that cannot expand has no
/// `expanded`); `tab_stop` says whether the part takes keyboard focus itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attrs {
    pub role: Option<Role>,
    pub selected: Option<bool>,
    pub expanded: Option<bool>,
    pub checked: Option<TreeCheckedState>,
    pub pressed: Option<bool>,
    pub disabled: bool,
    /// The item matching the current page (`aria-current="page"`).
    pub current: bool,
    /// Work on the part is still running (`aria-busy`).
    pub busy: bool,
    pub tab_stop: bool,
}

/// How the toolkit binds one keystroke of a primitive's keymap.
pub trait KeyIntent: Copy {
    /// Fires again while the key is held.
    fn repeats(self) -> bool;
    /// Belongs to the focused part, so it wins over the focused control's own press.
    fn focus_key(self) -> bool;

    /// Whether the key applies while a text field is being edited.
    fn while_editing(self) -> bool {
        false
    }
}
