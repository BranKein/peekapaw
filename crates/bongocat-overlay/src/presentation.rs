//! What the window looks like between frames.
//!
//! The overlay's background, corner radius and opacity are read from one place so
//! that a change to any of them is applied the same way, whether it came from a
//! settings change or from the model switch that also resized the window.

use super::*;

/// What the model may react to besides ordinary input.
///
/// `point` is the pointer in window pixels while the window takes pointer events,
/// and `None` otherwise: a click that passes through belongs to what is beneath.
/// A plugin's control on top of the cat keeps its own clicks.
pub(crate) fn companion_signals(
    point: Option<(f32, f32)>,
    screen: Option<(f64, f64)>,
    window: (f32, f32),
    targets: &OverlayPluginTargets,
) -> CompanionSignals {
    CompanionSignals {
        pointer: point
            .zip(screen)
            .filter(|((x, y), _)| targets.interaction_at(*x, *y).is_none())
            .map(|((x, y), (screen_x, screen_y))| WindowPointer {
                window: [x / window.0.max(1.0), y / window.1.max(1.0)],
                screen: [screen_x, screen_y],
            }),
        secure_input: bongocat_platform::secure_input_is_enabled(),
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
