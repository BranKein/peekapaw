//! Where the model covers its window, so a click beside it reaches the window behind.
//!
//! Neither system does this for a window the GPU draws: it takes the clicks on its
//! transparent parts as well. The sessions ask this once a frame, for one point, and
//! let the window pass the pointer on where nothing is drawn.

use peekapaw_render::{ModelBounds, RenderSnapshot, TextureId, Vertex};
use std::collections::BTreeMap;

/// Pixels of a picture that share one bit, along each side.
const BLOCK: u32 = 8;
/// Fainter pixels, such as a shadow's edge, are nothing to click on.
const LEAST_ALPHA: u8 = 48;
const LEAST_OPACITY: f32 = 0.1;

/// Which parts of a picture show something.
#[derive(Debug, Default)]
pub(crate) struct Coverage {
    columns: usize,
    rows: usize,
    blocks: Vec<bool>,
}

impl Coverage {
    pub(crate) fn of(image: &image::RgbaImage) -> Self {
        let columns = image.width().div_ceil(BLOCK) as usize;
        let rows = image.height().div_ceil(BLOCK) as usize;
        let mut blocks = vec![false; columns * rows];
        for (x, y, pixel) in image.enumerate_pixels() {
            blocks[(y / BLOCK) as usize * columns + (x / BLOCK) as usize] |=
                pixel[3] >= LEAST_ALPHA;
        }
        Self {
            columns,
            rows,
            blocks,
        }
    }

    /// `u` and `v` are shares of the picture, from its left and its bottom.
    fn shows(&self, [u, v]: [f32; 2]) -> bool {
        let index = |share: f32, count: usize| {
            ((share.clamp(0.0, 1.0) * count as f32) as usize).min(count.saturating_sub(1))
        };
        let block = index(1.0 - v, self.rows) * self.columns + index(u, self.columns);
        self.blocks.get(block).copied().unwrap_or(false)
    }
}

/// The pictures of the model a renderer currently shows.
#[derive(Debug, Default)]
pub(crate) struct Shape {
    pub(crate) textures: BTreeMap<TextureId, Coverage>,
    pub(crate) background: Option<Coverage>,
}

impl Shape {
    /// Whether something is drawn at a point of the window, given as shares of its
    /// width and height from the top left.
    pub(crate) fn covers(&self, snapshot: &RenderSnapshot, [x, y]: [f32; 2]) -> bool {
        let x = if snapshot.mirror_horizontal {
            1.0 - x
        } else {
            x
        };
        let y = 1.0 - y;
        let background = self.background.as_ref();
        if background.is_some_and(|background| background.shows([x, y])) {
            return true;
        }
        let ModelBounds { min_x, min_y, .. } = snapshot.bounds;
        let point = [
            min_x + x * snapshot.bounds.width(),
            min_y + y * snapshot.bounds.height(),
        ];
        let drawn = snapshot
            .drawables
            .iter()
            .filter(|drawable| drawable.visible && drawable.opacity >= LEAST_OPACITY);
        drawn.into_iter().any(|drawable| {
            self.textures
                .get(&drawable.texture_id)
                .is_some_and(|coverage| {
                    drawable.indices.chunks_exact(3).any(|corners| {
                        let corner = |index: usize| {
                            drawable.vertices.get(usize::from(corners[index])).copied()
                        };
                        let (Some(a), Some(b), Some(c)) = (corner(0), corner(1), corner(2)) else {
                            return false;
                        };
                        uv_at(point, [a, b, c]).is_some_and(|uv| coverage.shows(uv))
                    })
                })
        })
    }
}

