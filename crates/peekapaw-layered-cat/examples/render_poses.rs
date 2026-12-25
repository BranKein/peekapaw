//! Draw every motion of every cat into one contact sheet, without a window or a
//! GPU.
//!
//!     cargo run -p peekapaw-layered-cat --example render_poses -- \
//!         sheet.png [pixels per cat] [background as rrggbb] [first,row,numbers]
//!
//! This is how the art and the rig are looked at together while drawing.

use image::{Rgba, RgbaImage};
use peekapaw_agent_events::{AgentEvent, AgentEventKind, AgentSource};
use peekapaw_layered_cat::{
    CatInput, LayeredCat, LayeredCatError, Outing, PawInput, Peek, Pose, WindowPointer,
};
use peekapaw_model::{ModelId, ModelPackageLimits, PresetModelCatalog};
use peekapaw_render::RenderSnapshot;
use std::{error::Error, io::Write as _, path::Path, time::Duration};

const FRAME: u64 = 16;
const CATS: [&str; 5] = ["grey", "calico", "tuxedo", "siamese", "cheese"];

/// What happens to the cat, by the time since the scene began.
type Script = fn(u64, &mut CatInput);

struct Scene {
    name: &'static str,
    event: Option<AgentEvent>,
    script: Script,
    /// What the cat has come to by itself when the scene begins, if anything.
    after: Option<Pose>,
    /// The moment to draw.
    at: u64,
    /// The variant it must be of, as the cat calls it, or nothing.
    activity: &'static str,
}

fn point(input: &mut CatInput, x: f32, y: f32) {
    input.signals.pointer = Some(WindowPointer {
        window: [x / 640.0, y / 620.0],
        screen: [f64::from(x), f64::from(y)],
        window_origin: [0, 0],
        reachable: true,
    });
}

fn still(_: u64, _: &mut CatInput) {}

fn typing(at: u64, input: &mut CatInput) {
    let presses = at / 110 + 1;
    input.paws = [presses.div_ceil(2), presses / 2].map(|presses| PawInput {
        presses,
        held: false,
    });
    input.paws[usize::from(presses.is_multiple_of(2))].held = true;
}

/// A pointer wiggling about this place.
fn wiggle(at: u64, input: &mut CatInput, x: f32, y: f32) {
    let sway = (at as f32 / 60.0).sin() * 20.0;
    point(input, x + sway, y - sway);
}

/// Slowly, so that it is nothing to bat at.
fn rest(at: u64, input: &mut CatInput, x: f32, y: f32) {
    point(input, x + 0.01 * at as f32 / 16.0, y);
}

fn petting(at: u64, input: &mut CatInput) {
    point(input, 300.0 + 70.0 * (at as f32 / 120.0).sin(), 170.0);
}

fn clicking(at: u64, input: &mut CatInput) {
    point(input, 300.0, 200.0);
    input.mouse_left_down = (100..200).contains(&at);
}

fn lifting(at: u64, input: &mut CatInput) {
    point(input, 300.0, 300.0);
    input.mouse_left_down = true;
    if let Some(pointer) = &mut input.signals.pointer {
        pointer.window_origin[0] = (at / 8) as i32;
        pointer.screen[0] += at as f64 / 8.0;
    }
}

fn far_pointer(at: u64, input: &mut CatInput) {
    point(input, -500.0 + (at as f32 / 200.0).sin() * 220.0, 420.0);
}

/// A click every quarter of a second, for three seconds.
fn pestering(at: u64, input: &mut CatInput) {
    point(input, 300.0, 330.0);
    input.mouse_left_down = at < 3_000 && at % 250 < 100;
}

fn waking(at: u64, input: &mut CatInput) {
    input.other_input = at < FRAME;
}

/// Walks on the spot, so that all of it can be seen.
fn walking(at: u64, input: &mut CatInput, up: f32, facing: f32) {
    input.signals.outing = Outing::Walking {
        up,
        facing,
        strides: at as f32 / 600.0,
        shift: 0.0,
    };
}

