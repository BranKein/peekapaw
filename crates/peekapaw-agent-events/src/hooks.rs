use crate::{Agent, AgentEventKind, CommandContext};
use atomic_write_file::AtomicWriteFile;
use peekapaw_storage::write_private_atomic;
use serde_json::{Map, Value, json};
use std::{
    env, fs, io,
    io::Write,
    path::{Path, PathBuf},
};

const USAGE: &str =
    "usage: agent-hooks <install|uninstall|status> <claude|codex> [--config-dir <directory>]";

pub(crate) struct HookEvent {
    pub agent: Agent,
    pub name: &'static str,
    matcher: Option<&'static str>,
    pub kind: AgentEventKind,
}

/// Raised whenever [`EVENTS`] or the command changes, so an app can tell the hooks an
/// earlier or a later one installed. Hooks without a number are version 1.
pub const HOOKS_VERSION: u32 = 2;

/// One hook per moment, so nothing is announced twice.
///
/// Claude's `Notification` is left out on purpose: `idle_prompt` repeats `Stop`
/// and `permission_prompt` repeats `PermissionRequest`, seconds later. Subagents
/// end with `SubagentStop`, which neither agent reports as `Stop`.
///
/// Neither agent says when the user has answered. `PostToolUse` would, at the price of
/// a process for every tool call, so a session that waits counts as running throughout.
pub(crate) const EVENTS: [HookEvent; 13] = {
    use {
        Agent::{Claude, Codex},
        AgentEventKind::{Failed, Finished, NeedsAttention, Started, Stopped},
    };
    [
        event(Claude, "UserPromptSubmit", None, Started),
        event(Claude, "Stop", None, Finished),
        event(Claude, "StopFailure", None, Failed),
        // Also covers AskUserQuestion and ExitPlanMode.
        event(Claude, "PermissionRequest", None, NeedsAttention),
        event(Claude, "Elicitation", None, NeedsAttention),
        event(Claude, "Interrupt", None, Stopped),
        event(Claude, "SessionEnd", None, Stopped),
        event(Codex, "UserPromptSubmit", None, Started),
        event(Codex, "Stop", None, Finished),
        event(Codex, "PermissionRequest", None, NeedsAttention),
        // Codex asks its questions through this tool and has no event for them.
        event(
            Codex,
            "PreToolUse",
            Some("^request_user_input$"),
            NeedsAttention,
        ),
        event(Codex, "Interrupt", None, Stopped),
        event(Codex, "SessionEnd", None, Stopped),
    ]
};

const fn event(
    agent: Agent,
    name: &'static str,
    matcher: Option<&'static str>,
    kind: AgentEventKind,
) -> HookEvent {
    HookEvent {
        agent,
        name,
        matcher,
        kind,
    }
}

