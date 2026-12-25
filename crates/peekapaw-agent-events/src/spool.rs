use crate::{AgentEvent, AgentEventKind, AgentSource, ProjectName};
use peekapaw_storage::{create_private_dir_all, write_private_atomic};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, DirEntry, File},
    io::{self, Read},
    path::{Path, PathBuf},
    process,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Fits the longest project name in any script.
const MAX_EVENT_BYTES: u64 = 512;
/// A sender stops here: nobody is reading.
const MAX_WAITING_FILES: usize = 64;
const MAX_FILES_PER_POLL: usize = 2 * MAX_WAITING_FILES;
/// Covers a short stall, but not a computer waking up to yesterday's events.
const MAX_AGE: Duration = Duration::from_secs(30);

#[derive(Serialize, Deserialize)]
struct EventFile {
    source: AgentSource,
    kind: AgentEventKind,
    at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    project: Option<ProjectName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    session: Option<u64>,
}

fn now() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn millis(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

/// Does nothing when the app is not running, which is when `spool` is missing.
pub(crate) fn send(spool: &Path, event: AgentEvent) -> io::Result<()> {
    if fs::read_dir(spool)?.take(MAX_WAITING_FILES).count() == MAX_WAITING_FILES {
        return Ok(());
    }
    let now = now();
    let bytes = serde_json::to_vec(&EventFile {
        source: event.source,
        kind: event.kind,
        at_ms: millis(now),
        project: event.project,
        session: event.session,
    })?;
    let name = format!("{}-{}.json", now.as_nanos(), process::id());
    write_private_atomic(&spool.join(name), &bytes)
}

/// The app's end of the spool. While it exists, hooks deliver events.
///
/// Only one may be open per directory, so open it after the single-instance check.
#[derive(Debug)]
pub struct AgentEventInbox {
    spool: PathBuf,
}

impl AgentEventInbox {
    /// Create the directory, private to the user, and discard what a crashed run
    /// left in it.
    pub fn open(spool: PathBuf) -> io::Result<Self> {
        if fs::symlink_metadata(&spool).is_ok_and(|metadata| !metadata.is_dir()) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "the agent event spool is not a directory",
            ));
        }
        create_private_dir_all(&spool)?;
        clear(&spool);
        Ok(Self { spool })
    }

    /// Take the events that arrived since the last call, oldest first.
    pub fn poll(&mut self) -> Vec<AgentEvent> {
        let Ok(entries) = fs::read_dir(&self.spool) else {
            return Vec::new();
        };
        let mut files: Vec<EventFile> = entries
            .take(MAX_FILES_PER_POLL)
            .flatten()
            .filter_map(|entry| take_event(&entry))
            .collect();
        files.sort_by_key(|file| file.at_ms);
        files
            .into_iter()
            .map(|file| AgentEvent {
                source: file.source,
                kind: file.kind,
                project: file.project,
                session: file.session,
            })
            .collect()
    }
}

impl Drop for AgentEventInbox {
    fn drop(&mut self) {
        clear(&self.spool);
        let _ = fs::remove_dir(&self.spool);
    }
}

/// Never recursive: this directory only ever holds files.
fn clear(spool: &Path) {
    for entry in fs::read_dir(spool).into_iter().flatten().flatten() {
        let _ = fs::remove_file(entry.path());
    }
}

