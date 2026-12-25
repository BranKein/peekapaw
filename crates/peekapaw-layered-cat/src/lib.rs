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
mod notice;
mod outing;
mod rig;
#[cfg(test)]
mod tests;
mod work;

pub use motion::Pose;
pub use notice::NoticeDesign;
pub use outing::{Outing, Peek};
pub use work::WorkDisplay;

use motion::Motion;
use notice::Message;
use peekapaw_agent_events::{AgentEvent, AgentEventKind, AgentSource, ProjectName};
use peekapaw_live2d_render::prepare_render_resources;
use peekapaw_model::CommittedModel;
use peekapaw_render::{
    BlendMode, CanvasInfo, DrawableDynamicFlags, DrawableId, DrawableSnapshot, ModelBounds, Notice,
    RenderResources, RenderSnapshot, TextureId, Vertex,
};
use rig::{Mesh, Placement, Rig};
use serde::Deserialize;
use std::{collections::BTreeMap, fs, sync::Arc, time::Duration};

const LAYERS_VERSION: u32 = 1;
/// How many canvas pixels anything may move before another frame is worth
/// drawing. A canvas pixel is about one physical pixel at the default size.
const VISIBLE_STEP: f32 = 1.2;
/// The shortest time between two frames, but for a press. Presenting one costs the
/// same however little is in it, and the cat is drawn to look right at 30 a second.
/// A little under a thirtieth, so that a frame on a 60 Hz grid is not missed.
const SHORTEST_REST: Duration = Duration::from_millis(30);
/// However still the cat is, what it does next begins at most this much late.
const LONGEST_REST: Duration = Duration::from_millis(100);
/// The longest the eyes may stay behind a pointer that moves. A quick one has them
/// turn quickly, which shortens the rest by itself.
const GAZE_REST: Duration = Duration::from_millis(50);
/// The shortest rest once an agent reaction has begun. It goes on for many seconds, with
/// a second window to draw, and a paw that waves needs no more than 12 frames a second.
const STEADY_REST: Duration = Duration::from_millis(78);
/// Nor does a cat with jobs beside it, but for a quick motion of its own. They may stay
/// for hours, so the pace is as slow as the wheel allows.
const QUICK_REST: Duration = Duration::from_millis(25);
/// How many jobs a preview shows, and until when after its begin.
const PREVIEW: [(usize, Duration); 3] = [
    (1, Duration::from_millis(2500)),
    (3, Duration::from_millis(5000)),
    (5, Duration::from_millis(8000)),
];
/// The hop and the notice that pops up are over by then.
const REACTION_OPENING: Duration = Duration::from_millis(600);
const MAXIMUM_LAYERS_BYTES: u64 = 64 * 1024;

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct LayeredCatError(String);

/// What the overlay window sees that ordinary input events do not carry.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CompanionSignals {
    pub pointer: Option<WindowPointer>,
    /// The operating system is protecting keyboard entry, as it does for a
    /// password field. It says nothing about what is typed.
    pub secure_input: bool,
    /// Away from home the cat takes no input and shows no notice.
    pub outing: Outing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowPointer {
    /// Position in the window box, `0..1` from its top-left corner. A pointer
    /// outside the window is outside that range.
    pub window: [f32; 2],
    /// Position on the desktop, which unlike `window` moves during a window drag.
    pub screen: [f64; 2],
    /// Where the window itself is on the desktop.
    pub window_origin: [i32; 2],
    /// Whether the window would receive the pointer's events. A window that
    /// passes clicks through can be looked out of, but not touched.
    pub reachable: bool,
}

/// One paw's share of the typing. The paws take turns, whichever keys are pressed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PawInput {
    /// Presses so far. A counter shows a press that came and went between two
    /// frames, and one that lands while an earlier key is still held.
    pub presses: u64,
    pub held: bool,
}

/// What the user decides about the cat's habits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CatSettings {
    pub batting: bool,
    /// Whether a mouse stands beside the keyboard for the cat to use.
    pub desk_mouse: bool,
    /// The size of a coding agent's notice, whatever the size of the cat.
    pub notice_scale_percent: u16,
    pub notice_design: NoticeDesign,
    pub work_display: WorkDisplay,
    /// The catalog a notice takes its words from.
    pub locale: &'static str,
    /// How long nothing happens before the cat sleeps, or `None` for never.
    pub sleep_after: Option<Duration>,
}