/// Returns the line to print, as an error when the command failed.
pub(crate) fn run(args: &[String], context: &CommandContext<'_>) -> Result<String, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (action, name, directory) = match args[..] {
        [action, name] => (action, name, None),
        [action, name, "--config-dir", directory] => (action, name, Some(directory)),
        _ => return Err(USAGE.to_owned()),
    };
    let agent = Agent::parse(name).ok_or(USAGE)?;
    let directory = match directory {
        Some(directory) => PathBuf::from(directory),
        None => home_directory(agent, context)?,
    };
    let file = config_file(agent, &directory).display().to_string();
    match action {
        "install" => Ok(match (change(agent, &directory, true, context)?, agent) {
            (false, _) => format!("already installed in {file}"),
            (true, Agent::Claude) => format!("installed in {file}"),
            (true, Agent::Codex) => format!(
                "installed in {file}\nCodex skips new hooks until you trust them: start codex, open /hooks and trust the agent-event hooks"
            ),
        }),
        "uninstall" => Ok(if change(agent, &directory, false, context)? {
            format!("removed from {file}")
        } else {
            format!("not installed in {file}")
        }),
        "status" => Ok(match status(agent, &directory, context)? {
            HookStatus::Installed => "installed",
            HookStatus::NotInstalled => "not installed",
            HookStatus::Outdated => "outdated: run install again",
            HookStatus::Elsewhere => "installed by another copy of the app",
            HookStatus::AgentMissing => return Err(missing(agent, &directory)),
        }
        .to_owned()),
        _ => Err(USAGE.to_owned()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookStatus {
    /// Also when a later version of the app installed them: they are not ours to undo.
    Installed,
    NotInstalled,
    /// Of an earlier version, only in part, or for an app that is gone.
    Outdated,
    /// They start another copy of the app, which looks after them itself.
    Elsewhere,
    /// The agent has no configuration directory, so it never ran here.
    AgentMissing,
}

/// The one file [`set_hooks`] changes for `agent`.
pub fn hooks_file(agent: Agent, context: &CommandContext<'_>) -> Option<PathBuf> {
    Some(config_file(agent, &config_directory(agent, context)?))
}

pub fn hooks_status(agent: Agent, context: &CommandContext<'_>) -> Result<HookStatus, String> {
    status(agent, &home_directory(agent, context)?, context)
}

/// Install or remove the hooks and return whether the file had to change.
pub fn set_hooks(
    agent: Agent,
    installed: bool,
    context: &CommandContext<'_>,
) -> Result<bool, String> {
    change(agent, &home_directory(agent, context)?, installed, context)
}

fn change(
    agent: Agent,
    directory: &Path,
    installed: bool,
    context: &CommandContext<'_>,
) -> Result<bool, String> {
    let config = Config::read(agent, directory)?;
    let mut root = config.root.clone();
    if installed {
        let handler = handler(agent, context.executable)?;
        install(&mut root, agent, &handler).map_err(|error| config.refuse(error))?;
    } else {
        uninstall(&mut root, agent);
    }
    config.write(&root)
}

fn status(
    agent: Agent,
    directory: &Path,
    context: &CommandContext<'_>,
) -> Result<HookStatus, String> {
    if !directory.is_dir() {
        return Ok(HookStatus::AgentMissing);
    }
    let config = Config::read(agent, directory)?;
    let mut wanted = config.root.clone();
    let handler = handler(agent, context.executable)?;
    install(&mut wanted, agent, &handler).map_err(|error| config.refuse(error))?;
    let mut without = config.root.clone();
    uninstall(&mut without, agent);
    if wanted == config.root {
        return Ok(HookStatus::Installed);
    }
    if without == config.root {
        return Ok(HookStatus::NotInstalled);
    }
    let installed: Vec<_> = installed_commands(&config.root, agent).collect();
    let version = installed
        .iter()
        .map(|command| command_version(agent, command));
    let other_app = installed
        .iter()
        .filter_map(|command| command_executable(command))
        .any(|path| path != context.executable && path.exists());
    Ok(if version.max() > Some(HOOKS_VERSION) {
        HookStatus::Installed
    } else if other_app {
        HookStatus::Elsewhere
    } else {
        HookStatus::Outdated
    })
}

/// Every command of ours in the file.
fn installed_commands(
    root: &Map<String, Value>,
    agent: Agent,
) -> impl Iterator<Item = &str> + use<'_> {
    root.get("hooks")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(Map::values)
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|group| group["hooks"].as_array())
        .flatten()
        .filter(move |handler| is_ours(agent, handler))
        .filter_map(|handler| handler["command"].as_str())
}

/// The number after `agent-event <agent> v`.
fn command_version(agent: Agent, command: &str) -> u32 {
    command
        .split_once(&format!("' {} ", command_marker(agent)))
        .and_then(|(_, rest)| rest.split(' ').next()?.strip_prefix('v')?.parse().ok())
        .unwrap_or(1)
}

/// The app that a command of ours starts.
fn command_executable(command: &str) -> Option<PathBuf> {
    let (before, after, quote) = if cfg!(windows) {
        ("-LiteralPath '", "') {", "''")
    } else {
        ("test -x '", "' && '", r"'\''")
    };
    let path = command.split_once(before)?.1.split_once(after)?.0;
    Some(path.replace(quote, "'").into())
}

fn home_directory(agent: Agent, context: &CommandContext<'_>) -> Result<PathBuf, String> {
    config_directory(agent, context).ok_or_else(|| "the home directory is unknown".to_owned())
}

fn missing(agent: Agent, directory: &Path) -> String {
    format!(
        "{} does not exist; start {} once first",
        directory.display(),
        agent.name()
    )
}

fn config_file(agent: Agent, directory: &Path) -> PathBuf {
    directory.join(match agent {
        Agent::Claude => "settings.json",
        Agent::Codex => "hooks.json",
    })
}

