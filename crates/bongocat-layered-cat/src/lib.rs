//! The layered cat: flat parts from one texture, moved by code.
//!
//! It produces the same `RenderSnapshot` a Live2D model does — textured meshes
//! in model space — so the Metal and D3D11 renderers draw it without knowing
//! which kind of model they were given (ADR-0101).
//!
//! `motion` decides what the cat is doing, `rig` where that puts each part, and
//! this file loads the parts and turns placements into meshes.

#![forbid(unsafe_code)]

mod motion;
mod rig;
#[cfg(test)]
mod tests;

pub use motion::Pose;

use bongocat_agent_events::AgentEvent;
use bongocat_live2d_render::prepare_render_resources;
use bongocat_model::CommittedModel;
use bongocat_render::{
    BlendMode, CanvasInfo, DrawableDynamicFlags, DrawableId, DrawableSnapshot, KeyPress,
    KeyPressSet, KeySide, ModelBounds, RenderResources, RenderSnapshot, TextureId, Vertex,
};
use motion::Motion;
use rig::{Placement, Rig};
use serde::Deserialize;
use std::{collections::BTreeMap, fs, sync::Arc, time::Duration};

const LAYERS_VERSION: u32 = 1;
const MAXIMUM_LAYERS_BYTES: u64 = 64 * 1024;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct LayeredCatError(String);

/// What the overlay window sees that ordinary input events do not carry.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CompanionSignals {
    /// The pointer, while the window would receive its events. A window that
    /// passes clicks through does not react to them either.
    pub pointer: Option<WindowPointer>,
    /// The operating system is protecting keyboard entry, as it does for a
    /// password field. It says nothing about what is typed.
    pub secure_input: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowPointer {
    /// Position in the window box, `0..1` from its top-left corner.
    pub window: [f32; 2],
    /// Position on the desktop, which unlike `window` moves during a window drag.
    pub screen: [f64; 2],
}

/// One frame's input, already filtered by the user's model settings.
#[derive(Clone, Copy, Debug, Default)]
pub struct CatInput {
    pub key_presses: KeyPressSet,
    pub mouse_left_down: bool,
    /// Where the pointer is on the desktop, `-1..1` with up positive.
    pub gaze: [f32; 2],
    pub mirror: bool,
    pub signals: CompanionSignals,
}

impl CatInput {
    fn pointer_on_canvas(&self) -> Option<[f32; 2]> {
        let [x, y] = self.signals.pointer?.window;
        let x = if self.mirror { 1.0 - x } else { x };
        Some([x * rig::CANVAS[0], y * rig::CANVAS[1]])
    }

