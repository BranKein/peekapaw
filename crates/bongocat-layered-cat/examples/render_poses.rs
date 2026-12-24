//! Draw every motion into one contact sheet, without a window or a GPU.
//!
//!     cargo run -p bongocat-layered-cat --example render_poses -- sheet.png [pixels]
//!
//! This is how the art and the rig are looked at together while drawing.

use bongocat_agent_events::{AgentEvent, AgentEventKind, AgentSource};
use bongocat_layered_cat::{CatInput, CompanionSignals, LayeredCat, WindowPointer};
use bongocat_model::{ModelId, ModelPackageLimits, PresetModelCatalog};
use bongocat_render::{KeyPress, KeyPressSet, KeySide, RenderSnapshot};
use image::{Rgba, RgbaImage};
use std::{error::Error, path::Path, time::Duration};

const FRAME: u64 = 16;

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let output = arguments
        .next()
        .ok_or("usage: render_poses <sheet.png> [width of one pose]")?;
    let width: u32 = arguments.next().map_or(Ok(440), |value| value.parse())?;
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/models");
    let model = PresetModelCatalog::open(models, ModelPackageLimits::default())?
        .load(&ModelId::parse("peekapaw")?)?;
    let texture = image::open(model.root().join(&model.index().textures[0].file))?.to_rgba8();
    let height = width * 690 / 660;
    let event = |source, kind| Some(AgentEvent { source, kind });
    let pointer = |x: f32, y: f32| {
        Some(WindowPointer {
            window: [x, y],
            screen: [0.0, 0.0],
        })
    };
    type Script = Box<dyn Fn(u64, &mut CatInput)>;
    let poses: Vec<(Option<AgentEvent>, u64, Script)> = vec![
        (None, 700, Box::new(|_, _| {})),
        (
            None,
            700,
            Box::new(|at, input| {
                let left = at / 110 % 2 == 0;
                let side = if left { KeySide::Left } else { KeySide::Right };
                let mut keys = KeyPressSet::default();
                keys.push(KeyPress::keyboard((at / 110) as u16, side));
                input.key_presses = keys;
                input.gaze = [0.6, -0.4];
            }),
        ),
        (
            None,
            900,
            Box::new(|_, input| input.signals.secure_input = true),
        ),
        (
            event(AgentSource::Claude, AgentEventKind::Finished),
            340,
            Box::new(|_, _| {}),
        ),
        (
            event(AgentSource::Codex, AgentEventKind::NeedsAttention),
            1200,
            Box::new(|_, _| {}),
        ),
        (
            event(AgentSource::T3, AgentEventKind::Finished),
            2200,
            Box::new(|_, _| {}),
        ),
        (
            None,
            320,
            Box::new(move |at, input| {
                input.signals.pointer = pointer(0.45, 0.45);
                input.mouse_left_down = (100..200).contains(&at);
            }),
        ),
        (
            None,
            1900,
            Box::new(move |at, input| {
                let x = 0.45 + 0.2 * (at as f32 / 120.0).sin();
                input.signals.pointer = pointer(x, 0.4);
            }),
        ),
    ];
    let columns = 4;
    let mut sheet = RgbaImage::from_pixel(
        width * columns,
        height * (poses.len() as u32).div_ceil(columns),
        Rgba([118, 148, 190, 255]),
    );
    for (index, (event, duration, script)) in poses.into_iter().enumerate() {
        let mut cat = LayeredCat::load(&model)?;
        let mut at = 0;
        let snapshot = loop {
            // Away from the blink at zero.
            let now = Duration::from_millis(at + 1000);
            if at == 0
                && let Some(event) = event
            {
                cat.notify(event, now);
            }
            let mut input = CatInput {
                signals: CompanionSignals::default(),
                ..CatInput::default()
            };
            script(at, &mut input);
            let snapshot = cat.frame(&input, now);
            if at >= duration {
                break snapshot;
            }
            at += FRAME;
        };
        let index = index as u32;
        draw(
            &mut sheet,
            &texture,
            &snapshot,
            [index % columns * width, index / columns * height],
            width as f32,
        );
    }
    sheet.save(output)?;
    Ok(())
}

/// Rasterize the snapshot's triangles with bilinear sampling, as the GPU does.
fn draw(
    sheet: &mut RgbaImage,
    texture: &RgbaImage,
    snapshot: &RenderSnapshot,
    origin: [u32; 2],
    width: f32,
) {
    let height = width * snapshot.canvas.height / snapshot.canvas.width;
    for drawable in snapshot
        .drawables
        .iter()
        .filter(|drawable| drawable.visible)
    {
        for triangle in drawable.indices.chunks(3) {
            let corners = [0, 1, 2].map(|corner| drawable.vertices[usize::from(triangle[corner])]);
            let points = corners.map(|vertex| {
                [
                    (vertex.position[0] + 0.5) * width,
                    height * 0.5 - vertex.position[1] * width,
                ]
            });
            let area = cross(points[0], points[1], points[2]);
            if area.abs() < f32::EPSILON {
                continue;
            }
            let range = |axis: usize, limit: f32| {
                let low = points.iter().map(|p| p[axis]).fold(f32::MAX, f32::min);
                let high = points.iter().map(|p| p[axis]).fold(f32::MIN, f32::max);
                low.max(0.0) as u32..high.ceil().clamp(0.0, limit.floor()) as u32
            };
            for y in range(1, height) {
                for x in range(0, width) {
                    let at = [x as f32 + 0.5, y as f32 + 0.5];
                    let weights = [
                        cross(points[1], points[2], at) / area,
                        cross(points[2], points[0], at) / area,
                        cross(points[0], points[1], at) / area,
                    ];
                    // Half-open on one side so the shared diagonal is drawn once.
                    if weights[0] < 0.0 || weights[1] < 0.0 || weights[2] < 0.0 {
                        continue;
                    }
                    let uv = |axis: usize| {
                        (0..3)
                            .map(|corner| corners[corner].uv[axis] * weights[corner])
                            .sum::<f32>()
                    };
                    let color = sample(texture, uv(0), 1.0 - uv(1));
                    let alpha = color[3] * drawable.opacity;
                    let pixel = sheet.get_pixel_mut(origin[0] + x, origin[1] + y);
                    for channel in 0..3 {
                        pixel[channel] = (color[channel] * drawable.opacity
                            + f32::from(pixel[channel]) * (1.0 - alpha))
                            as u8;
                    }
                }
            }
        }
    }
}

fn cross(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Premultiplied color in `0..255` with alpha in `0..1`.
fn sample(texture: &RgbaImage, u: f32, v: f32) -> [f32; 4] {
    let x = (u * texture.width() as f32 - 0.5).max(0.0);
    let y = (v * texture.height() as f32 - 0.5).max(0.0);
    let mut color = [0.0; 4];
    for (column, row, weight) in [
        (0, 0, (1.0 - x.fract()) * (1.0 - y.fract())),
        (1, 0, x.fract() * (1.0 - y.fract())),
        (0, 1, (1.0 - x.fract()) * y.fract()),
        (1, 1, x.fract() * y.fract()),
    ] {
        let pixel = texture.get_pixel(
            (x as u32 + column).min(texture.width() - 1),
            (y as u32 + row).min(texture.height() - 1),
        );
        let alpha = f32::from(pixel[3]) / 255.0 * weight;
        for channel in 0..3 {
            color[channel] += f32::from(pixel[channel]) * alpha;
        }
        color[3] += alpha;
    }
    color
}
