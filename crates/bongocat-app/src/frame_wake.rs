//! Letting the frame source sleep until the runtime has something new.

use async_channel::Receiver;
use async_io::Timer;
use bongocat_runtime::RuntimeClient;
use std::{
    future::{Future, poll_fn},
    pin::{Pin, pin},
    task::Poll,
    time::Duration,
};

/// When the next frame tick is due: at the next change, or after `heartbeat` without one.
pub(crate) struct FrameWake {
    changes: Receiver<()>,
    heartbeat: Duration,
    /// One timer for every wait. Arming one wakes the reactor thread, which is too much
    /// to do for every frame.
    timeout: Timer,
}

impl FrameWake {
    pub(crate) fn new(runtime: &RuntimeClient, heartbeat: Duration) -> Self {
        // One pending wake-up at most: whatever happens before the next tick is one change.
        let (sender, changes) = async_channel::bounded(1);
        runtime.on_change(move || {
            let _ = sender.try_send(());
        });
        Self::listening(changes, heartbeat)
    }

    fn listening(changes: Receiver<()>, heartbeat: Duration) -> Self {
        Self {
            changes,
            heartbeat,
            timeout: Timer::after(heartbeat),
        }
    }

    pub(crate) async fn next(&mut self) {
        let mut change = pin!(self.changes.recv());
        let timeout = &mut self.timeout;
        let mut open = true;
        let timed_out = poll_fn(|cx| {
            // A runtime that is gone announces nothing more, so its error is no change.
            if open && let Poll::Ready(news) = change.as_mut().poll(cx) {
                if news.is_ok() {
                    return Poll::Ready(false);
                }
                open = false;
            }
            Pin::new(&mut *timeout).poll(cx).map(|_| true)
        })
        .await;
        if timed_out {
            timeout.set_after(self.heartbeat);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn a_change_ends_the_wait_and_silence_does_too() {
        let elapsed = |wake: &mut FrameWake| {
            let started = Instant::now();
            async_io::block_on(wake.next());
            started.elapsed()
        };
        let (sender, changes) = async_channel::bounded(1);
        sender.try_send(()).expect("room for one change");
        let mut wake = FrameWake::listening(changes.clone(), Duration::from_secs(5));
        assert!(elapsed(&mut wake) < Duration::from_secs(1));

        let heartbeat = Duration::from_millis(20);
        let mut wake = FrameWake::listening(changes, heartbeat);
        elapsed(&mut wake);
        assert!(elapsed(&mut wake) >= heartbeat / 2);

        // A closed channel must not turn the wait into a busy loop.
        drop(sender);
        elapsed(&mut wake);
        assert!(elapsed(&mut wake) >= heartbeat / 2);
    }
}
