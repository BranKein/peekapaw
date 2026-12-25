//! Reactions to coding agents: Claude Code, Codex, and either of them driven by
//! T3 Code.
//!
//! The agents run `<app> agent-event <agent>` from their own hooks. That short
//! process drops one file in a spool directory which only exists while the app
//! runs, and the app polls it through [`AgentEventInbox`]. An event carries
//! nothing but its source, kind, time, the name of the project's folder and a hash
//! that tells sessions apart: prompts, messages, paths and session ids are never kept.

#![forbid(unsafe_code)]

mod hooks;
mod project;
mod spool;
mod work;

pub use hooks::{HOOKS_VERSION, HookStatus, hooks_file, hooks_status, set_hooks};
pub use project::ProjectName;
pub use spool::AgentEventInbox;
pub use work::RunningWork;

use serde::{Deserialize, Serialize};
use std::{
    env,
    ffi::OsString,
    hash::{DefaultHasher, Hash as _, Hasher as _},
    io::{BufReader, Read, Write},
    path::Path,
    sync::mpsc,
    thread,
    time::Duration,
};

/// Tool inputs are part of some payloads, so this has to fit a large file edit.
/// The payload is streamed, never held in memory.
const MAX_PAYLOAD_BYTES: u64 = 16 * 1024 * 1024;
/// Must stay below the timeout the installed hooks declare.
const PAYLOAD_TIMEOUT: Duration = Duration::from_secs(2);
/// On top of it, for a project on a disk that does not answer.
const PROJECT_TIMEOUT: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentSource {
    Claude,
    Codex,
    /// Claude Code or Codex, started by T3 Code.
    T3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentEventKind {
    /// The main agent began a turn.
    Started,
    /// The main agent ended its turn.
    Finished,
    /// The agent waits for the user and will go on after an answer.
    NeedsAttention,
    /// The turn died on an API error.
    Failed,
    /// The turn was interrupted or the session closed, which the user knows.
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentEvent {
    pub source: AgentSource,
    pub kind: AgentEventKind,
    pub project: Option<ProjectName>,
    /// Tells the agent's sessions apart, and says nothing else about them.
    pub session: Option<u64>,
}

/// What [`run_command`] needs to know about the process it runs in.
#[derive(Clone, Copy)]
pub struct CommandContext<'a> {
    /// The directory the running app passes to [`AgentEventInbox::open`].
    pub spool: &'a Path,
    /// The app binary that installed hooks will start.
    pub executable: &'a Path,
    /// Environment lookup, normally `&|name| std::env::var_os(name)`.
    pub env: &'a dyn Fn(&str) -> Option<OsString>,
}

/// An agent whose hooks can start this app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Codex,
}

