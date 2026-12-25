//! peekapaw's own cats, and the coding agents they react to.

/// What a coding agent's notice looks like.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SettingsNoticeDesign {
    #[default]
    Bubble,
    Pill,
    Note,
    Paws,
}

/// What stands beside the keyboard while coding agents work.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SettingsWorkDisplay {
    #[default]
    Mice,
    Paper,
    Yarn,
    None,
}

/// The habits of the layered cats and the icon that shows them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SettingsCat {
    pub batting: bool,
    /// Whether the cat has a mouse beside its keyboard.
    pub desk_mouse: bool,
    /// The size of a coding agent's notice, whatever the size of the cat.
    pub notice_scale_percent: u16,
    pub notice_design: SettingsNoticeDesign,
    pub work_display: SettingsWorkDisplay,
    /// The version of the agent hooks whose update the user put off, or `0`.
    pub declined_hooks_version: u32,
    /// Minutes without input until the cat falls asleep, or `None` for never.
    pub sleep_after_minutes: Option<u16>,
    pub icon_forehead_spot: bool,
}

impl Default for SettingsCat {
    fn default() -> Self {
        Self {
            batting: true,
            desk_mouse: true,
            notice_scale_percent: 100,
            notice_design: SettingsNoticeDesign::default(),
            work_display: SettingsWorkDisplay::default(),
            declined_hooks_version: 0,
            sleep_after_minutes: Some(1),
            icon_forehead_spot: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingsCodingAgent {
    Claude,
    Codex,
}

impl SettingsCodingAgent {
    pub const ALL: [Self; 2] = [Self::Claude, Self::Codex];
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingsCodingAgentState {
    Connected,
    NotConnected,
    /// Connected by an earlier version, only in part, or by an app that is gone.
    Outdated,
    /// Connected to another copy of the app.
    Elsewhere,
    /// The agent has never run here, so it has no configuration to change.
    NotFound,
    /// The configuration exists and cannot be read.
    Unreadable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettingsCodingAgentStatus {
    pub agent: SettingsCodingAgent,
    pub state: SettingsCodingAgentState,
    /// The one file connecting or disconnecting changes, as shown to the user.
    pub config_file: String,
}
