//! Where each part goes for the motion the cat is in.
//!
//! Coordinates are the art's own canvas pixels with y pointing down, the same
//! numbers `tools/peekapaw-art/build.py` draws with. The cats share every number
//! here except those in their `Shape`.

use crate::{
    CatInput, Pose, Shape,
    motion::{BAT_DURATION, GROOM_DURATION, Motion, YAWN_DURATION, shoulder, twitch},
};
use bongocat_agent_events::{AgentEvent, AgentEventKind, AgentSource};
use std::{f32::consts::TAU, time::Duration};

pub(crate) const CANVAS: [f32; 2] = [640.0, 620.0];

/// Every part the rig draws; a layer list without one of them is refused.
pub(crate) const PARTS: [&str; 41] = [
    "tail",
    "tail_wrapped",
    "hind",
    "body",
    "body_loaf",
    "shade",
    "shade_asleep",
    "shade_loaf",
    "keyboard",
    "key",
    "mouse",
    "leg",
    "leg_up",
    "paw",
    "paw_up",
    "ear_left",
    "ear_right",
    "iris",
    "pupil",
    "glint",
    "lid_upper",
    "lid_lower",
    "lids",
    "head",
    "lid_line",
    "eyes_closed",
    "eyes_happy",
    "eyes_squint",
    "mouth",
    "mouth_open",
    "whiskers_left",
    "whiskers_right",
    "heart",
    "sparkle",
    "z",
    "bubble",
    "badge_finished",
    "badge_attention",
    "label_claude",
    "label_codex",
    "label_t3",
];

const X: f32 = 300.0;
const HEAD_Y: f32 = 208.0;
const EYE_Y: f32 = 212.0;
const CHIN: [f32; 2] = [X, 280.0];
const FEET: [f32; 2] = [X, 500.0];
const BUBBLE_TIP: [f32; 2] = [400.0, 124.0];
const BLINK_PERIOD: f32 = 4.3;
const BLINK_CLOSED: f32 = 0.13;
/// How far a drowsy eye's upper lid hangs down, as a part of being shut.
const DROWSY_LID: f32 = 0.6;
/// The length of a foreleg. What is further away is swiped at, not reached.
const REACH: f32 = 138.0;
/// Where the desk mouse stands, and how far it and the cat move toward each other
/// so that the paw rests on it without stretching.
const MOUSE: [f32; 2] = [72.0, 556.0];
const MOUSE_SLIDE: [f32; 2] = [21.0, -24.0];
const SCOOT: f32 = -70.0;
const MOUSE_LEAN: f32 = -10.0;
/// The part of waking in which the head shakes with the eyes shut.
const SHAKE: f32 = 0.72;
/// Long enough for a paw to reach the key, and shorter than fast typing.
const STRIKE: f32 = 0.06;
/// A longer pause between frames is a stall or a hidden window, not motion.
const MAXIMUM_STEP: f32 = 0.1;

/// A 2D affine map, `[a c x; b d y]`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Transform([f32; 6]);

impl Transform {
    fn translate(x: f32, y: f32) -> Self {
        Self([1.0, 0.0, 0.0, 1.0, x, y])
    }

    /// Scale, then rotate, about `pivot`.
    fn about(pivot: [f32; 2], degrees: f32, scale: [f32; 2]) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (a, b, c, d) = (
            cos * scale[0],
            sin * scale[0],
            -sin * scale[1],
            cos * scale[1],
        );
        Self([
            a,
            b,
            c,
            d,
            pivot[0] - a * pivot[0] - c * pivot[1],
            pivot[1] - b * pivot[0] - d * pivot[1],
        ])
    }

    /// Apply `self` first, then `outer`.
    fn then(self, outer: Self) -> Self {
        let [a, b, c, d, x, y] = self.0;
        let [oa, ob, oc, od, ox, oy] = outer.0;
        Self([
            oa * a + oc * b,
            ob * a + od * b,
            oa * c + oc * d,
            ob * c + od * d,
            oa * x + oc * y + ox,
            ob * x + od * y + oy,
        ])
    }

    pub(crate) fn apply(self, [px, py]: [f32; 2]) -> [f32; 2] {
        let [a, b, c, d, x, y] = self.0;
        [a * px + c * py + x, b * px + d * py + y]
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Mesh {
    /// The part as it was drawn.
    Quad,
    /// A straight strip bent along these points.
    Ribbon(Vec<[f32; 2]>),
}

#[derive(Clone, Debug)]
pub(crate) struct Placement {
    pub(crate) part: &'static str,
    pub(crate) mesh: Mesh,
    pub(crate) transform: Transform,
    pub(crate) opacity: f32,
    pub(crate) order: i32,
    pub(crate) is_text: bool,
}

/// A front leg: the curve from the shoulder to the ankle, then the paw.
pub(crate) type Leg = [[f32; 2]; 5];

#[derive(Clone, Copy, Debug, Default)]
struct Paw {
    presses: u64,
    /// Seconds for which it still goes down, however short the press was.
    strike: f32,
    /// `1` on a key, `0` above it.
    tap: f32,
    /// How recently it typed; a typing paw hovers over the keys.
    typing: f32,
}

/// The eased values between poses. A pose only sets targets.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Rig {
    last: Option<Duration>,
    paws: [Paw; 2],
    cover: f32,
    cheer: f32,
    wave: f32,
    pet: f32,
    gaze: [f32; 2],
    dilated: f32,
    lids: f32,
    /// `1` asleep in either way, and `1` lying down.
    sleep: f32,
    loaf: f32,
    lift: f32,
    /// Lags behind a dragged window, in degrees.
    swing: f32,
    landed: Option<Duration>,
    mouse: f32,
    mouse_offset: [f32; 2],
    bat: f32,
    bat_side: f32,
    bat_target: [f32; 2],
    /// How far chest and head lean over from the seat, in degrees.
    lean: f32,
    knead: f32,
    yawn: f32,
    groom: f32,
    /// `1` while the paw is at the mouth, `0` while it wipes the cheek.
    lick: f32,
    groom_target: [f32; 2],
}

