//! The layered cat's half of the renderer.

use super::*;
use bongocat_agent_events::{AgentEvent, ProjectName};
use std::sync::Arc;

impl RuntimeRenderer {
    /// How long nothing new will need drawing if no input arrives.
    pub(crate) fn due_in(&self, now: Duration) -> Duration {
        match &self.active {
            Some(ActiveRenderModel {
                model: RenderModel::Layered(cat),
                ..
            }) => cat.due_in(now),
            _ => Duration::ZERO,
        }
    }

    pub(crate) fn notify_agent(&mut self, event: AgentEvent, now: Duration) {
        if let Some(ActiveRenderModel {
            model: RenderModel::Layered(cat),
            ..
        }) = &mut self.active
        {
            cat.notify(event, now);
        }
    }

    pub(crate) fn preview_agents(&mut self, now: Duration) {
        if let Some(ActiveRenderModel {
            model: RenderModel::Layered(cat),
            ..
        }) = &mut self.active
        {
            cat.preview(now);
        }
    }

    pub(crate) fn set_agent_work(&mut self, projects: Arc<[Option<ProjectName>]>) {
        for active in [&mut self.active, &mut self.pending].into_iter().flatten() {
            if let RenderModel::Layered(cat) = &mut active.model {
                cat.set_work(Arc::clone(&projects));
            }
        }
        self.agent_work = projects;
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
        paws: input.paws,
        mouse_left_down: input.mouse_left_down,
        mouse_left_presses: input.mouse_left_presses,
        other_input: input.mouse_right_down
            || input.stick_left_down
            || input.stick_right_down
            || [
                input.stick_left_x,
                input.stick_left_y,
                input.stick_right_x,
                input.stick_right_y,
            ]
            .iter()
            .any(|axis| axis.abs() > 0.3),
        gaze: if settings.ignore_pointer {
            None
        } else {
            Some([
                sign(settings.mirror_pointer_tracking_horizontal),
                sign(settings.mirror_pointer_tracking_vertical),
            ])
        },
        mirror: settings.mirror,
        settings: settings.cat,
        signals,
    }
}
