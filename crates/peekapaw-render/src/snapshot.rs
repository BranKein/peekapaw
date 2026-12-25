//! What one frame of a model contains.
//!
//! This is the boundary the renderer reads. Nothing above it holds a Cubism
//! pointer, which is what lets a snapshot be compared, asserted on, and sent across
//! a channel without a GPU in the picture. The dynamic flags say which parts of a
//! drawable changed, so a renderer can skip re-uploading a part that did not.

use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlendMode {
    Normal,
    Additive,
    Multiplicative,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrawableSnapshot {
    pub id: DrawableId,
    pub dynamic_flags: DrawableDynamicFlags,
    pub render_order: i32,
    pub visible: bool,
    pub texture_id: TextureId,
    pub opacity: f32,
    pub blend_mode: BlendMode,
    pub double_sided: bool,
    pub inverted_mask: bool,
    pub multiply_color: [f32; 4],
    pub screen_color: [f32; 4],
    pub masks: Vec<DrawableId>,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
}

/// Per-frame changes reported by Cubism for one drawable.
///
/// Renderers use these flags to avoid rewriting GPU buffers whose source data
/// did not change during the current Core update.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DrawableDynamicFlags {
    pub visibility_changed: bool,
    pub opacity_changed: bool,
    pub draw_order_changed: bool,
    pub render_order_changed: bool,
    pub vertex_positions_changed: bool,
    pub blend_color_changed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RenderSnapshot {
    pub canvas: CanvasInfo,
    pub bounds: ModelBounds,
    pub active_keys: Vec<KeyOverlay>,
    pub model_opacity: f32,
    pub mirror_horizontal: bool,
    /// Texts for the drawables with [`TextureId::label`], in that order.
    pub labels: Vec<TextLabel>,
    pub drawables: Vec<DrawableSnapshot>,
    /// Whether the model can leave its seat, or else has to fade.
    pub can_walk: bool,
    /// Shown beside the model, in a window of its own.
    pub notice: Option<Notice>,
}

/// A picture that points at the model and has a size of its own.
///
/// Lengths are shares of a canvas, from its left and its top.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    /// Its size, where `100` is that of a model at its default size.
    pub scale_percent: u16,
    /// Where on the model's canvas, as shown, it points from the right and from the left.
    pub anchors: [[f32; 2]; 2],
    /// The point of its own canvas that goes there, when it stands on the right.
    pub tip: [f32; 2],
    /// Left, top, right and bottom of what must stay on the screen, likewise.
    pub body: [f32; 4],
    /// Whether it stands on the left of the model if there is room.
    pub prefers_left: bool,
    /// The picture for the right side of the model, and for the left. The second is
    /// the first mirrored, with readable writing.
    pub sides: [Arc<RenderSnapshot>; 2],
}

/// One line of white text, which its drawable colours. A renderer draws it
/// once for the size it is shown at, and again when either changes.
#[derive(Clone, PartialEq)]
pub struct TextLabel {
    pub text: Arc<str>,
    /// Its size on the canvas, in canvas pixels. Longer text ends in an ellipsis.
    pub width: f32,
    pub height: f32,
    pub font_size: f32,
    /// Where it stands if there is room: `0` on the left, `1` on the right.
    pub align: f32,
}

impl fmt::Debug for TextLabel {
    /// The text is the user's and may not reach a log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("TextLabel").finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct KeyAssetId(pub(crate) usize);

impl KeyAssetId {
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    pub const fn index(self) -> usize {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KeyOverlay {
    pub asset_id: KeyAssetId,
    pub side: KeySide,
}