impl Default for CatSettings {
    fn default() -> Self {
        Self {
            batting: true,
            desk_mouse: true,
            notice_scale_percent: 100,
            notice_design: NoticeDesign::default(),
            work_display: WorkDisplay::default(),
            locale: "en-US",
            sleep_after: Some(Duration::from_secs(60)),
        }
    }
}

/// One frame's input, already filtered by the user's model settings.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CatInput {
    /// The left paw, then the right one.
    pub paws: [PawInput; 2],
    pub mouse_left_down: bool,
    /// Presses so far, so that one shorter than a frame is not missed.
    pub mouse_left_presses: u64,
    /// Any other sign of someone at the computer, such as a second button.
    pub other_input: bool,
    /// The direction the cat looks for a pointer to its right and below it, or
    /// `None` when it is told to ignore the pointer.
    pub gaze: Option<[f32; 2]>,
    pub mirror: bool,
    pub settings: CatSettings,
    pub signals: CompanionSignals,
}

impl CatInput {
    /// What has to be answered at once: everything pressed so far, and a password field.
    fn presses(&self) -> ([u64; 2], u64, bool) {
        (
            self.paws.map(|paw| paw.presses),
            self.mouse_left_presses,
            self.signals.secure_input,
        )
    }

    fn differs_by_pointer(&self, before: &Self) -> bool {
        let mut other = *before;
        other.gaze = self.gaze;
        other.signals.pointer = self.signals.pointer;
        *self == other
    }

    /// Where the cat is, on a canvas that `mirror` flips afterwards.
    fn outing(&self) -> Outing {
        let outing = self.signals.outing;
        if self.mirror {
            outing.mirrored()
        } else {
            outing
        }
    }

    fn pointer_on_canvas(&self) -> Option<[f32; 2]> {
        let [x, y] = self.signals.pointer?.window;
        let x = if self.mirror { 1.0 - x } else { x };
        Some([x * rig::CANVAS[0], y * rig::CANVAS[1]])
    }

    /// The pointer, if the cat may be touched with it.
    fn hand(&self) -> Option<[f32; 2]> {
        self.pointer_on_canvas()
            .filter(|_| self.signals.pointer.is_some_and(|p| p.reachable))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Layers {
    version: u32,
    canvas: [f32; 2],
    shape: Shape,
    parts: BTreeMap<String, Part>,
}

/// The measurements in which the cats differ, in canvas pixels.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Shape {
    /// Half the width and height of the head.
    head: [f32; 2],
    /// How far the ears stand up from it.
    ear: f32,
    /// Half the width of the body.
    body: f32,
    /// Half the distance between the eyes.
    eye: f32,
    /// Half the width and height of a pupil, and how much dilating adds.
    pupil: [f32; 2],
    dilate: [f32; 2],
    /// How far a pupil moves to look sideways and up.
    travel: [f32; 2],
    drop: f32,
    /// Offset from the pupil and radius.
    glint: [f32; 3],
    /// Whether the upper lid hangs into the open eye.
    lid: bool,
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
    shape: Shape,
    parts: BTreeMap<String, Part>,
    texture_size: [f32; 2],
    motion: Motion,
    rig: Rig,
    pose: Pose,
    drawn: Option<Drawn>,
    /// The project of each agent at work, the one that began last first.
    work: Arc<[Option<ProjectName>]>,
    previewed_since: Option<Duration>,
}

/// The last frame, to tell when the next one would look different.
struct Drawn {
    input: CatInput,
    at: Duration,
    rest: Duration,
    parts: Vec<PartFrame>,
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
        let (shape, parts) = parse_layers(&bytes, texture_size)?;
        Ok(Self {
            shape,
            parts,
            resources: Arc::new(resources),
            texture_size,
            motion: Motion::default(),
            rig: Rig::default(),
            pose: Pose::default(),
            drawn: None,
            work: Arc::default(),
            previewed_since: None,
        })
    }

    pub fn render_resources(&self) -> Arc<RenderResources> {
        Arc::clone(&self.resources)
    }

    /// What the cat was doing in the last frame.
    pub fn pose(&self) -> Pose {
        self.pose
    }

    /// The same with the variant the cat picked, for looking at one on purpose.
    pub fn activity(&self) -> String {
        self.motion.activity(self.pose)
    }

