//! The layered cat's half of the renderer.

use super::*;
use bongocat_agent_events::AgentEvent;

impl RuntimeRenderer {
    pub(crate) fn notify_agent(&mut self, event: AgentEvent, now: Duration) {
        if let Some(ActiveRenderModel {
            model: RenderModel::Layered(cat),
            ..
        }) = &mut self.active
        {
            cat.notify(event, now);
        }
    }
}

/// Apply the user's model settings to what the cat is told.
pub(crate) fn layered_input(
    input: ModelInputSnapshot,
    signals: CompanionSignals,
    settings: ModelSettings,
) -> CatInput {
    let sign = |mirrored: bool| if mirrored { -1.0 } else { 1.0 };
    CatInput {
        key_presses: input.key_presses,
        mouse_left_down: input.mouse_left_down,
        gaze: if settings.ignore_pointer {
            [0.0; 2]
        } else {
            [
                input.pointer_x * sign(settings.mirror_pointer_tracking_horizontal),
                input.pointer_y * sign(settings.mirror_pointer_tracking_vertical),
            ]
        },
        mirror: settings.mirror,
        signals,
    }
}
