//! The bubble beside the cat that says what a coding agent did.
//!
//! It has a canvas, and on the desktop a window, of its own: its size is not the cat's,
//! and it may need more room than the cat's window has. Everything here is in the cat's
//! canvas pixels, where the art was drawn; [`ORIGIN`] and [`CANVAS`] say which part of
//! that plane the notice's own canvas shows.

use crate::rig::{Placement, Scene, Transform, pop, smooth};
use bongocat_agent_events::{AgentEvent, AgentEventKind, AgentSource};
use std::time::Duration;

/// Room for the bubble with its nudges, and not less than the smallest window at half size.
pub(crate) const ORIGIN: [f32; 2] = [372.0, -60.0];
pub(crate) const CANVAS: [f32; 2] = [320.0, 240.0];
/// Where the tail ends, by the cat's head. The bubble grows away from it.
pub(crate) const TIP: [f32; 2] = [400.0, 124.0];
/// Left, top, right and bottom of the bubble with its tail.
pub(crate) const BODY: [f32; 4] = [388.0, 8.0, 638.0, 134.0];
/// Not one of the cat's parts: its picture is drawn from the event's text.
pub(crate) const PROJECT: &str = "project";
/// Under the agent's name, inside the bubble.
pub(crate) const PROJECT_RECT: [f32; 4] = [463.0, 60.0, 158.0, 28.0];
pub(crate) const PROJECT_FONT: f32 = 21.0;
/// The ink the other writing is drawn with.
pub(crate) const INK: [f32; 4] = [43.0 / 255.0, 36.0 / 255.0, 48.0 / 255.0, 1.0];

pub(crate) fn place(event: &AgentEvent, age: Duration) -> Vec<Placement> {
    let age = age.as_secs_f32();
    let mut scene = Scene::default();
    let size = pop(age / 0.28).max(0.01);
    // A nudge every two seconds, for as long as an answer is awaited.
    let nudge = if event.kind == AgentEventKind::NeedsAttention && (age % 2.0) < 0.45 {
        (age * 34.0).sin() * 3.0
    } else {
        0.0
    };
    let transform = Transform::about(TIP, nudge, [size, size]);
    let shown = |visible: bool| f32::from(visible) * smooth(age / 0.1);
    scene.add("bubble", transform, shown(true));
    for (part, kind) in [
        ("badge_finished", AgentEventKind::Finished),
        ("badge_attention", AgentEventKind::NeedsAttention),
    ] {
        scene.add_text(part, transform, shown(event.kind == kind));
    }
    let named = event.project.is_some();
    let name = if named {
        // Smaller and higher, to leave a line for the project.
        Transform::about([540.0, 55.0], 0.0, [0.84, 0.84])
            .then(Transform::translate(0.0, -14.0))
            .then(transform)
    } else {
        transform
    };
    for (part, source) in [
        ("label_claude", AgentSource::Claude),
        ("label_codex", AgentSource::Codex),
        ("label_t3", AgentSource::T3),
    ] {
        scene.add_text(part, name, shown(event.source == source));
    }
    scene.add_text(PROJECT, transform, shown(named));
    scene.0
}
