use crate::{AgentEvent, AgentEventKind, ProjectName};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Work that is not heard of for this long is given up. An agent that crashes or whose
/// computer loses power says nothing, while a turn may well take an hour.
const LONGEST_SILENCE: Duration = Duration::from_secs(2 * 60 * 60);
/// More sessions than anybody runs; the oldest make room.
const MOST_JOBS: usize = 64;

/// The sessions that are working now, from what their hooks report.
#[derive(Debug, Default)]
pub struct RunningWork {
    /// The one that began last comes first.
    jobs: Vec<Job>,
}

#[derive(Debug)]
struct Job {
    session: u64,
    project: Option<ProjectName>,
    since: Instant,
}

impl RunningWork {
    /// Take note of an event and return whether [`Self::projects`] changed.
    ///
    /// An event without a session changes nothing: nothing could end that work.
    pub fn observe(&mut self, event: &AgentEvent, now: Instant) -> bool {
        let Some(session) = event.session else {
            return false;
        };
        // Nothing tells when the user has answered, so the work counts throughout.
        if event.kind == AgentEventKind::NeedsAttention {
            return false;
        }
        let known = self.jobs.iter().position(|job| job.session == session);
        let ended = known.map(|index| self.jobs.remove(index)).is_some();
        if event.kind != AgentEventKind::Started {
            return ended;
        }
        self.jobs.insert(
            0,
            Job {
                session,
                project: event.project.clone(),
                since: now,
            },
        );
        self.jobs.truncate(MOST_JOBS);
        true
    }

    /// Give up what has been silent for too long and return whether that was any.
    pub fn expire(&mut self, now: Instant) -> bool {
        let before = self.jobs.len();
        self.jobs
            .retain(|job| now.saturating_duration_since(job.since) < LONGEST_SILENCE);
        self.jobs.len() < before
    }

    /// The project of each job, the one that began last first.
    pub fn projects(&self) -> Arc<[Option<ProjectName>]> {
        self.jobs.iter().map(|job| job.project.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AgentSource;
    use AgentEventKind::{Failed, Finished, NeedsAttention, Started, Stopped};

    fn event(kind: AgentEventKind, session: Option<u64>, project: &str) -> AgentEvent {
        AgentEvent {
            source: AgentSource::Claude,
            kind,
            project: ProjectName::new(project),
            session,
        }
    }

    fn names(work: &RunningWork) -> Vec<Option<String>> {
        let projects = work.projects();
        projects
            .iter()
            .map(|name| name.clone().map(String::from))
            .collect()
    }

    #[test]
    fn several_sessions_run_at_once_and_end_on_their_own() {
        let now = Instant::now();
        let mut work = RunningWork::default();
        assert!(work.observe(&event(Started, Some(1), "a"), now));
        assert!(work.observe(&event(Started, Some(2), "b"), now));
        assert!(work.observe(&event(Started, Some(3), "a"), now));
        let named = |names: &[&str]| {
            names
                .iter()
                .map(|n| Some((*n).to_owned()))
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&work), named(&["a", "b", "a"]));
        // Another prompt in a session is no other job.
        assert!(work.observe(&event(Started, Some(2), "b"), now));
        assert_eq!(names(&work), named(&["b", "a", "a"]));
        assert!(!work.observe(&event(NeedsAttention, Some(3), "a"), now));
        for (kind, session) in [(Finished, 1), (Failed, 2), (Stopped, 3)] {
            assert!(work.observe(&event(kind, Some(session), "x"), now));
            assert!(!work.observe(&event(kind, Some(session), "x"), now));
        }
        assert_eq!(names(&work), Vec::<Option<String>>::new());
    }

    #[test]
    fn work_nobody_can_end_never_begins_and_silent_work_does_not_last() {
        let now = Instant::now();
        let mut work = RunningWork::default();
        assert!(!work.observe(&event(Started, None, "a"), now));
        assert!(work.observe(&event(Started, Some(1), "a"), now));
        let later = now + LONGEST_SILENCE / 2;
        assert!(work.observe(&event(Started, Some(2), "b"), later));
        assert!(!work.expire(later));
        assert!(work.expire(now + LONGEST_SILENCE));
        assert_eq!(names(&work), [Some("b".to_owned())]);
        for session in 10..200 {
            work.observe(&event(Started, Some(session), "c"), later);
        }
        assert_eq!(work.projects().len(), MOST_JOBS);
    }
}