    /// The newest key each paw is holding.
    fn latest_press(&self, side: KeySide) -> Option<KeyPress> {
        self.key_presses
            .iter()
            .filter(|press| press.side == side)
            .last()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Layers {
    version: u32,
    canvas: [f32; 2],
    parts: BTreeMap<String, Part>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    /// Left, top, width and height on the canvas.
    rect: [f32; 4],
    /// Left, top, width and height in the texture.
    atlas: [f32; 4],
}

pub struct LayeredCat {
    resources: Arc<RenderResources>,
    parts: BTreeMap<String, Part>,
    texture_size: [f32; 2],
    motion: Motion,
    rig: Rig,
}

impl LayeredCat {
    pub fn load(model: &CommittedModel) -> Result<Self, LayeredCatError> {
        let resources =
            prepare_render_resources(model).map_err(|error| LayeredCatError(error.to_string()))?;
        let [texture] = resources.textures.as_slice() else {
            return Err(LayeredCatError("a layered cat has one texture".to_owned()));
        };
        let texture_size = [texture.width as f32, texture.height as f32];
        let path = model.root().join(&model.index().moc);
        let bytes = fs::metadata(&path)
            .and_then(|metadata| {
                if metadata.len() > MAXIMUM_LAYERS_BYTES {
                    return Err(std::io::Error::other("layer list is too large"));
                }
                fs::read(&path)
            })
            .map_err(|error| LayeredCatError(format!("read layer list: {error}")))?;
        Ok(Self {
            parts: parse_layers(&bytes, texture_size)?,
            resources: Arc::new(resources),
            texture_size,
            motion: Motion::default(),
            rig: Rig::default(),
        })
    }

    pub fn render_resources(&self) -> Arc<RenderResources> {
        Arc::clone(&self.resources)
    }

    pub fn notify(&mut self, event: AgentEvent, now: Duration) {
        self.motion.notify(event, now);
    }

    /// Advance the cat to `now` and draw it.
    pub fn frame(&mut self, input: &CatInput, now: Duration) -> RenderSnapshot {
        let pose = self.motion.update(input, now);
        let placements = self.rig.place(
            pose,
            input,
            self.motion.event(now),
            self.motion.click_age(now),
            now,
        );
        let canvas = CanvasInfo {
            width: rig::CANVAS[0],
            height: rig::CANVAS[1],
            origin_x: rig::CANVAS[0] * 0.5,
            origin_y: rig::CANVAS[1] * 0.5,
            pixels_per_unit: rig::CANVAS[0],
        };
        RenderSnapshot {
            canvas,
            bounds: ModelBounds::from_canvas(canvas),
            active_keys: Vec::new(),
            model_opacity: 1.0,
            mirror_horizontal: input.mirror,
            drawables: placements
                .iter()
                .enumerate()
                .map(|(index, placement)| self.drawable(index, placement, input.mirror))
                .collect(),
        }
    }

    fn drawable(&self, index: usize, placement: &Placement, mirror: bool) -> DrawableSnapshot {
        let part = self.parts[placement.part];
        let [left, top, width, height] = part.rect;
        let [atlas_x, atlas_y, atlas_width, atlas_height] = part.atlas;
        let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        // Writing must stay readable when the whole cat is mirrored.
        let flip = mirror && placement.is_text;
        DrawableSnapshot {
            id: DrawableId::new(index),
            dynamic_flags: DrawableDynamicFlags {
                visibility_changed: true,
                opacity_changed: true,
                draw_order_changed: true,
                render_order_changed: true,
                vertex_positions_changed: true,
                blend_color_changed: false,
            },
            render_order: placement.order,
            visible: placement.opacity > 0.0,
            texture_id: TextureId::new(0),
            opacity: placement.opacity.clamp(0.0, 1.0),
            blend_mode: BlendMode::Normal,
            double_sided: true,
            inverted_mask: false,
            multiply_color: [1.0; 4],
            screen_color: [0.0; 4],
            masks: Vec::new(),
            vertices: corners
                .into_iter()
                .map(|[u, v]: [f32; 2]| {
                    let [x, y] = placement
                        .transform
                        .apply([left + u * width, top + v * height]);
                    let u = if flip { 1.0 - u } else { u };
                    Vertex {
                        position: [
                            (x - rig::CANVAS[0] * 0.5) / rig::CANVAS[0],
                            (rig::CANVAS[1] * 0.5 - y) / rig::CANVAS[0],
                        ],
                        uv: [
                            (atlas_x + u * atlas_width) / self.texture_size[0],
                            1.0 - (atlas_y + v * atlas_height) / self.texture_size[1],
                        ],
                    }
                })
                .collect(),
            indices: vec![0, 1, 2, 0, 2, 3],
        }
    }
}

fn parse_layers(
    bytes: &[u8],
    texture_size: [f32; 2],
) -> Result<BTreeMap<String, Part>, LayeredCatError> {
    let layers: Layers = serde_json::from_slice(bytes)
        .map_err(|error| LayeredCatError(format!("layer list is invalid: {error}")))?;
    if layers.version != LAYERS_VERSION || layers.canvas != rig::CANVAS {
        return Err(LayeredCatError(
            "layer list is for another version of the cat".to_owned(),
        ));
    }
    for name in rig::PARTS {
        let part = layers
            .parts
            .get(name)
            .ok_or_else(|| LayeredCatError(format!("layer list has no {name:?}")))?;
        let [x, y, width, height] = part.atlas;
        let inside = x >= 0.0
            && y >= 0.0
            && width > 0.0
            && height > 0.0
            && x + width <= texture_size[0]
            && y + height <= texture_size[1];
        if !inside || part.rect.iter().any(|value| !value.is_finite()) {
            return Err(LayeredCatError(format!("layer {name:?} is out of bounds")));
        }
    }
    Ok(layers.parts)
}