impl Agent {
    fn parse(name: &str) -> Option<Self> {
        match name {
            "claude" => Some(Self::Claude),
            "codex" => Some(Self::Codex),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }

    /// T3 Code marks the agent processes it starts, and hooks inherit the mark.
    /// Each agent only trusts its own variable, because the other one may leak in
    /// from an outer session.
    fn source(self, env: &dyn Fn(&str) -> Option<OsString>) -> AgentSource {
        let (variable, mark, own) = match self {
            Self::Claude => ("CLAUDE_CODE_ENTRYPOINT", "t3-code", AgentSource::Claude),
            Self::Codex => (
                "CODEX_INTERNAL_ORIGINATOR_OVERRIDE",
                "T3 Code",
                AgentSource::Codex,
            ),
        };
        if env(variable).is_some_and(|value| value == mark) {
            AgentSource::T3
        } else {
            own
        }
    }
}

/// Run `agent-event` or `agent-hooks`, given the arguments after the program name.
///
/// Returns the process exit code, or `None` when `args` is not one of these
/// commands and the app should start normally. Call it before any UI, storage or
/// single-instance setup: agents wait for the hook to exit.
pub fn run_command(
    args: &[String],
    context: &CommandContext<'_>,
    stdin: impl Read + Send + 'static,
    mut stdout: impl Write,
) -> Option<i32> {
    let (command, rest) = args.split_first()?;
    match command.as_str() {
        "agent-event" => {
            // An agent treats a failing or talking hook as a verdict, so every
            // problem here is silent.
            // What follows the name is for `agent-hooks`, or from a later version.
            if let [name, ..] = rest
                && let Some(agent) = Agent::parse(name)
                && let Some(event) = read_event(agent, agent.source(context.env), stdin)
            {
                let _ = spool::send(context.spool, event);
            }
            Some(0)
        }
        "agent-hooks" => {
            let (message, code) = match hooks::run(rest, context) {
                Ok(message) => (message, 0),
                Err(message) => (message, 1),
            };
            let _ = writeln!(stdout, "{message}");
            Some(code)
        }
        _ => None,
    }
}

#[derive(Deserialize)]
struct HookPayload {
    hook_event_name: String,
    /// Whatever these hold, it must not cost the event.
    #[serde(default)]
    cwd: serde_json::Value,
    #[serde(default)]
    session_id: serde_json::Value,
}

/// Parsing stops at the end of the JSON object, so an agent that keeps stdin open
/// costs nothing; the timeout covers one that never completes the object.
fn read_event(
    agent: Agent,
    source: AgentSource,
    stdin: impl Read + Send + 'static,
) -> Option<AgentEvent> {
    let (event, received_event) = mpsc::channel();
    let (project, received_project) = mpsc::channel();
    thread::spawn(move || {
        let reader = BufReader::new(stdin.take(MAX_PAYLOAD_BYTES));
        let payload = HookPayload::deserialize(&mut serde_json::Deserializer::from_reader(reader));
        let Ok(payload) = payload else {
            return;
        };
        let session = payload.session_id.as_str().map(|id| {
            let mut hasher = DefaultHasher::new();
            (agent.name(), id).hash(&mut hasher);
            hasher.finish()
        });
        let _ = event.send((payload.hook_event_name, session));
        let cwd = Path::new(payload.cwd.as_str().unwrap_or_default());
        let _ = project.send(project::project_name(cwd, env::home_dir().as_deref()));
    });
    let (name, session) = received_event.recv_timeout(PAYLOAD_TIMEOUT).ok()?;
    let kind = hooks::EVENTS
        .iter()
        .find(|event| event.agent == agent && event.name == name)?
        .kind;
    let project = received_project.recv_timeout(PROJECT_TIMEOUT);
    Some(AgentEvent {
        source,
        kind,
        project: project.ok().flatten(),
        session,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{self, Cursor};
    use tempfile::tempdir;

    // Field sets from code.claude.com/docs/en/hooks and codex-rs/hooks/schema/generated.
    const CLAUDE_STOP: &str = r#"{"session_id":"abc123","transcript_path":"~/.claude/projects/x/y.jsonl","cwd":"/Users/x","permission_mode":"default","hook_event_name":"Stop","stop_hook_active":false,"last_assistant_message":"SECRET","background_tasks":[{"id":"task-001","type":"shell","status":"running","description":"tail logs","command":"tail -f x"}],"session_crons":[]}"#;
    const CLAUDE_PERMISSION: &str = r#"{"session_id":"abc123","transcript_path":"/x.jsonl","cwd":"/Users/x","permission_mode":"default","hook_event_name":"PermissionRequest","tool_name":"Bash","tool_input":{"command":"rm -rf node_modules","hook_event_name":"Stop"},"permission_suggestions":[]}"#;
    const CLAUDE_STOP_FAILURE: &str = r#"{"session_id":"abc123","transcript_path":"/x.jsonl","cwd":"/Users/x","hook_event_name":"StopFailure","error":"rate_limit","error_details":"429 Too Many Requests"}"#;
    const CLAUDE_SUBAGENT_STOP: &str = r#"{"session_id":"abc123","transcript_path":"/x.jsonl","cwd":"/Users/x","hook_event_name":"SubagentStop","agent_id":"def456","agent_type":"Explore"}"#;
    const CLAUDE_PROMPT: &str = r#"{"session_id":"abc123","transcript_path":"/x.jsonl","cwd":"/Users/x","permission_mode":"default","hook_event_name":"UserPromptSubmit","prompt":"SECRET"}"#;
    const CLAUDE_INTERRUPT: &str = r#"{"session_id":"abc123","transcript_path":"/x.jsonl","cwd":"/Users/x","permission_mode":"default","hook_event_name":"Interrupt","source":"user","reason":"stop","via":"terminal"}"#;
    const CLAUDE_END: &str = r#"{"session_id":"abc123","transcript_path":"/x.jsonl","cwd":"/Users/x","hook_event_name":"SessionEnd","reason":"other"}"#;
    const CODEX_PROMPT: &str = r#"{"session_id":"abc123","turn_id":"t","transcript_path":null,"cwd":"/x","hook_event_name":"UserPromptSubmit","model":"gpt","permission_mode":"default","prompt":"SECRET"}"#;
    const CODEX_INTERRUPT: &str = r#"{"session_id":"abc123","turn_id":"t","transcript_path":null,"cwd":"/x","hook_event_name":"Interrupt","model":"gpt","permission_mode":"default"}"#;
    const CODEX_STOP: &str = r#"{"session_id":"s","turn_id":"t","transcript_path":null,"cwd":"/x","hook_event_name":"Stop","model":"gpt","permission_mode":"default","stop_hook_active":false,"last_assistant_message":null}"#;
    const CODEX_PERMISSION: &str = r#"{"session_id":"s","turn_id":"t","transcript_path":null,"cwd":"/x","hook_event_name":"PermissionRequest","model":"gpt","permission_mode":"default","tool_name":"Bash","tool_input":{"command":"ls"}}"#;
    const CODEX_QUESTION: &str = r#"{"session_id":"s","turn_id":"t","transcript_path":null,"cwd":"/x","hook_event_name":"PreToolUse","model":"gpt","permission_mode":"plan","tool_name":"request_user_input","tool_input":{"questions":[]},"tool_use_id":"c"}"#;

    fn send(
        agent: &str,
        stdin: impl Read + Send + 'static,
        env: &dyn Fn(&str) -> Option<OsString>,
    ) -> Vec<AgentEvent> {
        let directory = tempdir().expect("tempdir");
        let spool = directory.path().join("spool");
        let mut inbox = AgentEventInbox::open(spool.clone()).expect("open");
        let context = CommandContext {
            spool: &spool,
            executable: Path::new("/app"),
            env,
        };
        let mut stdout = Vec::new();
        // Hooks of every version run this, so what follows the agent is ignored.
        let args = ["agent-event", agent, "v99", "--more"].map(str::to_owned);
        assert_eq!(run_command(&args, &context, stdin, &mut stdout), Some(0));
        assert!(stdout.is_empty());
        for entry in std::fs::read_dir(&spool).expect("spool") {
            let text = std::fs::read_to_string(entry.expect("entry").path()).expect("event");
            assert!(!text.contains("SECRET") && !text.contains("abc123"));
            assert!(!text.contains("Users") && !text.contains('/'));
        }
        inbox.poll()
    }

    fn send_text(agent: &str, payload: &str) -> Vec<AgentEvent> {
        send(agent, Cursor::new(payload.to_owned()), &|_| None)
    }

    #[test]
    fn documented_payloads_map_to_events() {
        use AgentEventKind::{Failed, Finished, NeedsAttention, Started, Stopped};
        for (agent, source, payload, kind) in [
            ("claude", AgentSource::Claude, CLAUDE_STOP, Finished),
            (
                "claude",
                AgentSource::Claude,
                CLAUDE_PERMISSION,
                NeedsAttention,
            ),
            ("claude", AgentSource::Claude, CLAUDE_STOP_FAILURE, Failed),
            ("claude", AgentSource::Claude, CLAUDE_PROMPT, Started),
            ("claude", AgentSource::Claude, CLAUDE_INTERRUPT, Stopped),
            ("claude", AgentSource::Claude, CLAUDE_END, Stopped),
            ("codex", AgentSource::Codex, CODEX_PROMPT, Started),
            ("codex", AgentSource::Codex, CODEX_INTERRUPT, Stopped),
            ("codex", AgentSource::Codex, CODEX_STOP, Finished),
            (
                "codex",
                AgentSource::Codex,
                CODEX_PERMISSION,
                NeedsAttention,
            ),
            ("codex", AgentSource::Codex, CODEX_QUESTION, NeedsAttention),
        ] {
            let events = send_text(agent, payload);
            assert_eq!(events.len(), 1);
            assert_eq!((events[0].source, events[0].kind), (source, kind));
        }
    }

    #[test]
    fn an_event_names_the_project_and_survives_without_one() {
        let directory = tempdir().expect("tempdir");
        let project = directory.path().join("my-project");
        std::fs::create_dir_all(project.join(".git")).expect("project");
        let cwd = serde_json::to_string(&project).expect("json");
        let named = |cwd: &str| {
            let payload = format!(r#"{{"cwd":{cwd},"hook_event_name":"Stop"}}"#);
            let events = send_text("codex", &payload);
            assert_eq!(events.len(), 1);
            events[0].project.clone()
        };
        assert_eq!(named(&cwd), ProjectName::new("my-project"));
        for none in ["null", "7", "\"\"", "\"/\""] {
            assert_eq!(named(none), None);
        }
        let events = send_text("codex", r#"{"hook_event_name":"Stop"}"#);
        assert_eq!(events[0].project, None);
    }

    #[test]
    fn sessions_are_told_apart_without_their_ids() {
        let session = |agent, payload: &str| send_text(agent, payload)[0].session;
        let first = session("claude", CLAUDE_PROMPT);
        assert!(first.is_some());
        assert_eq!(session("claude", CLAUDE_STOP), first);
        assert_ne!(session("codex", CODEX_PROMPT), first, "another agent");
        assert_ne!(
            session("claude", &CLAUDE_STOP.replace("abc123", "abc124")),
            first
        );
        for none in [
            r#"{"hook_event_name":"Stop"}"#,
            r#"{"session_id":7,"hook_event_name":"Stop"}"#,
        ] {
            assert_eq!(session("claude", none), None);
        }
    }

    #[test]
    fn irrelevant_and_invalid_payloads_are_ignored() {
        for payload in [CLAUDE_SUBAGENT_STOP, "", "{", "[]", r#"{"a":1}"#, "\u{0}"] {
            assert!(send_text("claude", payload).is_empty(), "{payload}");
        }
        assert!(send_text("other", CLAUDE_STOP).is_empty());
    }

    #[test]
    fn oversized_payload_is_ignored() {
        let limit = usize::try_from(MAX_PAYLOAD_BYTES).expect("fits");
        let payload = format!(
            r#"{{"x":"{}","hook_event_name":"Stop"}}"#,
            "a".repeat(limit)
        );
        assert!(send_text("claude", &payload).is_empty());
    }

    #[test]
    fn stdin_that_stays_open_does_not_block() {
        struct Open;
        impl Read for Open {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                loop {
                    thread::park();
                }
            }
        }
        let complete = Cursor::new(CLAUDE_STOP).chain(Open);
        assert_eq!(send("claude", complete, &|_| None).len(), 1);
        assert!(send("claude", Open, &|_| None).is_empty());
    }

    #[test]
    fn t3_code_is_recognised_by_the_agents_own_variable() {
        let claude = |name: &str| (name == "CLAUDE_CODE_ENTRYPOINT").then(|| "t3-code".into());
        let codex =
            |name: &str| (name == "CODEX_INTERNAL_ORIGINATOR_OVERRIDE").then(|| "T3 Code".into());
        let source = |agent, payload, env| send(agent, Cursor::new(payload), env)[0].source;
        assert_eq!(source("claude", CLAUDE_STOP, &claude), AgentSource::T3);
        assert_eq!(source("codex", CODEX_STOP, &codex), AgentSource::T3);
        assert_eq!(source("codex", CODEX_STOP, &claude), AgentSource::Codex);
    }

    #[test]
    fn other_arguments_start_the_app() {
        let context = CommandContext {
            spool: Path::new("/none"),
            executable: Path::new("/app"),
            env: &|_| None,
        };
        for args in [vec![], vec!["--flag".to_owned()]] {
            assert_eq!(run_command(&args, &context, io::empty(), io::sink()), None);
        }
    }
}