    pub fn notify(&mut self, event: AgentEvent, now: Duration) {
        self.motion.notify(event, now);
        self.drawn = None;
    }

    /// Tell the cat which agents work now.
    pub fn set_work(&mut self, projects: Arc<[Option<ProjectName>]>) {
        if self.work != projects {
            self.work = projects;
            self.drawn = None;
        }
    }

    /// Show what the cat does while agents work and when one is done, whatever they do.
    pub fn preview(&mut self, now: Duration) {
        self.previewed_since = Some(now);
        self.drawn = None;
    }

    /// The jobs to show now: the real ones, unless this is a preview.
    fn jobs(&mut self, input: &CatInput, now: Duration) -> Arc<[Option<ProjectName>]> {
        let none = input.settings.work_display == WorkDisplay::None;
        if let Some(since) = self.previewed_since {
            let age = now.saturating_sub(since);
            let project = ProjectName::new("peekapaw");
            if let Some((jobs, _)) = PREVIEW.iter().find(|(_, until)| !none && age < *until) {
                return vec![project; *jobs].into();
            }
            self.previewed_since = None;
            let (source, kind) = (AgentSource::Claude, AgentEventKind::Finished);
            self.motion.notify(
                AgentEvent {
                    source,
                    kind,
                    project,
                    session: None,
                },
                now,
            );
        }
        if none {
            Arc::default()
        } else {
            Arc::clone(&self.work)
        }
    }

    /// Whether a frame at `now` would look different from the last one. Any new
    /// input makes it so; a cat that only breathes needs few frames.
    pub fn is_due(&self, input: &CatInput, now: Duration) -> bool {
        self.drawn.as_ref().is_none_or(|drawn| {
            if input.signals.outing == Outing::Gone && drawn.input.signals.outing == Outing::Gone {
                return false;
            }
            let elapsed = now.saturating_sub(drawn.at);
            input.presses() != drawn.input.presses()
                || elapsed >= SHORTEST_REST
                    && (elapsed >= drawn.rest
                        || rig::about_to_blink(now)
                        || *input != drawn.input
                            && (elapsed >= GAZE_REST || !input.differs_by_pointer(&drawn.input)))
        })
    }

    /// How long [`Self::is_due`] stays false if the input stays the same.
    pub fn due_in(&self, now: Duration) -> Duration {
        self.drawn.as_ref().map_or(Duration::ZERO, |drawn| {
            (drawn.at + drawn.rest)
                .saturating_sub(now)
                .min(rig::until_blink(now))
                .max((drawn.at + SHORTEST_REST).saturating_sub(now))
        })
    }

    /// How long the cat may rest at the pace it just moved with.
    fn rest_after(
        &mut self,
        input: &CatInput,
        now: Duration,
        snapshot: &RenderSnapshot,
        placements: &[Placement],
    ) {
        // The ring that turns in a notice about work needs few frames, too.
        let settled = self
            .motion
            .work_notice_age(now)
            .is_some_and(|age| age >= REACTION_OPENING);
        let paced = placements.iter().map(|placement| placement.paced);
        let notice = snapshot.notice.iter().flat_map(|it| &it.sides[0].drawables);
        let parts: Vec<_> = snapshot
            .drawables
            .iter()
            .zip(paced)
            .chain(notice.map(|part| (part, settled)))
            .map(|(part, paced)| {
                (
                    if paced { 0.0 } else { part.opacity },
                    part.vertices.iter().map(|v| v.position).collect(),
                )
            })
            .collect();
        let steady = matches!(self.pose, Pose::AgentFinished | Pose::AgentNeedsAttention)
            && self
                .motion
                .event(now)
                .is_some_and(|(_, age)| age >= REACTION_OPENING);
        let shortest = if steady { STEADY_REST } else { Duration::ZERO };
        let rest = self.drawn.as_ref().map_or(Duration::ZERO, |drawn| {
            let moved = drawn.parts.iter().zip(&parts).fold(0.0_f32, moved_furthest);
            let elapsed = now.saturating_sub(drawn.at);
            let rest = elapsed
                .mul_f32((VISIBLE_STEP / moved.max(0.01)).min(100.0))
                .clamp(shortest, LONGEST_REST);
            if self.motion.jobs() > 0 && rest >= QUICK_REST {
                LONGEST_REST
            } else {
                rest
            }
        });
        self.drawn = Some(Drawn {
            input: *input,
            at: now,
            rest,
            parts,
        });
    }

