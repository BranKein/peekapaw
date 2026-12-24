//! Which motion the cat is in, and why.
//!
//! Everything here is a decision about time and facts; nothing here knows where
//! a paw is drawn. `Pose` is ordered by priority, and the highest one that
//! currently applies wins.

use crate::CatInput;
use bongocat_agent_events::{AgentEvent, AgentEventKind};
use std::{collections::VecDeque, time::Duration};

/// What the cat is doing, lowest priority first. Typing is not a pose: a paw
/// that no pose needs keeps following the keyboard.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub enum Pose {
    #[default]
    Idle,
    Petted,
    Clicked,
    AgentFinished,
    AgentNeedsAttention,
    /// First, because a password must not wait for a reaction to end.
    CoveringEyes,
}

/// A process that forgets to turn secure input off must not leave the cat
/// hiding forever. The pose comes back only after the signal has been off.
pub(crate) const COVER_LIMIT: Duration = Duration::from_secs(30);
pub(crate) const CLICK_DURATION: Duration = Duration::from_millis(750);
const FINISHED_DURATION: Duration = Duration::from_secs(5);
const ATTENTION_DURATION: Duration = Duration::from_secs(12);
/// A press held longer, or moved further, is a window drag.
const CLICK_MAXIMUM_PRESS: Duration = Duration::from_millis(400);
/// The pointer may be one frame old when the press arrives, so this also has to
/// fit the last bit of a hand coming to rest.
const CLICK_MAXIMUM_TRAVEL: f64 = 12.0;
const MAXIMUM_WAITING_EVENTS: usize = 4;
/// Canvas pixels stroked over the head before it counts as petting.
const PET_STROKE: f32 = 150.0;
const PET_LINGER: Duration = Duration::from_millis(1200);

#[derive(Clone, Copy, Debug)]
struct Press {
    at: Duration,
    screen: [f64; 2],
}

#[derive(Clone, Copy, Debug, Default)]
struct Stroke {
    last_x: f32,
    direction: f32,
    length: f32,
    /// A pointer merely passing over the head never turns around.
    turned: bool,
    last_moved: Duration,
}

#[derive(Debug, Default)]
pub(crate) struct Motion {
    covering_since: Option<Duration>,
    showing: Option<(AgentEvent, Duration)>,
    waiting: VecDeque<AgentEvent>,
    mouse_was_down: bool,
    press: Option<Press>,
    clicked_at: Option<Duration>,
    stroke: Option<Stroke>,
}

impl Motion {
    pub(crate) fn notify(&mut self, event: AgentEvent, now: Duration) {
        let shows_now = self.showing.is_none_or(|(current, _)| {
            current.kind == AgentEventKind::Finished && event.kind == AgentEventKind::NeedsAttention
        });
        if shows_now {
            self.showing = Some((event, now));
            return;
        }
        if self.waiting.len() == MAXIMUM_WAITING_EVENTS {
            self.waiting.pop_front();
        }
        self.waiting.push_back(event);
    }

    pub(crate) fn update(&mut self, input: &CatInput, now: Duration) -> Pose {
        if input.signals.secure_input {
            self.covering_since.get_or_insert(now);
        } else {
            self.covering_since = None;
        }
        self.advance_events(now);
        self.track_click(input, now);
        self.track_stroke(input, now);

        if self
            .covering_since
            .is_some_and(|since| now.saturating_sub(since) < COVER_LIMIT)
        {
            Pose::CoveringEyes
        } else if let Some((event, _)) = self.showing {
            match event.kind {
                AgentEventKind::Finished => Pose::AgentFinished,
                AgentEventKind::NeedsAttention => Pose::AgentNeedsAttention,
            }
        } else if self.click_age(now).is_some() {
            Pose::Clicked
        } else if self.stroke.is_some_and(|stroke| {
            stroke.turned
                && stroke.length >= PET_STROKE
                && now.saturating_sub(stroke.last_moved) < PET_LINGER
        }) {
            Pose::Petted
        } else {
            Pose::Idle
        }
    }

