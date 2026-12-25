//! Coding agent events: the process an agent's hook starts, and the thread that
//! carries what it leaves behind to the runtime (ADR-0103).

use peekapaw_agent_events::{AgentEventInbox, AgentEventKind, CommandContext, RunningWork};
use peekapaw_app::BUILD_ENVIRONMENT;
use peekapaw_config::platform_layout;
use peekapaw_runtime::{RuntimeClient, RuntimeCommand};
use std::{
    env, io,
    path::{Path, PathBuf},
    sync::mpsc::{self, RecvTimeoutError},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const POLL_INTERVAL: Duration = Duration::from_millis(250);

fn spool(storage_root: &Path) -> PathBuf {
    storage_root.join("agent-events")
}

/// Run `agent-event` or `agent-hooks` when the arguments ask for one, and return
/// its exit code. `None` means this process is the product.
pub(crate) fn run_command() -> Option<i32> {
    // `args` would panic on an argument that is not Unicode.
    let args: Vec<String> = env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    if !args.first()?.starts_with("agent-") {
        return None;
    }
    let storage_root = platform_layout(BUILD_ENVIRONMENT)
        .map(|layout| layout.root)
        .unwrap_or_default();
    peekapaw_agent_events::run_command(
        &args,
        &CommandContext {
            spool: &spool(&storage_root),
            executable: &env::current_exe().unwrap_or_default(),
            env: &|name| env::var_os(name),
        },
        io::stdin(),
        io::stdout(),
    )
}

/// Owns the spool. Dropping it stops the thread and removes the directory, which
/// is how the hooks learn that nobody is listening.
pub(crate) struct AgentWatcher {
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl AgentWatcher {
    pub(crate) fn start(storage_root: &Path, runtime: RuntimeClient) -> io::Result<Self> {
        let mut inbox = AgentEventInbox::open(spool(storage_root))?;
        let (stop, stopped) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("agent-events".to_owned())
            .spawn(move || {
                let mut work = RunningWork::default();
                let mut unsent = false;
                while stopped.recv_timeout(POLL_INTERVAL) == Err(RecvTimeoutError::Timeout) {
                    let now = Instant::now();
                    unsent |= work.expire(now);
                    for mut event in inbox.poll() {
                        unsent |= work.observe(&event, now);
                        // Both ask the user to look; only one of them ended the work.
                        if event.kind == AgentEventKind::Failed {
                            event.kind = AgentEventKind::NeedsAttention;
                        }
                        if matches!(
                            event.kind,
                            AgentEventKind::Finished | AgentEventKind::NeedsAttention
                        ) {
                            // A runtime too busy or already gone costs one reaction.
                            let _ = runtime.send(RuntimeCommand::NotifyAgent(event));
                        }
                    }
                    if unsent {
                        let command = RuntimeCommand::SetAgentWork(work.projects());
                        unsent = runtime.send(command).is_err();
                    }
                }
            })?;
        Ok(Self {
            stop: Some(stop),
            thread: Some(thread),
        })
    }
}

impl Drop for AgentWatcher {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
