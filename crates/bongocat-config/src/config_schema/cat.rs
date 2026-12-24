//! How peekapaw's own cats behave, and the icon that shows them.

use super::*;

/// Settings of the layered cats. A Live2D model ignores them.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(any(test, feature = "schema-generation"), derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct CatConfig {
    /// Whether the cat reaches out for a pointer that moves close to it.
    pub batting: bool,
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

impl Default for CatConfig {
    fn default() -> Self {
        Self {
            batting: true,
            sleep_after_minutes: Some(1),
            icon_forehead_spot: true,
        }
    }
}