fn config_directory(agent: Agent, context: &CommandContext<'_>) -> Option<PathBuf> {
    let (variable, default) = match agent {
        Agent::Claude => ("CLAUDE_CONFIG_DIR", ".claude"),
        Agent::Codex => ("CODEX_HOME", ".codex"),
    };
    (context.env)(variable)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| Some(env::home_dir()?.join(default)))
}

struct Config {
    /// Where the agent looks, which may be a symlink.
    path: PathBuf,
    /// The file behind `path`, when there is one.
    target: Option<PathBuf>,
    root: Map<String, Value>,
}

impl Config {
    fn read(agent: Agent, directory: &Path) -> Result<Self, String> {
        if !directory.is_dir() {
            return Err(missing(agent, directory));
        }
        let mut config = Self {
            path: config_file(agent, directory),
            target: None,
            root: Map::new(),
        };
        // A dangling symlink is an error here, not a missing file.
        if matches!(fs::symlink_metadata(&config.path), Err(error) if error.kind() == io::ErrorKind::NotFound)
        {
            return Ok(config);
        }
        let target = config
            .path
            .canonicalize()
            .map_err(|error| config.refuse(error))?;
        let bytes = fs::read(&target).map_err(|error| config.refuse(error))?;
        config.root = serde_json::from_slice(&bytes).map_err(|error| config.refuse(error))?;
        config.target = Some(target);
        Ok(config)
    }

    fn refuse(&self, error: impl std::fmt::Display) -> String {
        format!("{} was left unchanged: {error}", self.path.display())
    }

    fn backup(&self) -> PathBuf {
        self.path.with_extension("json.agent-hooks-backup")
    }

    /// Returns whether anything had to change.
    fn write(&self, root: &Map<String, Value>) -> Result<bool, String> {
        if *root == self.root {
            return Ok(false);
        }
        self.replace(root).map_err(|error| self.refuse(error))?;
        Ok(true)
    }

    fn replace(&self, root: &Map<String, Value>) -> io::Result<()> {
        let mut bytes = serde_json::to_vec_pretty(root)?;
        bytes.push(b'\n');
        let Some(target) = &self.target else {
            return write_private_atomic(&self.path, &bytes);
        };
        // Install backs up every file it did not create, so without a backup an
        // empty file is our own.
        if root.is_empty() && !self.backup().exists() {
            return fs::remove_file(target);
        }
        if fs::metadata(target)?.permissions().readonly() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the file is read-only",
            ));
        }
        // Settings can hold credentials, so the copy is private whatever the
        // original's mode is.
        write_private_atomic(&self.backup(), &fs::read(target)?)?;
        // Keeps the mode of the file it replaces.
        let mut file = AtomicWriteFile::open(target)?;
        file.write_all(&bytes)?;
        file.commit()
    }
}

fn handler(agent: Agent, executable: &Path) -> Result<Value, String> {
    let executable = executable
        .to_str()
        .ok_or("the app path is not valid Unicode")?;
    let command = if cfg!(windows) {
        windows_command(agent, executable)?
    } else {
        unix_command(agent, executable)
    };
    Ok(json!({ "type": "command", "command": command, "timeout": 3 }))
}

/// Succeeds silently when the app is gone. Claude runs this with `sh`, Codex with
/// the user's login shell, so it sticks to what sh, bash, zsh and fish share.
fn unix_command(agent: Agent, executable: &str) -> String {
    let path = format!("'{}'", executable.replace('\'', r"'\''"));
    let command = command_with_version(agent);
    format!("test -x {path} && {path} {command} >/dev/null 2>&1 || true")
}

/// The agents may start this from Git Bash, PowerShell or cmd, so the outer
/// string avoids everything any of them expands.
///
/// Unverified: written from the documentation, never run on Windows.
fn windows_command(agent: Agent, executable: &str) -> Result<String, String> {
    if executable.contains(['$', '`', '%', '"']) {
        return Err("the app path contains a character that shells expand".to_owned());
    }
    let path = format!("'{}'", executable.replace('\'', "''"));
    let command = command_with_version(agent);
    Ok(format!(
        "powershell.exe -NoProfile -NonInteractive -Command \"if (Test-Path -LiteralPath {path}) {{ & {path} {command} | Out-Null }}; exit 0\""
    ))
}

