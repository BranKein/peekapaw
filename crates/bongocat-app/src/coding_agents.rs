//! The settings page's side of the coding agent hooks (ADR-0103): reading and
//! changing the agents' own configuration, always on the settings worker.

use bongocat_agent_events::{
    Agent, CommandContext, HOOKS_VERSION, HookStatus, hooks_file, hooks_status, set_hooks,
};
use bongocat_ui_protocol::{
    SettingsCodingAgent, SettingsCodingAgentState, SettingsCodingAgentStatus,
};
use std::{env, path::Path};

const fn agent(agent: SettingsCodingAgent) -> Agent {
    match agent {
        SettingsCodingAgent::Claude => Agent::Claude,
        SettingsCodingAgent::Codex => Agent::Codex,
    }
}

fn with_context<T>(action: impl FnOnce(&CommandContext<'_>) -> T) -> T {
    action(&CommandContext {
        spool: Path::new(""),
        executable: &env::current_exe().unwrap_or_default(),
        env: &|name| env::var_os(name),
    })
}

pub(crate) fn read() -> Vec<SettingsCodingAgentStatus> {
    with_context(|context| {
        SettingsCodingAgent::ALL
            .map(|name| SettingsCodingAgentStatus {
                agent: name,
                state: match hooks_status(agent(name), context) {
                    Ok(HookStatus::Installed) => SettingsCodingAgentState::Connected,
                    Ok(HookStatus::NotInstalled) => SettingsCodingAgentState::NotConnected,
                    Ok(HookStatus::Outdated) => SettingsCodingAgentState::Outdated,
                    Ok(HookStatus::Elsewhere) => SettingsCodingAgentState::Elsewhere,
                    Ok(HookStatus::AgentMissing) => SettingsCodingAgentState::NotFound,
                    Err(_) => SettingsCodingAgentState::Unreadable,
                },
                config_file: hooks_file(agent(name), context)
                    .map(|file| under_home(&file))
                    .unwrap_or_default(),
            })
            .into()
    })
}

/// Whom the app asks about by itself, unless `declined` says later to these hooks.
pub(crate) fn to_update(
    mut agents: Vec<SettingsCodingAgentStatus>,
    declined: u32,
) -> Vec<SettingsCodingAgentStatus> {
    agents.retain(|status| {
        status.state == SettingsCodingAgentState::Outdated && declined < HOOKS_VERSION
    });
    agents
}

pub(crate) fn set_connected(name: SettingsCodingAgent, connected: bool) -> Result<(), String> {
    with_context(|context| set_hooks(agent(name), connected, context)).map(|_| ())
}

/// `~/.claude/settings.json` instead of the whole path, where that is true.
fn under_home(file: &Path) -> String {
    env::home_dir()
        .and_then(|home| file.strip_prefix(home).ok().map(Path::to_path_buf))
        .map_or_else(
            || file.display().to_string(),
            |rest| Path::new("~").join(rest).display().to_string(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_outdated_hooks_nobody_declined_are_offered() {
        use SettingsCodingAgentState as State;
        let offered = |state, declined| {
            let status = SettingsCodingAgentStatus {
                agent: SettingsCodingAgent::Claude,
                state,
                config_file: String::new(),
            };
            !to_update(vec![status], declined).is_empty()
        };
        assert!(offered(State::Outdated, 0));
        assert!(offered(State::Outdated, HOOKS_VERSION - 1), "newer hooks");
        assert!(!offered(State::Outdated, HOOKS_VERSION));
        for state in [
            State::Connected,
            State::NotConnected,
            State::Elsewhere,
            State::NotFound,
            State::Unreadable,
        ] {
            assert!(!offered(state, 0), "{state:?}");
        }
    }
}
