//! What stands on the screen, one row for each control, as UI Automation tells it.

use serde::{Deserialize, Serialize};

/// left, top, width, height in physical pixels
pub type Rect = [i32; 4];

// The kinds of controls, by the numbers of UI Automation.
pub const BUTTON: i32 = 50000;
pub const CHECK: i32 = 50002;
pub const COMBO: i32 = 50003;
pub const EDIT: i32 = 50004;
pub const LINK: i32 = 50005;
pub const IMAGE: i32 = 50006;
pub const ROW: i32 = 50007;
pub const LIST: i32 = 50008;
pub const MENU: i32 = 50011;
pub const OPTION: i32 = 50013;
pub const SLIDER: i32 = 50015;
pub const SPIN: i32 = 50016;
pub const TAB: i32 = 50019;
pub const TEXT: i32 = 50020;
pub const TREE: i32 = 50024;
pub const CUSTOM: i32 = 50025;
pub const GROUP: i32 = 50026;
pub const CELL: i32 = 50029;
pub const DOC: i32 = 50030;
pub const SPLIT: i32 = 50031;
pub const HEAD: i32 = 50035;
pub const TABLE: i32 = 50036;

/// What a kind is called where the names come from macOS.
pub fn role(kind: i32) -> Option<&'static str> {
    Some(match kind {
        BUTTON => "AXButton",
        CHECK => "AXCheckBox",
        COMBO => "AXComboBox",
        EDIT => "AXTextField",
        LINK => "AXLink",
        ROW | TREE => "AXRow",
        MENU => "AXMenuItem",
        OPTION => "AXRadioButton",
        SLIDER => "AXSlider",
        SPIN => "AXIncrementor",
        TAB => "AXTab",
        TEXT => "AXStaticText",
        CELL => "AXCell",
        DOC => "AXTextArea",
        SPLIT => "AXMenuButton",
        _ => return None,
    })
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn no(value: &bool) -> bool {
    !value
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn none(value: &usize) -> bool {
    *value == 0
}

/// One control. The first five are always known, the others only where somebody asked for them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Row {
    pub title: String,
    pub kind: i32,
    pub rect: Rect,
    pub enabled: bool,
    pub selected: bool,
    /// What stands in it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "no")]
    pub togglable: bool,
    /// 0 off, 1 on, 2 neither
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toggle: Option<i32>,
    #[serde(skip_serializing_if = "no")]
    pub focused: bool,
    /// 0 closed, 1 open, 2 partly, 3 nothing in it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expanded: Option<i32>,
    #[serde(skip_serializing_if = "no")]
    pub readonly: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub help: String,
    /// Its name in the code of the app.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// A field that only the person fills in, whatever it is called.
    #[serde(skip_serializing_if = "no")]
    pub locked: bool,

    // From here on: what the list for the model adds.
    /// What stands before it, or what it belongs to when there are several of its name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub above: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beside: Option<String>,
    /// The columns of its line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub more: Option<Vec<String>>,
    /// It stands for the whole line that it is in.
    #[serde(skip_serializing_if = "no")]
    pub line: bool,
    /// The first text in it: the name of the person or thing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// It lies in a menu or small window on top.
    #[serde(skip_serializing_if = "no")]
    pub top: bool,
    /// It lies in a small window that floats over the one in front.
    #[serde(skip_serializing_if = "no")]
    pub small: bool,
    /// That window.
    #[serde(skip)]
    pub holder: isize,
    /// So many rows are not in the list.
    #[serde(skip_serializing_if = "none")]
    pub left: usize,
    /// Of a private field: whether something is in it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filled: Option<bool>,
    /// What may be told of a name that holds a secret.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shown: Option<String>,
    /// A password field.
    #[serde(skip_serializing_if = "no")]
    pub sealed: bool,
    /// The last lines of a command line.
    #[serde(skip_serializing_if = "no")]
    pub console: bool,
}

impl Row {
    pub fn value(&self) -> &str {
        self.value.as_deref().unwrap_or("")
    }

    pub fn above(&self) -> &str {
        self.above.as_deref().unwrap_or("")
    }

    pub fn head(&self) -> &str {
        self.head.as_deref().unwrap_or("")
    }

    pub fn is(&self, kinds: &[i32]) -> bool {
        kinds.contains(&self.kind)
    }
}

/// Where the middle of it lies.
pub fn middle(rect: Rect) -> (i32, i32) {
    (
        rect[0] + rect[2].div_euclid(2),
        rect[1] + rect[3].div_euclid(2),
    )
}

/// The middle of `rect` lies in `area`.
pub fn inside(rect: Rect, area: Rect) -> bool {
    let (x, y) = middle(rect);
    area[0] <= x && x < area[0] + area[2] && area[1] <= y && y < area[1] + area[3]
}