/// What identifies a hook as ours, wherever the app was when it was installed.
fn command_marker(agent: Agent) -> String {
    format!("agent-event {}", agent.name())
}

fn command_with_version(agent: Agent) -> String {
    format!("{} v{HOOKS_VERSION}", command_marker(agent))
}

fn is_ours(agent: Agent, handler: &Value) -> bool {
    handler["command"]
        .as_str()
        .is_some_and(|command| command.contains(&format!("' {} ", command_marker(agent))))
}

/// Changes our hooks in place and adds missing ones last: Codex ties its trust in
/// a hook to the position, so moving the others would disable them.
fn install(
    root: &mut Map<String, Value>,
    agent: Agent,
    handler: &Value,
) -> Result<(), &'static str> {
    let hooks = root
        .entry("hooks")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or("\"hooks\" is not an object")?;
    for event in EVENTS.iter().filter(|event| event.agent == agent) {
        let groups = hooks
            .entry(event.name)
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or("a hook event is not a list")?;
        let installed = groups
            .iter_mut()
            .filter_map(|group| group.get_mut("hooks")?.as_array_mut())
            .flatten()
            .find(|handler| is_ours(agent, handler));
        if let Some(installed) = installed {
            *installed = handler.clone();
            continue;
        }
        let mut group = Map::new();
        if let Some(matcher) = event.matcher {
            group.insert("matcher".to_owned(), matcher.into());
        }
        group.insert("hooks".to_owned(), json!([handler]));
        groups.push(group.into());
    }
    Ok(())
}