/// The texture coordinates at `point`, if it is inside the triangle.
fn uv_at(point: [f32; 2], [a, b, c]: [Vertex; 3]) -> Option<[f32; 2]> {
    let cross = |from: [f32; 2], to: [f32; 2], at: [f32; 2]| {
        (to[0] - from[0]) * (at[1] - from[1]) - (to[1] - from[1]) * (at[0] - from[0])
    };
    let area = cross(a.position, b.position, c.position);
    let shares = [
        cross(b.position, c.position, point) / area,
        cross(c.position, a.position, point) / area,
        cross(a.position, b.position, point) / area,
    ];
    // A triangle without an area divides by zero, which is in no range.
    shares
        .iter()
        .all(|share| (0.0..=1.0).contains(share))
        .then(|| {
            [0, 1].map(|axis| {
                a.uv[axis] * shares[0] + b.uv[axis] * shares[1] + c.uv[axis] * shares[2]
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use peekapaw_render::{
        BlendMode, CanvasInfo, DrawableDynamicFlags, DrawableId, DrawableSnapshot,
    };

    /// The left half of a picture is drawn; its quad fills the canvas' upper half.
    fn half() -> (Shape, RenderSnapshot) {
        let image = image::RgbaImage::from_fn(64, 64, |x, _| {
            image::Rgba([9, 9, 9, if x < 32 { 255 } else { 20 }])
        });
        let canvas = CanvasInfo {
            width: 200.0,
            height: 100.0,
            origin_x: 100.0,
            origin_y: 50.0,
            pixels_per_unit: 100.0,
        };
        let vertex = |x: f32, y: f32| Vertex {
            position: [x * 2.0 - 1.0, y * 0.5],
            uv: [x, y],
        };
        let drawable = DrawableSnapshot {
            id: DrawableId::new(0),
            dynamic_flags: DrawableDynamicFlags::default(),
            render_order: 0,
            visible: true,
            texture_id: TextureId::new(0),
            opacity: 1.0,
            blend_mode: BlendMode::Normal,
            double_sided: true,
            inverted_mask: false,
            multiply_color: [1.0; 4],
            screen_color: [0.0; 4],
            masks: Vec::new(),
            vertices: vec![
                vertex(0.0, 0.0),
                vertex(1.0, 0.0),
                vertex(1.0, 1.0),
                vertex(0.0, 1.0),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
        };
        let shape = Shape {
            textures: [(TextureId::new(0), Coverage::of(&image))].into(),
            background: None,
        };
        let snapshot = RenderSnapshot {
            canvas,
            bounds: ModelBounds::from_canvas(canvas),
            active_keys: Vec::new(),
            model_opacity: 1.0,
            mirror_horizontal: false,
            labels: Vec::new(),
            drawables: vec![drawable],
            can_walk: false,
            notice: None,
        };
        (shape, snapshot)
    }

    #[test]
    fn only_what_is_drawn_takes_the_pointer() {
        let (mut shape, mut snapshot) = half();
        let at = |shape: &Shape, snapshot: &RenderSnapshot| {
            [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]]
                .map(|point| shape.covers(snapshot, point))
        };
        assert_eq!(at(&shape, &snapshot), [true, false, false, false]);
        snapshot.mirror_horizontal = true;
        assert_eq!(at(&shape, &snapshot), [false, true, false, false]);
        snapshot.drawables[0].opacity = 0.0;
        assert_eq!(at(&shape, &snapshot), [false; 4]);
        snapshot.drawables[0].opacity = 1.0;
        snapshot.drawables[0].visible = false;
        assert_eq!(at(&shape, &snapshot), [false; 4]);
        // A desk fills its canvas.
        let desk = image::RgbaImage::from_pixel(8, 8, image::Rgba([1, 1, 1, 255]));
        shape.background = Some(Coverage::of(&desk));
        assert_eq!(at(&shape, &snapshot), [true; 4]);
    }

    #[test]
    fn a_flat_triangle_and_an_unknown_picture_cover_nothing() {
        let (mut shape, mut snapshot) = half();
        snapshot.drawables[0].indices = vec![0, 0, 1];
        assert!(!shape.covers(&snapshot, [0.25, 0.25]));
        snapshot.drawables[0].indices = vec![0, 2, 3];
        assert!(shape.covers(&snapshot, [0.1, 0.1]));
        shape.textures.clear();
        assert!(!shape.covers(&snapshot, [0.1, 0.1]));
    }
}