    /// The event in the speech bubble and how long it has been there. The bubble
    /// stays readable while the paws cover the eyes.
    pub(crate) fn event(&self, now: Duration) -> Option<(AgentEvent, Duration)> {
        self.showing
            .map(|(event, since)| (event, now.saturating_sub(since)))
    }

    pub(crate) fn click_age(&self, now: Duration) -> Option<Duration> {
        self.clicked_at
            .map(|at| now.saturating_sub(at))
            .filter(|age| *age < CLICK_DURATION)
    }

    fn advance_events(&mut self, now: Duration) {
        let expired = self.showing.is_some_and(|(event, since)| {
            let duration = match event.kind {
                AgentEventKind::Finished => FINISHED_DURATION,
                AgentEventKind::NeedsAttention => ATTENTION_DURATION,
            };
            now.saturating_sub(since) >= duration
        });
        if expired {
            self.showing = self.waiting.pop_front().map(|event| (event, now));
        }
    }

    // shortcut: the pointer is compared with the window's box, so a click on
    // another window lying over the cat also counts; use the native window's own
    // mouse messages if that is ever noticed.
    fn track_click(&mut self, input: &CatInput, now: Duration) {
        let down = input.mouse_left_down;
        let over = input.pointer_on_canvas().is_some_and(over_cat);
        if down && !self.mouse_was_down {
            self.press = input.signals.pointer.filter(|_| over).map(|pointer| Press {
                at: now,
                screen: pointer.screen,
            });
        } else if !down && self.mouse_was_down {
            let clicked =
                self.press
                    .take()
                    .zip(input.signals.pointer)
                    .is_some_and(|(press, pointer)| {
                        now.saturating_sub(press.at) <= CLICK_MAXIMUM_PRESS
                            && (pointer.screen[0] - press.screen[0])
                                .hypot(pointer.screen[1] - press.screen[1])
                                <= CLICK_MAXIMUM_TRAVEL
                    });
            if clicked {
                self.clicked_at = Some(now);
                // A click also acknowledges the event the cat is showing.
                self.showing = self.waiting.pop_front().map(|event| (event, now));
            }
        }
        self.mouse_was_down = down;
    }

    fn track_stroke(&mut self, input: &CatInput, now: Duration) {
        let Some([x, _]) = input
            .pointer_on_canvas()
            .filter(|point| !input.mouse_left_down && over_head(*point))
        else {
            // Petting ends by itself, so a pointer that slips off keeps the glow.
            if self
                .stroke
                .is_some_and(|stroke| now.saturating_sub(stroke.last_moved) >= PET_LINGER)
            {
                self.stroke = None;
            }
            return;
        };
        let stroke = self.stroke.get_or_insert(Stroke {
            last_x: x,
            last_moved: now,
            ..Stroke::default()
        });
        if now.saturating_sub(stroke.last_moved) >= PET_LINGER {
            stroke.length = 0.0;
            stroke.turned = false;
        }
        let moved = x - stroke.last_x;
        // Below this a resting hand would count as stroking.
        if moved.abs() < 2.0 {
            return;
        }
        if stroke.direction * moved < 0.0 {
            stroke.turned = true;
        }
        stroke.direction = moved.signum();
        stroke.length += moved.abs();
        stroke.last_x = x;
        stroke.last_moved = now;
    }
}

fn inside(point: [f32; 2], center: [f32; 2], radius: [f32; 2]) -> bool {
    let x = (point[0] - center[0]) / radius[0];
    let y = (point[1] - center[1]) / radius[1];
    x * x + y * y <= 1.0
}

fn over_head(point: [f32; 2]) -> bool {
    inside(point, [300.0, 300.0], [215.0, 185.0])
}

fn over_cat(point: [f32; 2]) -> bool {
    over_head(point) || ((86.0..=514.0).contains(&point[0]) && point[1] >= 440.0)
}