fn mix(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

fn mix_point(from: [f32; 2], to: [f32; 2], amount: f32) -> [f32; 2] {
    [mix(from[0], to[0], amount), mix(from[1], to[1], amount)]
}

fn smooth(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

/// Whether the next blink is only a frame or two away. It closes the eyes too
/// quickly to be noticed late.
pub(crate) fn about_to_blink(now: Duration) -> bool {
    blink_phase(now) > BLINK_PERIOD - 0.035
}

fn blink_phase(now: Duration) -> f32 {
    (now.as_secs_f64() % 3600.0) as f32 % BLINK_PERIOD
}

/// Move toward `target` at a rate independent of the frame rate.
fn ease(value: &mut f32, target: f32, rate: f32, step: f32) {
    *value = mix(*value, target, 1.0 - (-rate * step).exp());
}

/// Overshoots once and settles at `1`.
fn pop(progress: f32) -> f32 {
    let t = progress.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * t * t * t + 1.7 * t * t
}

/// A cubic curve as a run of points.
fn curve(points: [[f32; 2]; 4]) -> impl Iterator<Item = [f32; 2]> {
    const STEPS: usize = 12;
    (0..=STEPS).map(move |step| {
        let t = step as f32 / STEPS as f32;
        let u = 1.0 - t;
        let weights = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        let axis = |axis: usize| {
            points
                .iter()
                .zip(weights)
                .map(|(point, weight)| point[axis] * weight)
                .sum::<f32>()
        };
        [axis(0), axis(1)]
    })
}

fn mix_leg(from: Leg, to: Leg, amount: f32) -> Leg {
    std::array::from_fn(|index| mix_point(from[index], to[index], amount))
}

/// A leg described for the right side.
fn leg(side: f32, points: Leg) -> Leg {
    points.map(|[x, y]| [X + side * x, y])
}

/// The head's angle while it shakes itself awake.
fn shake(age: f32) -> f32 {
    if !(0.0..SHAKE).contains(&age) {
        return 0.0;
    }
    (age * TAU * 4.6).sin() * 18.0 * (1.0 - age / SHAKE) * smooth(age / 0.08)
}

impl Rig {
    #[cfg(test)]
    pub(crate) fn taps(&self) -> [f32; 2] {
        self.paws.map(|paw| paw.tap)
    }

    pub(crate) fn place(
        &mut self,
        pose: Pose,
        motion: &Motion,
        input: &CatInput,
        shape: &Shape,
        now: Duration,
    ) -> Vec<Placement> {
        let step = self.last.map_or(0.0, |last| {
            now.saturating_sub(last).as_secs_f32().min(MAXIMUM_STEP)
        });
        let first = self.last.replace(now).is_none();
        // Kept small so the sines stay precise after days of running.
        let time = (now.as_secs_f64() % 3600.0) as f32;
        self.advance(pose, motion, input, step, first, now);
        let event = motion.event(now);
        let event_age = event.map_or(0.0, |(_, age)| age.as_secs_f32());
        let click = motion
            .click_age(now)
            .filter(|_| pose == Pose::Clicked)
            .map_or(0.0, |age| age.as_secs_f32());
        let waking = motion.wake_age(now).map(|age| age.as_secs_f32());
        let [head_width, head_height] = shape.head;
        let nose_y = HEAD_Y + head_height * 0.4;

        let sleep = smooth(self.sleep);
        let loaf = smooth(self.loaf);
        let lift = smooth(self.lift);
        let cover = smooth(self.cover);
        let breath = (time * TAU / mix(3.6, 5.6, sleep)).sin();

        // The whole cat: breathing, hops and squashes, with the feet planted.
        let hop = if pose == Pose::AgentFinished && event_age < 1.8 {
            (event_age * TAU / 1.2).sin().abs() * 30.0 * (1.0 - event_age / 1.8)
        } else if pose == Pose::AgentNeedsAttention && event_age < 0.5 {
            (event_age * TAU).sin().abs() * 14.0
        } else {
            0.0
        };
        let wobble = |age: f32| (age * 26.0).cos() * (-age * 7.0).exp();
        let landing = self.landed.map_or(0.0, |at| {
            wobble(now.saturating_sub(at).as_secs_f32()) * 0.07
        });
        let squash = if click > 0.0 {
            wobble(click) * 0.1
        } else {
            0.0
        } + landing;
        let cat = Transform::about(
            FEET,
            0.0,
            [1.0 + squash * 0.7, 1.0 - squash + breath * 0.004],
        )
        .then(Transform::about(
            [X, 150.0],
            self.swing * lift + (time * TAU / 1.7).sin() * 2.0 * lift,
            [1.0, 1.0],
        ))
        .then(Transform::translate(
            SCOOT * smooth(self.mouse),
            -hop - 34.0 * lift,
        ));
        // Chest and head only; the seat, the tail and the other paw stay.
        let lean = Transform::about(FEET, self.lean, [1.0, 1.0]);
        let upper = lean.then(cat);

        let [gaze_x, gaze_y] = self.gaze;
        let nuzzle = (time * TAU / 1.5).sin();
        let typing = self.paws[0].typing.max(self.paws[1].typing);
        let taps = self.paws[0].tap + self.paws[1].tap;
        let shaking = waking.map_or(0.0, shake);
        // Ears and whiskers arrive a moment after the head they sit on.
        let lag = waking.map_or(0.0, |age| shake(age - 0.05) - shake(age));
        let tilt = gaze_x * 3.0
            + self.pet * (nuzzle * 3.0 - 7.0)
            + self.wave * 4.0
            + typing * 3.0
            + self.mouse * 5.0
            + cover * (time * TAU / 1.9).sin() * 1.2
            + mix(sleep * 7.0, -3.0, loaf)
            + self.groom * mix(9.0, 4.0, self.lick)
            + self.yawn * -5.0
            + shaking;
        let nod = mix(sleep * (44.0 + breath * 4.0), 132.0 + breath * 3.0, loaf);
        let head = Transform::about(CHIN, tilt, [1.0, 1.0])
            .then(Transform::translate(
                gaze_x * 4.0 + mix(sleep * 6.0, -14.0, loaf) + shaking * 0.35,
                gaze_y * 3.0
                    + nod
                    + breath
                    + self.pet * 4.0
                    + taps * 1.5
                    + self.groom * (8.0 + self.lick * (time * TAU / 0.38).sin() * 3.0)
                    - self.yawn * 9.0,
            ))
            .then(upper);

        let mut scene = Scene::default();

        // Lying down squeezes one body into the other and swaps them midway,
        // where the two outlines are about the same.
        let down = (loaf / 0.5).min(1.0);
        let up = ((loaf - 0.4) / 0.6).max(0.0);
        let body = Transform::about(FEET, 0.0, [mix(1.0, 1.2, down), mix(1.0, 0.75, down)])
            .then(Transform::about(
                [X, 250.0],
                0.0,
                [1.0 - lift * 0.1, 1.0 + lift * 0.05],
            ))
            .then(upper);
        let lying = Transform::about(
            [X, 504.0],
            0.0,
            [mix(0.85, 1.0, up), mix(1.32, 1.0, up) + breath * 0.02],
        )
        .then(cat);
        let sitting = f32::from(loaf < 0.62);
        let standing = 1.0 - smooth(loaf * 3.0);
        self.tail(&mut scene, shape, time, 1.0 - smooth(loaf * 2.5 - 0.7), cat);
        for side in [-1.0, 1.0] {
            scene.add(
                "hind",
                Transform::translate(side * (shape.body - 34.0), 0.0).then(cat),
                standing * (1.0 - lift),
            );
        }
        scene.add("body", body, sitting);
        scene.add("shade", body, sitting * (1.0 - sleep.max(loaf)));
        scene.add("shade_asleep", body, sitting * sleep * standing);
        scene.add("body_loaf", lying, smooth(up * 5.0));
        scene.add("shade_loaf", lying, smooth(loaf * 4.0 - 3.0));

        let desk = 1.0 - lift;
        scene.add("keyboard", Transform::translate(0.0, taps * 1.2), desk);
        let legs = [-1.0, 1.0].map(|side| self.leg(side, shape, lean, time));
        for (paw, leg) in self.paws.iter().zip(&legs) {
            // The key nearest the paw, in the top row's own spacing.
            let column = ((leg[4][0] - 142.5) / 28.6).round().clamp(0.0, 11.0);
            scene.add(
                "key",
                Transform::translate(142.7 + column * 28.59 - X, 525.5 - X + taps * 1.2),
                desk * smooth(paw.tap * 1.6 - 0.4),
            );
        }
        let [mouse_x, mouse_y] = self.mouse_shift();
        scene.add("mouse", Transform::translate(mouse_x, mouse_y), desk);

        for side in [-1.0, 1.0] {
            let sway = (time * TAU / 1.1 + side).sin() * 4.0 - self.swing * 0.5;
            let hip = shape.body * 0.42;
            let foot = [hip + 6.0 + sway * side, 540.0];
            let hind = leg(
                side,
                [
                    [hip, 440.0],
                    [hip + 4.0, 475.0],
                    [hip + 6.0, 505.0],
                    [foot[0], 528.0],
                    foot,
                ],
            );
            scene.add_ribbon("leg", curve_of(hind), cat, lift);
            scene.add("paw", place_paw(hind[4]).then(cat), lift);
        }
        // Legs go behind the head while they stand and before it when raised.
        for (index, leg) in legs.iter().enumerate() {
            let shown = standing * f32::from(!self.raised(index));
            scene.add_ribbon("leg", curve_of(*leg), cat, shown);
            scene.add("paw", place_paw(leg[4]).then(cat), shown);
        }
        scene.add(
            "tail_wrapped",
            Transform::about(
                [X + shape.body * 1.42 - 26.0, 474.0],
                (time * TAU / 4.0).sin() * 1.5,
                [1.0, 1.0],
            )
            .then(cat),
            smooth(loaf * 4.0 - 3.0),
        );

        let droop = self.pet * 9.0 + cover * 7.0 + sleep * 5.0 - self.wave * 4.0 + self.yawn * 13.0;
        let flick = twitch(now, sleep > 0.5).map_or((0.0, 0.0), |(side, age)| {
            (side, (age * TAU * 2.0).sin() * (1.0 - age) * 13.0)
        });
        for (part, side) in [("ear_left", -1.0), ("ear_right", 1.0)] {
            let pivot = [X + side * head_width * 0.59, HEAD_Y - head_height * 0.55];
            scene.add(
                part,
                Transform::about(
                    pivot,
                    side * droop + lag * 0.9 + if side == flick.0 { flick.1 } else { 0.0 },
                    [1.0, 1.0],
                )
                .then(head),
                1.0,
            );
        }
        let closing = match waking {
            // Shut for the shake, then one blink to get used to the light.
            Some(age) => f32::from(age < SHAKE || (0.86..0.96).contains(&age)),
            None if pose != Pose::Batting && blink_phase(now) < BLINK_CLOSED => 1.0,
            None if pose == Pose::Idle => motion.slow_blink(now),
            None => 0.0,
        };
        self.face(&mut scene, pose, shape, head, closing, step);
        let open = match pose {
            Pose::AgentFinished => 0.85,
            Pose::Clicked => 0.6,
            Pose::Lifted => 0.45,
            Pose::AgentNeedsAttention if (time * 2.2).fract() < 0.55 => 0.6,
            Pose::Grooming => 0.5 * self.lick,
            _ if self.yawn > 0.08 => self.yawn * 1.35,
            _ => 0.0,
        };
        scene.add("mouth", head, f32::from(open == 0.0));
        scene.add(
            "mouth_open",
            Transform::about([X, 288.0], 0.0, [open, open])
                .then(Transform::translate(0.0, nose_y + 11.0 - 288.0))
                .then(head),
            f32::from(open > 0.0),
        );
        for (part, side) in [("whiskers_left", -1.0), ("whiskers_right", 1.0)] {
            scene.add(
                part,
                Transform::about(
                    [X + side * head_width * 0.72, nose_y + 8.0],
                    lag,
                    [1.0, 1.0],
                )
                .then(head),
                1.0,
            );
        }
        for (index, leg) in legs.iter().enumerate() {
            let shown = standing * f32::from(self.raised(index));
            scene.add_ribbon("leg_up", curve_of(*leg), cat, shown);
            scene.add("paw_up", place_paw(leg[4]).then(cat), shown);
        }

        for (at, size, delay) in [([424.0, 104.0], 1.0, 0.0), ([474.0, 88.0], 0.5, 0.4)] {
            let beat = ((time / 1.3 + delay) * TAU).sin();
            let size = size * (1.0 + beat * 0.06) * self.pet;
            scene.add(
                "heart",
                Transform::about([420.0, 107.0], beat * 4.0, [size, size]).then(
                    Transform::translate(at[0] - 420.0, at[1] - 107.0 - beat * 3.0),
                ),
                smooth(self.pet * 1.5),
            );
        }
        for index in 0..4 {
            // Around the head: twinkling when finished, bursting on a click.
            let at = [[146.0, 178.0], [174.0, 88.0], [430.0, 88.0], [456.0, 178.0]][index];
            let (opacity, size, point) = if click > 0.0 {
                let burst = smooth(click / 0.4);
                (
                    1.0 - smooth((click - 0.3) / 0.4),
                    0.7,
                    mix_point([X, HEAD_Y], at, 0.75 + 0.25 * burst),
                )
            } else {
                let twinkle = (time * 1.1 + index as f32 * 0.27).fract();
                let light = (twinkle * TAU * 0.5).sin();
                (self.cheer * light, 0.45 + 0.6 * light, at)
            };
            scene.add("sparkle", centred(point, [size, size]), opacity);
        }
        for (index, [x, y]) in [[0.0, 0.0], [27.0, -35.0], [66.0, -79.0]]
            .into_iter()
            .enumerate()
        {
            let size = [0.42, 0.56, 0.76][index];
            let [from_x, from_y] = mix_point([426.0, 170.0], [418.0, 260.0], loaf);
            scene.add(
                "z",
                centred([from_x + x, from_y + y - breath * 4.0], [size, size]),
                smooth(self.sleep * 3.0 - 2.0) * (0.8 + 0.1 * index as f32),
            );
        }
        self.bubble(&mut scene, event);
        scene.0
    }

    /// Move every eased value toward what the pose asks for.
    fn advance(
        &mut self,
        pose: Pose,
        motion: &Motion,
        input: &CatInput,
        step: f32,
        first: bool,
        now: Duration,
    ) {
        let on = |wanted: Pose| f32::from(pose == wanted);
        // Quick to hide, slower to come back out.
        let cover_rate = if pose == Pose::CoveringEyes {
            16.0
        } else {
            9.0
        };
        ease(&mut self.cover, on(Pose::CoveringEyes), cover_rate, step);
        ease(&mut self.cheer, on(Pose::AgentFinished), 12.0, step);
        ease(&mut self.wave, on(Pose::AgentNeedsAttention), 12.0, step);
        ease(&mut self.pet, on(Pose::Petted), 7.0, step);

        let loafing = on(Pose::SleepingLoaf);
        let asleep = loafing.max(on(Pose::SleepingUpright));
        // Slow to settle, and up at once when something happens.
        let (sleep_rate, loaf_rate) = if asleep > 0.0 { (1.6, 3.0) } else { (9.0, 9.0) };
        ease(&mut self.sleep, asleep, sleep_rate, step);
        ease(&mut self.loaf, loafing, loaf_rate, step);

        let lifted = on(Pose::Lifted);
        if lifted > 0.0 {
            self.landed = None;
        } else if self.lift > 0.5 && self.landed.is_none() {
            self.landed = Some(now);
        }
        ease(
            &mut self.lift,
            lifted,
            if lifted > 0.0 { 14.0 } else { 18.0 },
            step,
        );
        let pull = if step > 0.0 {
            (-motion.drag_step() / step * 0.02).clamp(-16.0, 16.0)
        } else {
            self.swing
        };
        ease(&mut self.swing, pull * lifted, 5.0, step);

        let awake = asleep == 0.0 && motion.wake_age(now).is_none();
        let look = motion
            .pointer()
            .filter(|_| awake)
            .map_or([0.0; 2], |[x, y]| {
                let [dx, dy] = [x - X, y - EYE_Y];
                let distance = dx.hypot(dy).max(1.0);
                let far = (distance / 170.0).min(1.0) / distance;
                let sign = input.gaze.unwrap_or([0.0; 2]);
                [dx * far * sign[0], dy * far * sign[1]]
            });
        ease(&mut self.gaze[0], look[0], 13.0, step);
        ease(&mut self.gaze[1], look[1], 13.0, step);
        let interest = match pose {
            Pose::AgentNeedsAttention | Pose::Lifted => 0.7,
            _ => f32::from(awake && motion.watching()),
        };
        ease(&mut self.dilated, interest, 8.0, step);

        ease(&mut self.mouse, on(Pose::HoldingMouse), 9.0, step);
        let [x, y] = motion.pointer_step();
        for (offset, (moved, limit)) in self.mouse_offset.iter_mut().zip([(x, 14.0), (y, 9.0)]) {
            *offset = (*offset + moved * 0.05).clamp(-limit, limit);
            ease(offset, 0.0, 1.2, step);
        }

        let mut reach = 0.0;
        let mut lean = MOUSE_LEAN * on(Pose::HoldingMouse);
        if let (Some(bat), Some([x, y])) = (motion.bat(), motion.pointer()) {
            let age = now.saturating_sub(bat.since).as_secs_f32() / BAT_DURATION.as_secs_f32();
            let tap = (age * TAU * 3.0).sin().max(0.0);
            reach = (age * 6.0).min((1.0 - age) * 6.0).clamp(0.0, 1.0);
            self.bat_side = bat.side;
            let [x, y] = [x - bat.side * 4.0, y + 6.0 - (1.0 - tap) * 34.0];
            self.bat_target = [x, y];
            // Leaning makes up for some of what the leg does not reach.
            let [from_x, from_y] = shoulder(bat.side);
            let distance = (x - from_x).hypot(y - from_y);
            lean = bat.side * reach * ((distance - 95.0) * 0.075).clamp(0.0, 9.0);
        }
        // Follows the plan closely, but eases out when batting is cut short.
        ease(&mut self.bat, reach, 24.0, step);
        ease(&mut self.lean, lean, 12.0, step);

        ease(&mut self.knead, f32::from(motion.kneading(now)), 6.0, step);
        let yawning = if pose == Pose::Yawning {
            let age = motion.yawn_age(now).as_secs_f32() / YAWN_DURATION.as_secs_f32();
            smooth(age * 3.0).min(smooth((1.0 - age) * 4.0))
        } else {
            0.0
        };
        ease(&mut self.yawn, yawning, 18.0, step);
        let washing = motion.groom_age(now).map(|age| age.as_secs_f32());
        if let Some(age) = washing {
            // Licks the paw, then wipes the cheek twice.
            let wipe = (age - 1.3).max(0.0) * TAU / 0.85;
            self.lick = 1.0 - smooth((age - 1.2) / 0.25);
            self.groom_target = mix_point(
                [X + 62.0 + wipe.sin() * 17.0, 226.0 - wipe.cos() * 34.0],
                [X + 20.0, 300.0],
                self.lick,
            );
        }
        let tucking = washing.is_some_and(|age| age < GROOM_DURATION.as_secs_f32() - 0.3);
        ease(&mut self.groom, f32::from(tucking), 9.0, step);

        let struck: [bool; 2] = std::array::from_fn(|index| {
            let struck = self.paws[index].presses != input.paws[index].presses;
            self.paws[index].presses = input.paws[index].presses;
            struck && !first
        });
        for (index, paw) in self.paws.iter_mut().enumerate() {
            paw.strike = (paw.strike - step).max(0.0);
            if struck[index] {
                paw.strike = STRIKE;
                paw.typing = 1.0;
                // A paw still on its key lifts a little, or the tap would not show.
                paw.tap = paw.tap.min(0.35);
            } else if struck[1 - index] {
                // The turns stay apart however fast they come.
                paw.strike = 0.0;
            }
            let down = input.paws[index].held || paw.strike > 0.0;
            let (target, rate) = if down { (1.0, 45.0) } else { (0.0, 22.0) };
            ease(&mut paw.tap, target, rate, step);
            ease(&mut paw.typing, f32::from(down), 2.2, step);
        }
    }

    /// Whether a front leg is drawn before the head.
    fn raised(&self, index: usize) -> bool {
        let side = index as f32 * 2.0 - 1.0;
        let own = if side > 0.0 {
            self.wave.max(self.groom)
        } else {
            0.0
        };
        let bat = if side == self.bat_side { self.bat } else { 0.0 };
        self.cover.max(self.cheer).max(own).max(bat) > 0.2
    }

    fn mouse_shift(&self) -> [f32; 2] {
        let slide = smooth(self.mouse);
        std::array::from_fn(|axis| MOUSE_SLIDE[axis] * slide + self.mouse_offset[axis] * self.mouse)
    }

    fn leg(&self, side: f32, shape: &Shape, lean: Transform, time: f32) -> Leg {
        let paw = self.paws[usize::from(side > 0.0)];
        let at = |points: Leg| leg(side, points);
        let mut now = at([
            [25.0, 385.0],
            [26.0, 419.0],
            [27.0, 453.0],
            [28.0, 488.0],
            [28.0, 502.0],
        ]);
        let hovering = at([
            [34.0, 372.0],
            [60.0, 400.0],
            [62.0, 412.0],
            [58.0, 428.0],
            [58.0, 436.0],
        ]);
        let pressing = at([
            [30.0, 380.0],
            [44.0, 430.0],
            [62.0, 470.0],
            [72.0, 505.0],
            [74.0, 520.0],
        ]);
        // Kneading lifts one paw while the other pushes down.
        let push = (time * TAU / 1.1).sin() * side;
        let kneading = at([
            [28.0, 385.0],
            [34.0 + push * 3.0, 419.0 - push * 6.0],
            [35.0 + push * 3.0, 453.0 - push * 12.0],
            [36.0, 494.0 - push * 14.0],
            [36.0, 506.0 - push * 14.0],
        ]);
        now = mix_leg(now, kneading, smooth(self.knead));
        now = mix_leg(now, hovering, smooth(paw.typing * 1.6));
        now = mix_leg(now, pressing, smooth(paw.tap * 1.3));

        if side < 0.0 {
            // The leg is placed on the cat, the mouse on the desk.
            let [x, y] = self.mouse_shift();
            let paw = [
                MOUSE[0] + 3.0 + x - SCOOT * smooth(self.mouse),
                MOUSE[1] - 24.0 + y,
            ];
            let on_mouse = foreleg(lean.apply(shoulder(side)), paw, side);
            now = mix_leg(now, on_mouse, smooth(self.mouse));
        } else {
            let wag = (time * TAU / 0.6).sin() * 11.0;
            let waving = [
                [X + 38.0, 385.0],
                [X + 92.0, 366.0],
                [X + 128.0, 318.0],
                [X + 132.0 + wag, 262.0],
                [X + 133.0 + wag, 248.0],
            ];
            now = mix_leg(now, waving, smooth(self.wave));
            let [x, y] = self.groom_target;
            let washing = [
                [X + 40.0, 385.0],
                [X + 98.0, 392.0],
                [X + 104.0, 340.0],
                [x + 14.0, y + 26.0],
                [x, y],
            ];
            now = mix_leg(now, washing, smooth(self.groom));
        }
        let pump = (time * TAU / 0.6).sin() * 6.0;
        let cheering = at([
            [42.0, 380.0],
            [96.0, 360.0],
            [126.0, 312.0],
            [128.0, 256.0 + pump],
            [128.0, 242.0 + pump],
        ]);
        now = mix_leg(now, cheering, smooth(self.cheer));
        if side == self.bat_side {
            let batting = foreleg(shoulder(side), self.bat_target, side);
            now = mix_leg(now, batting.map(|point| lean.apply(point)), self.bat);
        }
        let dangle = (time * TAU / 1.3 + side).sin() * 3.0;
        let dangling = [
            [58.0, 326.0],
            [72.0, 356.0],
            [62.0, 380.0],
            [54.0, 396.0 + dangle],
            [52.0, 414.0 + dangle],
        ]
        // A slim cat's shoulders are closer together.
        .map(|[x, y]| [X + side * x * (shape.body / 112.0).min(1.0), y]);
        now = mix_leg(now, dangling, smooth(self.lift));
        let covering = at([
            [62.0, 385.0],
            [82.0, 330.0],
            [66.0, 270.0],
            [shape.eye + 4.0, EYE_Y + 22.0],
            [shape.eye, EYE_Y + 2.0],
        ]);
        mix_leg(now, covering, smooth(self.cover))
    }

    fn tail(&self, scene: &mut Scene, shape: &Shape, time: f32, opacity: f32, cat: Transform) {
        let base = X + shape.body;
        let calm = (time * TAU / 3.8).sin() * 7.0;
        let busy = (time * TAU / 0.9).sin() * 9.0;
        let sway = mix(calm, busy, self.pet.max(self.cheer));
        // Only the tip gives away that something is being watched.
        let flick = (time * TAU / 0.45).sin() * 13.0 * self.dilated;
        let sitting = [
            [base - 46.0, 480.0],
            [base + 62.0, 492.0],
            [base + 52.0, 420.0],
            [base + 38.0 + sway * 0.4, 388.0],
            [base + 26.0 + sway * 0.7, 356.0],
            [base + 44.0 + sway, 334.0 - flick * 0.4],
            [base + 66.0 + sway * 1.4, 338.0 - sway * 0.4 - flick],
        ];
        let hang = (time * TAU / 1.5).sin() * 9.0 - self.swing * 1.2;
        let hanging = [
            [X + 6.0, 470.0],
            [X + 10.0, 505.0],
            [X + 12.0 + hang * 0.2, 535.0],
            [X + 8.0 + hang * 0.5, 565.0],
            [X + 4.0 + hang * 0.7, 588.0],
            [X - 14.0 + hang, 606.0],
            [X - 34.0 + hang * 1.2, 600.0],
        ];
        let lift = smooth(self.lift);
        let p: [[f32; 2]; 7] =
            std::array::from_fn(|index| mix_point(sitting[index], hanging[index], lift));
        let points = curve([p[0], p[1], p[2], p[3]])
            .chain(curve([p[3], p[4], p[5], p[6]]).skip(1))
            .collect();
        scene.add_ribbon("tail", points, cat, opacity);
    }

    fn face(
        &mut self,
        scene: &mut Scene,
        pose: Pose,
        shape: &Shape,
        head: Transform,
        closing: f32,
        step: f32,
    ) {
        let line = match pose {
            Pose::Clicked => "eyes_squint",
            Pose::Petted | Pose::AgentFinished => "eyes_happy",
            Pose::Yawning if self.yawn > 0.4 => "eyes_squint",
            Pose::Yawning
            | Pose::Grooming
            | Pose::CoveringEyes
            | Pose::SleepingUpright
            | Pose::SleepingLoaf => "eyes_closed",
            _ if closing >= 1.0 => "eyes_closed",
            _ => "",
        };
        // The lids follow the pose without a jump, however it changes.
        let target = if line.is_empty() { closing } else { 1.0 };
        ease(&mut self.lids, target, 35.0, step);
        let shut = self.lids > 0.85;
        let hanging = if shape.lid {
            DROWSY_LID - 0.37 * self.dilated
        } else {
            0.0
        };
        let upper = if shut {
            1.0
        } else {
            mix(hanging, 1.0, self.lids)
        };
        let lower = if shut { 1.0 } else { self.lids };

        scene.add("iris", head, 1.0);
        for part in ["pupil", "glint"] {
            for side in [-1.0, 1.0] {
                let [x, y] = [
                    X + side * shape.eye + self.gaze[0] * shape.travel[0],
                    EYE_Y + shape.drop + self.gaze[1] * shape.travel[1],
                ];
                let placed = if part == "pupil" {
                    let half = |axis: usize| {
                        (shape.pupil[axis] + shape.dilate[axis] * self.dilated) / 16.0
                    };
                    centred([x, y], [half(0), half(1)])
                } else {
                    let [dx, dy, radius] = shape.glint;
                    centred([x + dx, y + dy], [radius / 6.0; 2])
                };
                scene.add(part, placed.then(head), 1.0);
            }
        }
        // The opening narrows towards the line the eye shuts at, and a lid from
        // either side follows it, so that a closing eye stays round.
        scene.add(
            "lids",
            Transform::about([X, EYE_Y + 5.0], 0.0, [1.0, 1.0 - lower]).then(head),
            f32::from(lower > 0.01),
        );
        for (part, edge, height, closed) in [
            // Slightly more than the opening gives way, so that no iris is left between.
            ("lid_upper", EYE_Y - 28.0, 32.0, upper.max(lower * 1.08)),
            ("lid_lower", EYE_Y + 30.0, -26.0, lower),
        ] {
            // What is not needed yet waits behind the head rather than being
            // squeezed, which would smear the markings of the fur.
            let tucked = (1.0 - closed).clamp(0.0, 0.4);
            scene.add(
                part,
                Transform::about([X, edge], 0.0, [1.0, closed + tucked])
                    .then(Transform::translate(0.0, -height * tucked))
                    .then(head),
                f32::from(closed > 0.01),
            );
        }
        scene.add("head", head, 1.0);
        scene.add(
            "lid_line",
            // It flattens on its way down to the curve of the shut eye.
            Transform::about([X, EYE_Y - 7.0], 0.0, [1.0, 1.0 - 1.4 * self.lids])
                .then(Transform::translate(0.0, (upper - DROWSY_LID) * 32.0))
                .then(head),
            f32::from(shape.lid && !shut),
        );
        for part in ["eyes_closed", "eyes_happy", "eyes_squint"] {
            // While the eyes open again no pose names a line any more.
            let shown = if line.is_empty() { "eyes_closed" } else { line };
            scene.add(part, head, f32::from(shut && shown == part));
        }
    }

    fn bubble(&self, scene: &mut Scene, event: Option<(AgentEvent, Duration)>) {
        let age = event.map_or(0.0, |(_, age)| age.as_secs_f32());
        let kind = event.map(|(event, _)| event.kind);
        let source = event.map(|(event, _)| event.source);
        let size = pop(age / 0.28).max(0.01);
        // A nudge every two seconds, for as long as an answer is awaited.
        let nudge = if kind == Some(AgentEventKind::NeedsAttention) && (age % 2.0) < 0.45 {
            (age * 34.0).sin() * 3.0
        } else {
            0.0
        };
        let transform = Transform::about(BUBBLE_TIP, nudge, [size, size]);
        let shown = |visible: bool| f32::from(visible) * smooth(age / 0.1);
        scene.add("bubble", transform, shown(event.is_some()));
        for (part, visible) in [
            ("badge_finished", kind == Some(AgentEventKind::Finished)),
            (
                "badge_attention",
                kind == Some(AgentEventKind::NeedsAttention),
            ),
            ("label_claude", source == Some(AgentSource::Claude)),
            ("label_codex", source == Some(AgentSource::Codex)),
            ("label_t3", source == Some(AgentSource::T3)),
        ] {
            scene.add_text(part, transform, shown(visible));
        }
    }
}

/// Placements in drawing order.
///
/// A renderer matches a drawable by its index, so every frame must add the same
/// ones; what is not wanted is added with no opacity.
#[derive(Default)]
struct Scene(Vec<Placement>);

impl Scene {
    fn add(&mut self, part: &'static str, transform: Transform, opacity: f32) {
        self.0.push(Placement {
            part,
            mesh: Mesh::Quad,
            transform,
            opacity,
            order: self.0.len() as i32,
            is_text: false,
        });
    }

    fn add_ribbon(
        &mut self,
        part: &'static str,
        center: Vec<[f32; 2]>,
        transform: Transform,
        opacity: f32,
    ) {
        self.add(part, transform, opacity);
        if let Some(placement) = self.0.last_mut() {
            placement.mesh = Mesh::Ribbon(center);
        }
    }

    fn add_text(&mut self, part: &'static str, transform: Transform, opacity: f32) {
        self.add(part, transform, opacity);
        if let Some(placement) = self.0.last_mut() {
            placement.is_text = true;
        }
    }
}

/// A front leg from the shoulder toward `target`. It never stretches, and the
/// elbow hangs lower the closer the paw is.
pub(crate) fn foreleg(shoulder: [f32; 2], target: [f32; 2], side: f32) -> Leg {
    let [dx, dy] = [target[0] - shoulder[0], target[1] - shoulder[1]];
    let distance = dx.hypot(dy).max(1.0);
    let length = distance.min(REACH);
    let [dx, dy] = [dx / distance, dy / distance];
    let sag = 22.0 + (REACH - length) * 0.42;
    let end = [shoulder[0] + dx * length, shoulder[1] + dy * length];
    let elbow = [
        shoulder[0] + dx * length * 0.5 - dy * side * sag,
        shoulder[1] + dy * length * 0.5 + dx * side * sag,
    ];
    [
        shoulder,
        mix_point(shoulder, elbow, 2.0 / 3.0),
        mix_point(end, elbow, 2.0 / 3.0),
        end,
        end,
    ]
}

fn curve_of([a, b, c, d, _]: Leg) -> Vec<[f32; 2]> {
    curve([a, b, c, d]).collect()
}

/// Paws and other loose parts are drawn around (300, 300).
fn centred([x, y]: [f32; 2], scale: [f32; 2]) -> Transform {
    Transform::about([X, X], 0.0, scale).then(Transform::translate(x - X, y - X))
}

fn place_paw(at: [f32; 2]) -> Transform {
    centred(at, [1.0, 1.0])
}