fn peeking(input: &mut CatInput, peek: Peek, side: f32, out: f32) {
    input.signals.outing = Outing::Peeking { peek, side, out };
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = std::env::args().skip(1);
    let output = arguments
        .next()
        .ok_or("usage: render_poses <sheet.png> [pixels per cat] [rrggbb] [rows]")?;
    let width: u32 = arguments.next().map_or(Ok(320), |value| value.parse())?;
    let background = arguments
        .next()
        .map_or(Ok(0x7694be), |value| u32::from_str_radix(&value, 16))?
        .to_be_bytes();
    let rows = arguments
        .next()
        .map(|rows| {
            rows.split(',')
                .map(str::parse::<usize>)
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?;

    let event = |source, kind| {
        Some(AgentEvent {
            source,
            kind,
            project: None,
            session: None,
        })
    };
    let finished = event(AgentSource::Claude, AgentEventKind::Finished);
    let waiting = event(AgentSource::Codex, AgentEventKind::NeedsAttention);
    let scene = |name, script, at| Scene {
        name,
        event: None,
        script,
        after: None,
        at,
        activity: "",
    };
    let upright = Some(Pose::SleepingUpright);
    let loaf = Some(Pose::SleepingLoaf);
    let mut scenes = vec![
        scene("idle", still as Script, 700),
        scene("typing", typing, 700),
        scene(
            "password",
            |_, input| input.signals.secure_input = true,
            900,
        ),
        Scene {
            event: finished,
            ..scene("agent finished", still, 340)
        },
        Scene {
            event: waiting.clone(),
            ..scene("agent needs attention", still, 1300)
        },
        scene("click", clicking, 340),
        scene("petting", petting, 1900),
        scene("batting", |at, input| wiggle(at, input, 440.0, 230.0), 850),
        scene("batting", |at, input| wiggle(at, input, 150.0, 260.0), 850),
        scene("lifted", lifting, 900),
        Scene {
            event: waiting,
            ..scene("lifted with an event", lifting, 900)
        },
        scene("hand on mouse", far_pointer, 1200),
        Scene {
            after: upright,
            ..scene("sleeping upright", still, 6000)
        },
        Scene {
            after: loaf,
            ..scene("sleeping loaf", still, 6000)
        },
    ];
    for at in [16, 96, 160, 224, 288, 352, 480, 640, 800, 912, 1100] {
        for after in [upright, loaf] {
            scenes.push(Scene {
                after,
                ..scene("waking", waking, at)
            });
        }
    }
    let more: [(&str, Option<Pose>, Script, u64); 12] = [
        (
            "batting above",
            None,
            |at, input| wiggle(at, input, 420.0, 170.0),
            850,
        ),
        (
            "batting far",
            None,
            |at, input| wiggle(at, input, 540.0, 330.0),
            850,
        ),
        (
            "batting level",
            None,
            |at, input| wiggle(at, input, 120.0, 372.0),
            850,
        ),
        (
            "batting low",
            None,
            |at, input| wiggle(at, input, 450.0, 480.0),
            850,
        ),
        (
            "batting under",
            None,
            |at, input| wiggle(at, input, 225.0, 520.0),
            850,
        ),
        (
            "starting to bat",
            None,
            |at, input| wiggle(at, input, 150.0, 260.0),
            480,
        ),
        ("yawning", Some(Pose::Yawning), still, 1100),
        ("licking a paw", Some(Pose::Grooming), still, 800),
        ("wiping its face", Some(Pose::Grooming), still, 1700),
        ("wiping its face", Some(Pose::Grooming), still, 2150),
        ("kneading", None, petting, 4400),
        ("kneading", None, petting, 4950),
    ];
    for at in [3320, 3336, 3352, 3448, 3480] {
        scenes.push(scene("blinking", still, at));
    }
    for (name, after, script, at) in more {
        scenes.push(Scene {
            after,
            ..scene(name, script, at)
        });
    }
    let bat: [(&str, Script); 2] = [
        ("right", |at, input| wiggle(at, input, 405.0, 270.0)),
        ("left", |at, input| wiggle(at, input, 200.0, 290.0)),
    ];
    for (name, script) in bat {
        for (activity, moments) in [
            ("Batting Tap", [560, 800]),
            ("Batting DoubleTap", [640, 940]),
            ("Batting Swat", [560, 860]),
            ("Batting Catch", [560, 1000]),
        ] {
            for at in moments {
                scenes.push(Scene {
                    activity,
                    ..scene(name, script, at)
                });
            }
        }
    }
    for activity in ["Clicked Surprise", "Clicked Wink", "Clicked Squint"] {
        scenes.push(Scene {
            activity,
            ..scene("click", clicking, 400)
        });
    }
    for at in [1500, 2350, 2420, 2500, 2700, 3100, 7450] {
        scenes.push(scene("clicking on and on", pestering, at));
    }
    let ears: [(&str, Script); 2] = [
        ("left ear", |_, input| point(input, 242.0, 140.0)),
        ("right ear", |_, input| point(input, 358.0, 140.0)),
    ];
    for (name, script) in ears {
        scenes.push(scene(name, script, 500));
    }
    let touches: [(&str, Script); 4] = [
        ("left whiskers from below", |at, input| {
            rest(at, input, 200.0, 262.0)
        }),
        ("right whiskers from above", |at, input| {
            rest(at, input, 402.0, 232.0)
        }),
        ("tail from the right", |at, input| {
            rest(at, input, 470.0, 400.0)
        }),
        ("tail from the left", |at, input| {
            rest(at, input, 440.0, 365.0)
        }),
    ];
    for (name, script) in touches {
        scenes.push(scene(name, script, 260));
        scenes.push(scene(name, script, 700));
    }
    for (activity, moments) in [
        (
            "Playing Roll",
            &[60, 120, 180, 240, 300, 700, 1300, 2200, 2900, 8000, 8700][..],
        ),
        ("Playing Yarn", &[300, 900, 1700, 2000, 2500, 3600, 5600]),
        (
            "Playing YarnLying",
            &[1500, 2300, 2900, 3200, 3600, 6900, 7300, 9000, 11300, 13200],
        ),
    ] {
        for at in moments {
            scenes.push(Scene {
                after: Some(Pose::Playing),
                activity,
                ..scene(activity, still, *at)
            });
        }
    }
    let outings: [(&str, Script, u64); 16] = [
        (
            "noticing",
            |_, input| input.signals.outing = Outing::Startled,
            400,
        ),
        ("standing up", |at, input| walking(at, input, 0.3, 1.0), 300),
        (
            "standing up",
            |at, input| walking(at, input, 0.6, -1.0),
            300,
        ),
        (
            "walking right",
            |at, input| walking(at, input, 1.0, 1.0),
            640,
        ),
        (
            "walking right",
            |at, input| walking(at, input, 1.0, 1.0),
            790,
        ),
        (
            "walking right",
            |at, input| walking(at, input, 1.0, 1.0),
            940,
        ),
        (
            "walking left",
            |at, input| walking(at, input, 1.0, -1.0),
            640,
        ),
        (
            "walking left",
            |at, input| walking(at, input, 1.0, -1.0),
            1090,
        ),
        (
            "a paw on the right edge",
            |_, input| peeking(input, Peek::Paw, 1.0, 1.0),
            800,
        ),
        (
            "a paw on the left edge",
            |_, input| peeking(input, Peek::Paw, -1.0, 1.0),
            800,
        ),
        (
            "sideways from the right",
            |_, input| peeking(input, Peek::Sideways, 1.0, 1.0),
            800,
        ),
        (
            "sideways from the left",
            |_, input| peeking(input, Peek::Sideways, -1.0, 1.0),
            800,
        ),
        (
            "from below",
            |_, input| peeking(input, Peek::Bottom, 1.0, 1.0),
            800,
        ),
        (
            "outside on the right",
            |_, input| peeking(input, Peek::Paw, 1.0, 0.0),
            800,
        ),
        (
            "outside on the left",
            |_, input| peeking(input, Peek::Sideways, -1.0, 0.0),
            800,
        ),
        (
            "outside below",
            |_, input| peeking(input, Peek::Bottom, 1.0, 0.0),
            800,
        ),
    ];
    for (name, script, at) in outings {
        scenes.push(scene(name, script, at));
    }
    let rows = rows.unwrap_or_else(|| (0..scenes.len()).collect());

    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/models");
    let catalog = PresetModelCatalog::open(models, ModelPackageLimits::default())?;
    let height = width * 620 / 640;
    let mut sheet = RgbaImage::from_pixel(
        width * CATS.len() as u32,
        height * rows.len() as u32,
        Rgba([background[1], background[2], background[3], 255]),
    );
    for (row, index) in rows.iter().enumerate() {
        let Scene {
            name, activity, at, ..
        } = scenes[*index];
        writeln!(
            std::io::stdout(),
            "row {row}: {index} {name} {activity} at {at} ms"
        )?;
    }
    for (column, id) in CATS.into_iter().enumerate() {
        let model = catalog.load(&ModelId::parse(id)?)?;
        let texture = image::open(model.root().join(&model.index().textures[0].file))?.to_rgba8();
        for (row, index) in rows.iter().enumerate() {
            let snapshot = play(&scenes[*index], || LayeredCat::load(&model))?;
            draw(
                &mut sheet,
                &texture,
                &snapshot,
                [column as u32 * width, row as u32 * height],
                width as f32,
            );
        }
    }
    sheet.save(output)?;
    Ok(())
}

fn play(
    scene: &Scene,
    load: impl Fn() -> Result<LayeredCat, LayeredCatError>,
) -> Result<RenderSnapshot, LayeredCatError> {
    // The way of sleeping depends on the clock, so try moments until it fits.
    for offset in 0..256 {
        let mut cat = load()?;
        // Away from the blink at zero.
        let mut start = 1000 + offset * FRAME;
        if let Some(wanted) = scene.after {
            // A key now and then keeps it awake until it washes itself.
            let nudged = matches!(wanted, Pose::Grooming | Pose::Playing);
            for step in 0..6_000 {
                let mut input = CatInput::default();
                if nudged && step % 400 == 0 {
                    typing(0, &mut input);
                }
                cat.frame(&input, Duration::from_millis(start));
                start += 100;
                if cat.pose() == wanted {
                    break;
                }
            }
            if cat.pose() != wanted || !cat.activity().starts_with(scene.activity) {
                continue;
            }
            if matches!(wanted, Pose::SleepingUpright | Pose::SleepingLoaf) {
                for _ in 0..64 {
                    cat.frame(&CatInput::default(), Duration::from_millis(start));
                    start += 100;
                }
            }
        }
        if let Some(event) = scene.event.clone() {
            cat.notify(event, Duration::from_millis(start));
        }
        let mut at = 0;
        let mut seen = scene.activity.is_empty();
        loop {
            let mut input = CatInput {
                gaze: Some([1.0, 1.0]),
                ..CatInput::default()
            };
            (scene.script)(at, &mut input);
            let snapshot = cat.frame(&input, Duration::from_millis(start + at));
            seen |= cat.activity() == scene.activity;
            if at >= scene.at {
                if seen {
                    return Ok(snapshot);
                }
                break;
            }
            at += FRAME;
        }
    }
    unreachable!("one of so many moments picks every variant")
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
