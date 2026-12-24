use crate::{Agent, AgentEventKind, CommandContext};
use atomic_write_file::AtomicWriteFile;
use bongocat_storage::write_private_atomic;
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

/// One hook per moment, so nothing is announced twice.
///
/// Claude's `Notification` is left out on purpose: `idle_prompt` repeats `Stop`
/// and `permission_prompt` repeats `PermissionRequest`, seconds later. Subagents
/// end with `SubagentStop`, which neither agent reports as `Stop`.
pub(crate) const EVENTS: [HookEvent; 7] = [
    event(Agent::Claude, "Stop", None, AgentEventKind::Finished),
    event(
        Agent::Claude,
        "StopFailure",
        None,
        AgentEventKind::NeedsAttention,
    ),
    // Also covers AskUserQuestion and ExitPlanMode.
    event(
        Agent::Claude,
        "PermissionRequest",
        None,
        AgentEventKind::NeedsAttention,
    ),
    event(
        Agent::Claude,
        "Elicitation",
        None,
        AgentEventKind::NeedsAttention,
    ),
    event(Agent::Codex, "Stop", None, AgentEventKind::Finished),
    event(
        Agent::Codex,
        "PermissionRequest",
        None,
        AgentEventKind::NeedsAttention,
    ),
    // Codex asks its questions through this tool and has no event for them.
    event(
        Agent::Codex,
        "PreToolUse",
        Some("^request_user_input$"),
        AgentEventKind::NeedsAttention,
    ),
];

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
        None => config_directory(agent, context).ok_or("the home directory is unknown")?,
    };
    let config = Config::read(agent, &directory)?;
    match action {
        "install" => {
            let mut root = config.root.clone();
            let handler = handler(agent, context.executable)?;
            install(&mut root, agent, &handler).map_err(|error| config.refuse(error))?;
            let changed = config.write(&root)?;
            Ok(match (changed, agent) {
                (false, _) => format!("already installed in {}", config.path.display()),
                (true, Agent::Claude) => format!("installed in {}", config.path.display()),
                (true, Agent::Codex) => format!(
                    "installed in {}\nCodex skips new hooks until you trust them: start codex, open /hooks and trust the three agent-event hooks",
                    config.path.display()
                ),
            })
        }
        "uninstall" => {
            let mut root = config.root.clone();
            uninstall(&mut root, agent);
            Ok(if config.write(&root)? {
                format!("removed from {}", config.path.display())
            } else {
                format!("not installed in {}", config.path.display())
            })
        }
        "status" => {
            let mut wanted = config.root.clone();
            let handler = handler(agent, context.executable)?;
            install(&mut wanted, agent, &handler).map_err(|error| config.refuse(error))?;
            let mut without = config.root.clone();
            uninstall(&mut without, agent);
            Ok(if wanted == config.root {
                "installed"
            } else if without == config.root {
                "not installed"
            } else {
                "outdated: run install again"
            }
            .to_owned())
        }
        _ => Err(USAGE.to_owned()),
    }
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
            return Err(format!(
                "{} does not exist; start {} once first",
                directory.display(),
                agent.name()
            ));
        }
        let mut config = Self {
            path: directory.join(match agent {
                Agent::Claude => "settings.json",
                Agent::Codex => "hooks.json",
            }),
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
    Ok(json!({ "type": "command", "command": command, "timeout": 5 }))
}

/// Succeeds silently when the app is gone. Claude runs this with `sh`, Codex with
/// the user's login shell, so it sticks to what sh, bash, zsh and fish share.
fn unix_command(agent: Agent, executable: &str) -> String {
    let path = format!("'{}'", executable.replace('\'', r"'\''"));
    let command = command_marker(agent);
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
    let command = command_marker(agent);
    Ok(format!(
        "powershell.exe -NoProfile -NonInteractive -Command \"if (Test-Path -LiteralPath {path}) {{ & {path} {command} | Out-Null }}; exit 0\""
    ))
}

/// What identifies a hook as ours, wherever the app was when it was installed.
fn command_marker(agent: Agent) -> String {
    format!("agent-event {}", agent.name())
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
            "agent-event claude\n"
        );
    }

    #[test]
    fn the_windows_command_quotes_and_is_recognised() {
        let command =
            windows_command(Agent::Codex, r"C:\Program Files\it's\cat.exe").expect("path");
        assert!(command.contains(r"& 'C:\Program Files\it''s\cat.exe' agent-event codex |"));
        assert!(is_ours(Agent::Codex, &json!({ "command": command })));
        assert!(windows_command(Agent::Codex, r"C:\100%\cat.exe").is_err());
    }
}
