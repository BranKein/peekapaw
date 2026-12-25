//! What the renderer is drawing and playing right now.
//!
//! The renderer holds one model and independently timed motion layers. A motion
//! that has finished holds
//! its terminal parameters rather than snapping to the model's defaults, because a
//! model that visibly springs back the instant its motion ends is a model a user
//! would describe as glitching.

use super::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RenderMotionUserDataOccurrence {
    pub(crate) motion: MotionId,
    pub(crate) cycle: u64,
    pub(crate) local_time: Duration,
    pub(crate) value: String,
}

pub(crate) struct RuntimeRenderer {
    pub(crate) producer: RenderProducer,
    pub(crate) model_settings: ModelSettings,
    pub(crate) companion_signals: CompanionSignals,
    /// Kept here, so a cat that is chosen meanwhile knows of it.
    pub(crate) agent_work: Arc<[Option<crate::ProjectName>]>,
    pub(crate) next_model_generation: u64,
    pub(crate) next_transport_sequence: u64,
    pub(crate) active: Option<ActiveRenderModel>,
    pub(crate) pending: Option<ActiveRenderModel>,
}

pub(crate) struct RuntimeRenderBootstrap {
    pub(crate) producer: RenderProducer,
}

/// The two ways a model becomes a `RenderSnapshot`.
#[allow(
    clippy::large_enum_variant,
    reason = "at most two models exist at a time, so the size is never multiplied"
)]
pub(crate) enum RenderModel {
    Live2d(Live2dModel),
    Layered(LayeredCat),
}

impl RenderModel {
    /// The Live2D model, which is the only kind that has clips to play.
    pub(crate) fn live2d(&self) -> Option<&Live2dModel> {
        match self {
            Self::Live2d(model) => Some(model),
            Self::Layered(_) => None,
        }
    }
}

pub(crate) struct ActiveRenderModel {
    pub(crate) model: RenderModel,
    pub(crate) resources: Arc<peekapaw_render::RenderResources>,
    pub(crate) model_generation: u64,
    pub(crate) next_frame_number: u64,
    pub(crate) last_evaluated_at: Option<Duration>,
    pub(crate) motions: Vec<MotionPlayback>,
    pub(crate) expressions: Vec<ExpressionPlayback>,
}

pub(crate) struct MotionPlayback {
    pub(crate) motion: MotionId,
    pub(crate) clip: MotionClip,
    pub(crate) looping: bool,
    pub(crate) started_at: Duration,
    pub(crate) completed: bool,
    pub(crate) fade_out_started_at: Option<Duration>,
    pub(crate) last_event_elapsed: Option<Duration>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MotionStopStatus {
    Fading,
    Finished,
}

pub(crate) struct ExpressionPlayback {
    pub(crate) clip: ExpressionClip,
    pub(crate) started_at: Duration,
    pub(crate) fade_in_completed: bool,
    pub(crate) fade_out_started_at: Option<Duration>,
}