/// Removes our hooks, and only the containers that this leaves empty.
fn uninstall(root: &mut Map<String, Value>, agent: Agent) {
    let Some(hooks) = root.get_mut("hooks").and_then(Value::as_object_mut) else {
        return;
    };
    let mut removed = false;
    hooks.retain(|_, groups| {
        let Some(groups) = groups.as_array_mut() else {
            return true;
        };
        let before = groups.len();
        groups.retain_mut(|group| {
            let Some(handlers) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
                return true;
            };
            let before = handlers.len();
            handlers.retain(|handler| !is_ours(agent, handler));
            removed |= handlers.len() < before;
            !handlers.is_empty() || before == 0
        });
        !groups.is_empty() || before == 0
    });
    if removed && hooks.is_empty() {
        root.shift_remove("hooks");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::{TempDir, tempdir};

    const FOREIGN: &str = r#"{
  "zeta": 1,
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "other-tool stop"
          }
        ]
      }
    ],
    "SessionStart": []
  },
  "alpha": {
    "b": "한",
    "a": [
      1.5,
      null
    ]
  }
}
"#;

    fn file(directory: &TempDir, agent: &str) -> PathBuf {
        directory.path().join(match agent {
            "claude" => "settings.json",
            _ => "hooks.json",
        })
    }

    fn command_with(
        action: &str,
        agent: &str,
        directory: &TempDir,
        executable: &str,
    ) -> Result<String, String> {
        // The environment override and the option are the same thing to callers.
        let value = directory.path().as_os_str().to_owned();
        let context = CommandContext {
            spool: Path::new("/none"),
            executable: Path::new(executable),
            env: &|name| {
                ["CLAUDE_CONFIG_DIR", "CODEX_HOME"]
                    .contains(&name)
                    .then(|| value.clone())
            },
        };
        run(&[action.to_owned(), agent.to_owned()], &context)
    }

    fn command(action: &str, agent: &str, directory: &TempDir) -> Result<String, String> {
        command_with(action, agent, directory, "/Apps/My Cat.app/cat")
    }

    #[test]
    fn install_and_uninstall_round_trip() {
        for agent in ["claude", "codex"] {
            let directory = tempdir().expect("tempdir");
            let path = file(&directory, agent);
            fs::write(&path, FOREIGN).expect("write");
            assert_eq!(
                command("status", agent, &directory).expect("status"),
                "not installed"
            );
            command("install", agent, &directory).expect("install");
            let installed = fs::read_to_string(&path).expect("read");
            let root: Value = serde_json::from_str(&installed).expect("json");
            let keys: Vec<_> = root.as_object().expect("object").keys().collect();
            assert_eq!(keys, ["zeta", "hooks", "alpha"]);
            assert_eq!(
                root["hooks"]["Stop"][0]["hooks"][0]["command"],
                "other-tool stop"
            );
            assert!(is_ours(
                Agent::parse(agent).expect("agent"),
                &root["hooks"]["Stop"][1]["hooks"][0]
            ));

            let again = command("install", agent, &directory).expect("install");
            assert!(again.starts_with("already installed"));
            assert_eq!(fs::read_to_string(&path).expect("read"), installed);
            assert_eq!(
                command("status", agent, &directory).expect("status"),
                "installed"
            );

            command("uninstall", agent, &directory).expect("uninstall");
            assert_eq!(fs::read_to_string(&path).expect("read"), FOREIGN);
        }
    }

    #[test]
    fn the_settings_page_reads_and_changes_the_same_hooks() {
        let directory = tempdir().expect("temporary directory");
        let home = directory.path().join(".codex");
        let context = CommandContext {
            spool: Path::new("/none"),
            executable: Path::new("/Apps/cat"),
            env: &|name| (name == "CODEX_HOME").then(|| home.clone().into()),
        };
        let status = || hooks_status(Agent::Codex, &context);
        assert_eq!(
            hooks_file(Agent::Codex, &context),
            Some(home.join("hooks.json"))
        );
        assert_eq!(status(), Ok(HookStatus::AgentMissing));
        assert!(set_hooks(Agent::Codex, true, &context).is_err());
        assert!(!home.exists());
        fs::create_dir(&home).expect("agent directory");
        assert_eq!(status(), Ok(HookStatus::NotInstalled));
        assert_eq!(set_hooks(Agent::Codex, true, &context), Ok(true));
        assert_eq!(status(), Ok(HookStatus::Installed));
        let moved = CommandContext {
            executable: Path::new("/Other/cat"),
            ..context
        };
        // The app that installed them is not there, so this one takes over.
        assert_eq!(hooks_status(Agent::Codex, &moved), Ok(HookStatus::Outdated));
        assert_eq!(set_hooks(Agent::Codex, false, &moved), Ok(true));
        assert_eq!(status(), Ok(HookStatus::NotInstalled));
    }

    #[test]
    fn versions_tell_whose_hooks_need_an_update() {
        let directory = tempdir().expect("tempdir");
        let path = file(&directory, "claude");
        let status = |app: &str| command_with("status", "claude", &directory, app).expect("status");
        fs::write(&path, FOREIGN).expect("write");
        command("install", "claude", &directory).expect("install");
        let installed = fs::read_to_string(&path).expect("read");
        assert!(installed.contains("agent-event claude v2 "));

        // Before there were numbers, there was only the first set.
        let mut first: Value = serde_json::from_str(&installed).expect("json");
        for name in ["UserPromptSubmit", "Interrupt", "SessionEnd"] {
            assert!(
                first["hooks"]
                    .as_object_mut()
                    .expect("hooks")
                    .remove(name)
                    .is_some()
            );
        }
        let first = serde_json::to_string_pretty(&first)
            .expect("json")
            .replace(" v2 ", " ");
        fs::write(&path, &first).expect("write");
        assert_eq!(
            status("/Apps/My Cat.app/cat"),
            "outdated: run install again"
        );
        command("install", "claude", &directory).expect("update");
        let root = |text: &str| serde_json::from_str::<Value>(text).expect("json");
        let updated = root(&fs::read_to_string(&path).expect("read"));
        assert_eq!(updated, root(&installed));
        assert_eq!(
            updated["hooks"]["Stop"][0]["hooks"][0]["command"],
            "other-tool stop"
        );

        // A later app's hooks are left alone, whatever they are.
        fs::write(
            &path,
            first.replace("agent-event claude ", "agent-event claude v3 "),
        )
        .expect("write");
        assert_eq!(status("/Apps/My Cat.app/cat"), "installed");

        // Another copy of the app looks after its own.
        let other = directory.path().join("it's another cat");
        fs::write(&other, "").expect("write");
        fs::write(&path, FOREIGN).expect("write");
        command_with(
            "install",
            "claude",
            &directory,
            other.to_str().expect("utf-8"),
        )
        .expect("install");
        assert_eq!(
            status("/Apps/My Cat.app/cat"),
            "installed by another copy of the app"
        );
        fs::remove_file(&other).expect("remove");
        assert_eq!(
            status("/Apps/My Cat.app/cat"),
            "outdated: run install again"
        );
    }

    #[test]
    fn a_moved_app_updates_its_hooks_in_place() {
        let directory = tempdir().expect("tempdir");
        let path = file(&directory, "codex");
        command("install", "codex", &directory).expect("install");
        let installed = fs::read_to_string(&path).expect("read");
        let status = command_with("status", "codex", &directory, "/new/cat").expect("status");
        assert!(status.starts_with("outdated"));
        command_with("install", "codex", &directory, "/new/cat").expect("install");
        let moved = fs::read_to_string(&path).expect("read");
        assert_eq!(moved, installed.replace("/Apps/My Cat.app/cat", "/new/cat"));
    }

    #[test]
    fn uninstall_removes_a_file_that_install_created() {
        let directory = tempdir().expect("tempdir");
        command("install", "claude", &directory).expect("install");
        command("uninstall", "claude", &directory).expect("uninstall");
        assert_eq!(fs::read_dir(directory.path()).expect("list").count(), 0);
    }

    #[test]
    fn unexpected_files_are_left_alone() {
        for text in [
            "{ // comment\n}",
            "[]",
            "",
            r#"{"hooks":[]}"#,
            r#"{"hooks":{"Stop":{}}}"#,
        ] {
            let directory = tempdir().expect("tempdir");
            let path = file(&directory, "claude");
            fs::write(&path, text).expect("write");
            assert!(command("install", "claude", &directory).is_err(), "{text}");
            assert_eq!(fs::read_to_string(&path).expect("read"), text);
            assert_eq!(fs::read_dir(directory.path()).expect("list").count(), 1);
        }
    }

    #[test]
    #[cfg(unix)]
    fn a_symlinked_file_keeps_its_link_and_mode() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let directory = tempdir().expect("tempdir");
        let elsewhere = tempdir().expect("tempdir");
        let target = elsewhere.path().join("dotfile.json");
        let path = file(&directory, "claude");
        symlink(&target, &path).expect("link");
        assert!(command("install", "claude", &directory).is_err());

        fs::write(&target, FOREIGN).expect("write");
        fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).expect("mode");
        command("install", "claude", &directory).expect("install");
        assert!(fs::symlink_metadata(&path).expect("link").is_symlink());
        let mode = fs::metadata(&target).expect("target").permissions().mode();
        assert_eq!(mode & 0o777, 0o640);
        let backup = directory.path().join("settings.json.agent-hooks-backup");
        assert_eq!(fs::read_to_string(&backup).expect("backup"), FOREIGN);
        let mode = fs::metadata(&backup).expect("backup").permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    #[cfg(unix)]
    fn the_hook_command_runs_quoted_paths_and_survives_a_missing_app() {
        use std::{os::unix::fs::PermissionsExt, process::Command};
        let directory = tempdir().expect("tempdir");
        let app = directory.path().join("it's my $cat");
        let log = directory.path().join("log");
        let command = unix_command(Agent::Claude, app.to_str().expect("utf-8"));
        let run = || {
            let output = Command::new("sh")
                .args(["-c", &command])
                .env("LOG", &log)
                .output()
                .expect("sh");
            assert!(output.status.success());
            assert!(output.stdout.is_empty() && output.stderr.is_empty());
        };
        run();
        assert!(!log.exists());
        let script = "#!/bin/sh\necho \"$@\" >\"$LOG\"\necho noise\nexit 2\n";
        fs::write(&app, script).expect("write");
        fs::set_permissions(&app, fs::Permissions::from_mode(0o755)).expect("mode");
        run();
        assert_eq!(
            fs::read_to_string(&log).expect("log"),
            format!("agent-event claude v{HOOKS_VERSION}\n")
        );
    }

    #[test]
    fn the_windows_command_quotes_and_is_recognised() {
        let command =
            windows_command(Agent::Codex, r"C:\Program Files\it's\cat.exe").expect("path");
        assert!(command.contains(r"& 'C:\Program Files\it''s\cat.exe' agent-event codex v2 |"));
        assert!(is_ours(Agent::Codex, &json!({ "command": command })));
        assert!(windows_command(Agent::Codex, r"C:\100%\cat.exe").is_err());
    }
}
