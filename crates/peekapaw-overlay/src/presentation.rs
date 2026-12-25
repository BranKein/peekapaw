//! What the window looks like between frames.
//!
//! The overlay's background, corner radius and opacity are read from one place so
//! that a change to any of them is applied the same way, whether it came from a
//! settings change or from the model switch that also resized the window.

use super::*;

/// What the model may react to besides ordinary input.
///
/// `point` is the pointer in window pixels. `takes_pointer` is false while the
/// window passes clicks through or is hidden: a click then belongs to what is
/// beneath, though the model may still look at the pointer. A plugin's control
/// on top of the cat keeps its own clicks.
pub(crate) fn companion_signals(
    point: Option<(f32, f32)>,
    screen: Option<(f64, f64)>,
    window: (f32, f32),
    window_origin: [i32; 2],
    takes_pointer: bool,
    targets: &OverlayPluginTargets,
    outing: Outing,
) -> CompanionSignals {
    CompanionSignals {
        pointer: point.filter(|_| outing == Outing::Home).zip(screen).map(
            |((x, y), (screen_x, screen_y))| WindowPointer {
                window: [x / window.0.max(1.0), y / window.1.max(1.0)],
                screen: [screen_x, screen_y],
                window_origin,
                reachable: takes_pointer && targets.interaction_at(x, y).is_none(),
            },
        ),
        secure_input: peekapaw_platform::secure_input_is_enabled(),
        outing,
    }
}

#[derive(Default)]
pub(crate) struct OverlayPresentationState {
    pub(crate) has_presented_frame: bool,
}

impl OverlayPresentationState {
    pub(crate) fn record_presented_frame(&mut self) {
        self.has_presented_frame = true;
    }

    pub(crate) fn require_presented_frame(&self) -> Result<(), OverlayError> {
        if !self.has_presented_frame {
            return Err(OverlayError::new(
                "overlay cannot become visible before its first presented frame",
            ));
        }
        Ok(())
    }
}