    /// Advance the cat to `now` and draw it.
    pub fn frame(&mut self, input: &CatInput, now: Duration) -> RenderSnapshot {
        let touched = input.gaze.and(input.hand()).and_then(|point| {
            let held = self.motion.touched().map(|touch| touch.part);
            self.rig.touches(&self.shape, self.pose, point, held)
        });
        self.motion.touch(touched, input.mouse_left_down, now);
        let jobs = self.jobs(input, now);
        let asked = input
            .pointer_on_canvas()
            .is_some_and(|point| self.rig.pile.holds(point));
        self.motion.work(jobs.len(), asked, now);
        self.pose = self.motion.update(input, now);
        let placements = self
            .rig
            .place(self.pose, &self.motion, input, &self.shape, now);
        let mut snapshot = self.picture(&placements, input.mirror, ([0.0; 2], rig::CANVAS));
        snapshot.notice = self.notice(input, &jobs, now);
        self.rest_after(input, now, &snapshot, &placements);
        snapshot
    }

    fn notice(
        &self,
        input: &CatInput,
        jobs: &[Option<ProjectName>],
        now: Duration,
    ) -> Option<Notice> {
        if input.signals.outing != Outing::Home {
            return None;
        }
        let (message, age) = match self.motion.event(now) {
            Some((event, age)) => (Message::Event(event), age),
            None => (Message::Work(jobs), self.motion.work_notice_age(now)?),
        };
        let settings = input.settings;
        let picture = notice::picture(message, age, settings.notice_design, settings.locale);
        let side = |mirror| {
            let view = (notice::ORIGIN, notice::CANVAS);
            let mut side = self.picture(&picture.placements, mirror, view);
            side.labels.clone_from(&picture.labels);
            if mirror {
                // Writing keeps to the side its mirrored place is on.
                for label in &mut side.labels {
                    label.align = 1.0 - label.align;
                }
            }
            Arc::new(side)
        };
        let share = |[x, y]: [f32; 2]| {
            let ([left, top], [width, height]) = (notice::ORIGIN, notice::CANVAS);
            [(x - left) / width, (y - top) / height]
        };
        let anchors = [input.mirror, !input.mirror].map(|on_left| {
            let side = if on_left { -1.0 } else { 1.0 };
            let [x, y] = rig::beside_head(&self.shape, self.motion.jobs(), side);
            let x = if input.mirror { rig::CANVAS[0] - x } else { x };
            [x / rig::CANVAS[0], y / rig::CANVAS[1]]
        });
        let [left, top, right, bottom] = picture.layout.body;
        let ([left, top], [right, bottom]) = (share([left, top]), share([right, bottom]));
        Some(Notice {
            scale_percent: settings.notice_scale_percent,
            anchors,
            tip: share(picture.layout.tip),
            body: [left, top, right, bottom],
            prefers_left: input.mirror,
            sides: [side(false), side(true)],
        })
    }

    /// What `placements` look like through a part of the canvas: its corner and size.
    fn picture(
        &self,
        placements: &[Placement],
        mirror: bool,
        view: ([f32; 2], [f32; 2]),
    ) -> RenderSnapshot {
        let [width, height] = view.1;
        let canvas = CanvasInfo {
            width,
            height,
            origin_x: width * 0.5,
            origin_y: height * 0.5,
            pixels_per_unit: rig::CANVAS[0],
        };
        RenderSnapshot {
            canvas,
            bounds: ModelBounds::from_canvas(canvas),
            active_keys: Vec::new(),
            model_opacity: 1.0,
            mirror_horizontal: mirror,
            labels: Vec::new(),
            drawables: placements
                .iter()
                .enumerate()
                .map(|(index, placement)| self.drawable(index, placement, mirror, view))
                .collect(),
            can_walk: true,
            notice: None,
        }
    }

