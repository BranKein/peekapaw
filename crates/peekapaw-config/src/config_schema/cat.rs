//! How peekapaw's own cats behave, and the icon that shows them.

use super::*;

/// What a coding agent's notice looks like.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "schema-generation"), derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum NoticeDesign {
    #[default]
    Bubble,
    Pill,
    Note,
    Paws,
}

/// What stands beside the keyboard while coding agents work.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "schema-generation"), derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum WorkDisplay {
    #[default]
    Mice,
    Paper,
    Yarn,
    None,
}

/// Settings of the layered cats. A Live2D model ignores them.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "schema-generation"), derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CatConfig {
    /// Whether the cat reaches out for a pointer that moves close to it.
    pub batting: bool,
    /// Whether a small mouse stands beside the cat's keyboard and the cat uses it.
    #[serde(default = "desk_mouse_by_default")]
    pub desk_mouse: bool,
    /// The size of a coding agent's notice. `100` is its size beside a cat at 100%,
    /// whatever the size of the cat.
    #[serde(default = "notice_scale_by_default")]
    #[cfg_attr(
        any(test, feature = "schema-generation"),
        schemars(range(min = 50, max = 200))
    )]
    pub notice_scale_percent: u16,
    #[serde(default)]
    pub notice_design: NoticeDesign,
    #[serde(default)]
    pub work_display: WorkDisplay,
    /// The version of the coding agent hooks whose update the user put off, or `0`.
    /// They are asked again about a later one.
    #[serde(default)]
    pub declined_hooks_version: u32,
    /// Minutes without input until the cat falls asleep, or `null` for never.
    #[cfg_attr(
        any(test, feature = "schema-generation"),
        schemars(range(min = 1, max = 1440))
    )]
    pub sleep_after_minutes: Option<u16>,
    /// Whether the app icon shows the mark a pressed forehead leaves. It never
    /// changes the cat on the desktop.
    pub icon_forehead_spot: bool,
}

/// For documents written before the field.
const fn desk_mouse_by_default() -> bool {
    true
}

/// For documents written before the field.
const fn notice_scale_by_default() -> u16 {
    100
}

impl Default for CatConfig {
    fn default() -> Self {
        Self {
            batting: true,
            desk_mouse: desk_mouse_by_default(),
            notice_scale_percent: notice_scale_by_default(),
            notice_design: NoticeDesign::default(),
            work_display: WorkDisplay::default(),
            declined_hooks_version: 0,
            sleep_after_minutes: Some(1),
            icon_forehead_spot: true,
        }
    }
}