fn take_event(entry: &DirEntry) -> Option<EventFile> {
    let path = entry.path();
    // Does not follow symlinks.
    let metadata = entry.metadata().ok()?;
    if path.extension().is_none_or(|extension| extension != "json") {
        // The atomic write's temporary file: in progress, unless its sender died.
        let age = metadata.modified().ok()?.elapsed().unwrap_or_default();
        if age > MAX_AGE {
            let _ = fs::remove_file(&path);
        }
        return None;
    }
    let mut bytes = Vec::new();
    if metadata.is_file() && metadata.len() <= MAX_EVENT_BYTES {
        let file = File::open(&path).ok()?;
        file.take(MAX_EVENT_BYTES).read_to_end(&mut bytes).ok()?;
    }
    // A file that stays behind would be reported again on every poll.
    fs::remove_file(&path).ok()?;
    let file: EventFile = serde_json::from_slice(&bytes).ok()?;
    (millis(now()).abs_diff(file.at_ms) <= millis(MAX_AGE)).then_some(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const EVENT: AgentEvent = AgentEvent {
        source: AgentSource::Claude,
        kind: AgentEventKind::Finished,
        project: None,
        session: None,
    };

    #[test]
    fn events_arrive_once_and_in_order() {
        let directory = tempdir().expect("tempdir");
        let spool = directory.path().join("spool");
        let mut inbox = AgentEventInbox::open(spool.clone()).expect("open");
        let second = AgentEvent {
            source: AgentSource::T3,
            kind: AgentEventKind::NeedsAttention,
            // The most bytes a name can take.
            project: ProjectName::new(&"\u{10ffff}".repeat(100)),
            session: Some(u64::MAX),
        };
        send(&spool, EVENT).expect("send");
        std::thread::sleep(Duration::from_millis(5));
        send(&spool, second.clone()).expect("send");
        assert_eq!(inbox.poll(), [EVENT, second]);
        assert!(inbox.poll().is_empty());
    }

    #[test]
    fn the_spool_exists_only_while_the_inbox_does() {
        let directory = tempdir().expect("tempdir");
        let spool = directory.path().join("spool");
        assert!(send(&spool, EVENT).is_err());
        assert!(!spool.exists());
        let inbox = AgentEventInbox::open(spool.clone()).expect("open");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&spool).expect("metadata").permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
        }
        send(&spool, EVENT).expect("send");
        drop(inbox);
        assert!(!spool.exists());
    }

    #[test]
    fn leftovers_are_discarded_and_an_unread_spool_stops_growing() {
        let directory = tempdir().expect("tempdir");
        let spool = directory.path().to_path_buf();
        for _ in 0..MAX_WAITING_FILES + 5 {
            send(&spool, EVENT).expect("send");
        }
        assert_eq!(
            fs::read_dir(&spool).expect("list").count(),
            MAX_WAITING_FILES
        );
        let mut inbox = AgentEventInbox::open(spool).expect("open");
        assert!(inbox.poll().is_empty());
    }

    #[test]
    fn malformed_large_and_old_files_are_dropped() {
        let directory = tempdir().expect("tempdir");
        let spool = directory.path().join("spool");
        let mut inbox = AgentEventInbox::open(spool.clone()).expect("open");
        let event =
            |at_ms: u64| format!(r#"{{"source":"claude","kind":"finished","at_ms":{at_ms}}}"#);
        let now = millis(now());
        fs::write(spool.join("bad.json"), "{").expect("write");
        fs::write(spool.join("old.json"), event(now - 60_000)).expect("write");
        fs::write(spool.join("future.json"), event(now + 60_000)).expect("write");
        let large = event(now) + &" ".repeat(600);
        fs::write(spool.join("large.json"), large).expect("write");
        fs::write(spool.join(".new.json.tmp"), event(now)).expect("write");
        assert!(inbox.poll().is_empty());
        assert_eq!(fs::read_dir(&spool).expect("list").count(), 1);
    }

    #[test]
    fn a_name_is_optional_and_cleaned_again_when_read() {
        let directory = tempdir().expect("tempdir");
        let spool = directory.path().join("spool");
        let mut inbox = AgentEventInbox::open(spool.clone()).expect("open");
        let at_ms = millis(now());
        for (index, (project, expected)) in [
            ("", None),
            (r#","project":null"#, None),
            (r#","project":"a\u202e\nb""#, ProjectName::new("ab")),
        ]
        .into_iter()
        .enumerate()
        {
            let text =
                format!(r#"{{"source":"codex","kind":"finished","at_ms":{at_ms}{project}}}"#);
            fs::write(spool.join(format!("{index}.json")), text).expect("write");
            assert_eq!(inbox.poll()[0].project, expected);
        }
    }

    #[test]
    #[cfg(unix)]
    fn symlinks_are_not_followed() {
        use std::os::unix::fs::symlink;
        let directory = tempdir().expect("tempdir");
        let spool = directory.path().join("spool");
        let outside = directory.path().join("outside.json");
        let mut inbox = AgentEventInbox::open(spool.clone()).expect("open");
        let at_ms = millis(now());
        let text = format!(r#"{{"source":"claude","kind":"finished","at_ms":{at_ms}}}"#);
        fs::write(&outside, text).expect("write");
        symlink(&outside, spool.join("link.json")).expect("link");
        assert!(inbox.poll().is_empty());
        assert!(outside.exists());

        let link = directory.path().join("link");
        symlink(&spool, &link).expect("link");
        assert!(AgentEventInbox::open(link).is_err());
    }
}