    fn drawable(
        &self,
        index: usize,
        placement: &Placement,
        mirror: bool,
        (origin, size): ([f32; 2], [f32; 2]),
    ) -> DrawableSnapshot {
        let (part, texture_size, texture_id) = if let Mesh::Line(index, rect) = placement.mesh {
            let atlas = [0.0, 0.0, 1.0, 1.0];
            (Part { rect, atlas }, [1.0, 1.0], TextureId::label(index))
        } else {
            let part = self.parts[placement.part];
            (part, self.texture_size, TextureId::new(0))
        };
        let [left, top, width, height] = part.rect;
        let [atlas_x, atlas_y, atlas_width, atlas_height] = part.atlas;
        let (points, indices) = match &placement.mesh {
            Mesh::Quad | Mesh::Line(..) => quad(left, top, width, height),
            Mesh::Ribbon(center) => ribbon(center, width, height),
        };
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
            texture_id,
            opacity: placement.opacity.clamp(0.0, 1.0),
            blend_mode: BlendMode::Normal,
            double_sided: true,
            inverted_mask: false,
            multiply_color: placement.tint,
            screen_color: [0.0; 4],
            masks: Vec::new(),
            vertices: points
                .into_iter()
                .map(|(point, [u, v])| {
                    let [x, y] = placement.transform.apply(point);
                    let u = if flip { 1.0 - u } else { u };
                    Vertex {
                        position: [
                            (x - origin[0] - size[0] * 0.5) / rig::CANVAS[0],
                            (origin[1] + size[1] * 0.5 - y) / rig::CANVAS[0],
                        ],
                        uv: [
                            (atlas_x + u * atlas_width) / texture_size[0],
                            1.0 - (atlas_y + v * atlas_height) / texture_size[1],
                        ],
                    }
                })
                .collect(),
            indices,
        }
    }
}

type PartFrame = (f32, Vec<[f32; 2]>);

/// The larger of `furthest` and what this part did, in canvas pixels. Fading by
/// a fiftieth counts as one.
fn moved_furthest(furthest: f32, (before, after): (&PartFrame, &PartFrame)) -> f32 {
    if before.0.max(after.0) <= 0.0 {
        return furthest;
    }
    before
        .1
        .iter()
        .zip(&after.1)
        .map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]) * rig::CANVAS[0])
        .fold(furthest.max((before.0 - after.0).abs() * 50.0), f32::max)
}

/// Points on the canvas with their place in the part's picture, and triangles.
type Points = (Vec<([f32; 2], [f32; 2])>, Vec<u16>);

fn quad(left: f32, top: f32, width: f32, height: f32) -> Points {
    let corners = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    (
        corners
            .map(|[u, v]| ([left + u * width, top + v * height], [u, v]))
            .to_vec(),
        vec![0, 1, 2, 0, 2, 3],
    )
}

/// Bend a straight vertical strip along `center`. Its round caps, each half as
/// long as the strip is wide, keep their shape; what is between them stretches.
fn ribbon(center: &[[f32; 2]], width: f32, height: f32) -> Points {
    let cap = width * 0.5;
    let distance = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
    let length: f32 = center.windows(2).map(|p| distance(p[0], p[1])).sum();
    let last = center.len() - 1;
    let mut points = Vec::with_capacity(2 * center.len() + 4);
    let mut row = |[x, y]: [f32; 2], [dx, dy]: [f32; 2], along: f32| {
        for (side, u) in [(-cap, 0.0), (cap, 1.0)] {
            points.push(([x + dy * side, y - dx * side], [u, along / height]));
        }
    };
    let mut walked = 0.0;
    for (index, point) in center.iter().enumerate() {
        let (before, after) = (center[index.max(1) - 1], center[(index + 1).min(last)]);
        let step = distance(before, after).max(f32::EPSILON);
        let direction = [(after[0] - before[0]) / step, (after[1] - before[1]) / step];
        let beyond = |by: f32| [point[0] + direction[0] * by, point[1] + direction[1] * by];
        if index > 0 {
            walked += distance(before, *point);
        }
        let along = cap + walked / length.max(f32::EPSILON) * (height - width);
        if index == 0 {
            row(beyond(-cap), direction, 0.0);
        }
        row(*point, direction, along);
        if index == last {
            row(beyond(cap), direction, height);
        }
    }
    let rows = points.len() as u16 / 2;
    let indices = (0..rows - 1)
        .flat_map(|row| [0, 1, 3, 0, 3, 2].map(|corner| row * 2 + corner))
        .collect();
    (points, indices)
}

fn parse_layers(
    bytes: &[u8],
    texture_size: [f32; 2],
) -> Result<(Shape, BTreeMap<String, Part>), LayeredCatError> {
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
    Ok((layers.shape, layers.parts))
}
