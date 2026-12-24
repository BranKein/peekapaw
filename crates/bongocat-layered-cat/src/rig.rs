//! Where each part goes for the motion the cat is in.
//!
//! Coordinates are the art's own canvas pixels with y pointing down, the same
//! numbers `tools/peekapaw-art/build.py` draws with.

use crate::{CatInput, Pose};
use bongocat_agent_events::{AgentEvent, AgentEventKind, AgentSource};
use bongocat_render::{KeyPress, KeySide};
use std::{f32::consts::TAU, time::Duration};

pub(crate) const CANVAS: [f32; 2] = [660.0, 690.0];

/// Every part the rig draws; a layer list without one of them is refused.
pub(crate) const PARTS: [&str; 29] = [
    "tail",
    "body",
    "collar",
    "ear_left",
    "ear_right",
    "head",
    "blush",
    "eye_left",
    "eye_right",
    "eyes_closed",
    "eyes_happy",
    "eyes_squint",
    "nose",
    "mouth",
    "mouth_open",
    "keyboard",
    "arm",
    "paw",
    "paw_up",
    "paw_beans",
    "heart",
    "sparkle",
    "bubble",
    "badge_finished",
    "badge_attention",
    "label_claude",
    "label_codex",
    "label_t3",
    "sweat",
];

const HEAD_PIVOT: [f32; 2] = [300.0, 462.0];
const FEET: [f32; 2] = [300.0, 668.0];
const BUBBLE_TIP: [f32; 2] = [462.0, 130.0];
const BLINK_PERIOD: f32 = 4.6;
const BLINK_CLOSED: f32 = 0.16;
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

#[derive(Clone, Copy, Debug)]
pub(crate) struct Placement {
    pub(crate) part: &'static str,
    pub(crate) transform: Transform,
    pub(crate) opacity: f32,
    pub(crate) order: i32,
    pub(crate) is_text: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Paw {
    press: Option<KeyPress>,
    /// `1` when it has just hit a key, falling to `0`.
    tap: f32,
    /// How recently it typed; a typing paw hovers over the keys.
    typing: f32,
    /// Sideways offset, so consecutive keys do not land on one spot.
    reach: f32,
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

/// Move toward `target` at a rate independent of the frame rate.
fn ease(value: &mut f32, target: f32, rate: f32, step: f32) {
    *value = mix(*value, target, 1.0 - (-rate * step).exp());
}

/// Overshoots once and settles at `1`.
fn pop(progress: f32) -> f32 {
    let t = progress.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * t * t * t + 1.7 * t * t
}

impl Rig {
    pub(crate) fn place(
        &mut self,
        pose: Pose,
        input: &CatInput,
        event: Option<(AgentEvent, Duration)>,
        click_age: Option<Duration>,
        now: Duration,
    ) -> Vec<Placement> {
        let step = self.last.map_or(0.0, |last| {
            now.saturating_sub(last).as_secs_f32().min(MAXIMUM_STEP)
        });
        self.last = Some(now);
        // Kept small so the sines stay precise after days of running.
        let time = (now.as_secs_f64() % 3600.0) as f32;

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
        ease(&mut self.gaze[0], input.gaze[0], 14.0, step);
        ease(&mut self.gaze[1], input.gaze[1], 14.0, step);
        for (index, side) in [KeySide::Left, KeySide::Right].into_iter().enumerate() {
            let press = input.latest_press(side);
            let clicking = side == KeySide::Right && input.mouse_left_down;
            let paw = &mut self.paws[index];
            if press.is_some() && press != paw.press {
                paw.tap = 1.0;
                paw.typing = 1.0;
                // Any spread will do; it must only differ from the last one.
                paw.reach = if paw.reach > 0.0 { -16.0 } else { 18.0 };
            } else if clicking {
                paw.tap = 1.0;
            }
            paw.press = press;
            let held = if press.is_some() || clicking {
                0.8
            } else {
                0.0
            };
            ease(&mut paw.tap, held, 16.0, step);
            ease(&mut paw.typing, held, 1.8, step);
        }

        let click = click_age.map_or(0.0, |age| {
            if pose == Pose::Clicked {
                age.as_secs_f32()
            } else {
                0.0
            }
        });
        let event_age = event.map_or(0.0, |(_, age)| age.as_secs_f32());

        // The whole cat: breathing, hops and squashes, with the feet planted.
        let breath = (time * TAU / 3.6).sin();
        let hop = if pose == Pose::AgentFinished && event_age < 1.8 {
            (event_age * TAU / 1.2).sin().abs() * 34.0 * (1.0 - event_age / 1.8)
        } else if pose == Pose::AgentNeedsAttention && event_age < 0.5 {
            (event_age * TAU).sin().abs() * 16.0
        } else {
            0.0
        };
        let squash = if click > 0.0 {
            (click * 26.0).cos() * (-click * 7.0).exp() * 0.11
        } else {
            0.0
        };
        let cat = Transform::about(
            FEET,
            0.0,
            [1.0 + squash * 0.7, 1.0 - squash + breath * 0.004],
        )
        .then(Transform::translate(0.0, -hop));

        let [gaze_x, gaze_y] = [self.gaze[0], -self.gaze[1]];
        let nuzzle = (time * TAU / 1.5).sin();
        let shy = (time * TAU / 1.9).sin();
        let perk = self.wave;
        let typing = self.paws[0].tap - self.paws[1].tap;
        let tilt = gaze_x * 2.0
            + self.pet * (nuzzle * 5.0)
            + self.wave * 5.0
            + self.cover * shy * 1.6
            + typing * 0.8;
        let bob = breath * 1.6 + self.cover * 7.0 + self.pet * 5.0 - self.cheer * 4.0
            + (self.paws[0].tap + self.paws[1].tap) * 1.5;
        let head = Transform::about(HEAD_PIVOT, tilt, [1.0, 1.0])
            .then(Transform::translate(gaze_x * 5.0, gaze_y * 3.0 + bob))
            .then(cat);
        // The face slides further than the head, which reads as turning.
        let face = Transform::translate(gaze_x * 7.0, gaze_y * 5.0).then(head);

        let mut scene = Scene::default();
        let wag = (time * TAU / mix(3.4, 0.9, self.pet.max(self.cheer))).sin();
        scene.add(
            "tail",
            Transform::about([402.0, 630.0], wag * 7.0 - 2.0, [1.0, 1.0]).then(cat),
            1.0,
        );
        scene.add("body", cat, 1.0);
        scene.add("collar", cat, 1.0);
        scene.add(
            "keyboard",
            Transform::translate(0.0, (self.paws[0].tap + self.paws[1].tap) * 1.2),
            1.0,
        );

        // Arms go behind the head while typing and in front of it when raised.
        let raise = |index: usize| {
            let wave = if index == 1 { self.wave } else { 0.0 };
            smooth(self.cover.max(self.cheer).max(wave))
        };
        for index in 0..2 {
            if raise(index) < 0.2 {
                self.arm(&mut scene, index, raise(index), time, hop, cat);
            }
        }

        let flick = if (time % 5.3) < 0.18 { 1.0 } else { 0.0 };
        let droop = self.pet * 20.0 + self.cover * 9.0 - perk * 5.0;
        scene.add(
            "ear_left",
            Transform::about(
                [190.0, 260.0],
                -droop - flick * 6.0,
                [1.0, 1.0 + perk * 0.05],
            )
            .then(head),
            1.0,
        );
        scene.add(
            "ear_right",
            Transform::about([410.0, 260.0], droop, [1.0, 1.0 + perk * 0.05]).then(head),
            1.0,
        );
        scene.add("head", head, 1.0);
        let glow = 0.72 + 0.28 * self.pet.max(self.cheer).max(self.cover);
        scene.add(
            "blush",
            Transform::about([300.0, 413.0], 0.0, [1.0, 1.0 + self.pet * 0.15]).then(face),
            glow,
        );

        let blinking = (time % BLINK_PERIOD) < BLINK_CLOSED;
        let eyes = match pose {
            Pose::Clicked => "eyes_squint",
            Pose::Petted | Pose::AgentFinished => "eyes_happy",
            Pose::CoveringEyes => "eyes_closed",
            Pose::Idle | Pose::AgentNeedsAttention if blinking => "eyes_closed",
            Pose::Idle | Pose::AgentNeedsAttention => "",
        };
        let widen = 1.0 + self.wave * 0.1;
        for (part, x) in [("eye_left", 220.0), ("eye_right", 380.0)] {
            scene.add(
                part,
                Transform::about([x, 364.0], 0.0, [widen, widen])
                    .then(Transform::translate(gaze_x * 5.0, gaze_y * 5.0))
                    .then(face),
                f32::from(eyes.is_empty()),
            );
        }
        for part in ["eyes_closed", "eyes_happy", "eyes_squint"] {
            scene.add(part, face, f32::from(eyes == part));
        }
        scene.add("nose", face, 1.0);
        let open = matches!(pose, Pose::AgentFinished | Pose::Clicked)
            || (pose == Pose::AgentNeedsAttention && (time * 2.2).fract() < 0.55);
        scene.add("mouth", face, f32::from(!open));
        let mouth = if pose == Pose::AgentFinished {
            1.0
        } else {
            0.72
        };
        scene.add(
            "mouth_open",
            Transform::about([300.0, 408.0], 0.0, [mouth, mouth]).then(face),
            f32::from(open),
        );
        scene.add(
            "sweat",
            Transform::translate(0.0, (time * TAU / 1.9).sin() * 3.0).then(head),
            smooth(self.cover * 2.0 - 1.0),
        );

        for index in 0..2 {
            if raise(index) >= 0.2 {
                self.arm(&mut scene, index, raise(index), time, hop, cat);
            }
        }

        for index in 0..3 {
            let phase = (time * 0.55 + index as f32 / 3.0).fract();
            let x = [172.0, 300.0, 420.0][index] + (phase * TAU + index as f32).sin() * 12.0;
            let size = 0.55 + 0.45 * phase;
            scene.add(
                "heart",
                Transform::about([300.0, 300.0], (phase * TAU).sin() * 10.0, [size, size]).then(
                    Transform::translate(x - 300.0, mix(200.0, 50.0, phase) - 300.0),
                ),
                self.pet * (phase * TAU * 0.5).sin(),
            );
        }
        for index in 0..4 {
            // Around the head: twinkling when finished, bursting on a click.
            let (x, y) = [(62.0, 262.0), (110.0, 92.0), (300.0, 96.0), (548.0, 246.0)][index];
            let (opacity, size, point) = if click > 0.0 {
                let burst = smooth(click / 0.4);
                (
                    1.0 - smooth((click - 0.3) / 0.4),
                    0.7,
                    mix_point([300.0, 300.0], [x, y], 0.72 + 0.28 * burst),
                )
            } else {
                let twinkle = (time * 1.1 + index as f32 * 0.27).fract();
                let light = (twinkle * TAU * 0.5).sin();
                (self.cheer * light, 0.45 + 0.6 * light, [x, y])
            };
            scene.add(
                "sparkle",
                Transform::about([300.0, 300.0], 0.0, [size, size])
                    .then(Transform::translate(point[0] - 300.0, point[1] - 300.0)),
                opacity,
            );
        }

        self.bubble(&mut scene, event);
        scene.0
    }

    fn arm(
        &self,
        scene: &mut Scene,
        index: usize,
        raise: f32,
        time: f32,
        hop: f32,
        cat: Transform,
    ) {
        let side = if index == 0 { -1.0 } else { 1.0 };
        let paw = self.paws[index];
        let wave = if index == 1 { smooth(self.wave) } else { 0.0 };
        let cheer = smooth(self.cheer);
        let cover = smooth(self.cover);
        let lift = paw.typing * 24.0 * (1.0 - paw.tap);
        // A resting paw stays on the keyboard while the body hops.
        let mut target = [
            300.0 + side * 92.0 + paw.reach * paw.typing,
            602.0 - lift + paw.tap * 7.0 + hop * raise,
        ];
        let shake = (time * TAU / 0.55).sin();
        target = mix_point(target, [300.0 + side * 204.0, 392.0 + shake * 7.0], cheer);
        target = mix_point(target, [512.0 + shake * 13.0, 330.0], wave);
        target = mix_point(target, [300.0 + side * 77.0, 372.0], cover);
        let turn = cheer * side * 14.0 + wave * (12.0 + shake * 13.0) - cover * side * 14.0;
        let size = 1.0 + cover * 0.2;

        let shoulder = [
            300.0 + side * mix(70.0, 80.0, raise),
            mix(512.0, 552.0, raise),
        ];
        let [dx, dy] = [target[0] - shoulder[0], target[1] - shoulder[1]];
        // The arm is drawn hanging from (300, 200) to (300, 330), and its end has
        // to stay hidden under the paw.
        let arm = Transform::about([300.0, 200.0], 0.0, [1.0, (dx.hypot(dy) + 6.0) / 130.0])
            .then(Transform::about(
                [300.0, 200.0],
                dy.atan2(dx).to_degrees() - 90.0,
                [1.0, 1.0],
            ))
            .then(Transform::translate(
                shoulder[0] - 300.0,
                shoulder[1] - 200.0,
            ))
            .then(cat);
        scene.add("arm", arm, 1.0);
        let hand = Transform::about([300.0, 300.0], turn, [size, size])
            .then(Transform::translate(target[0] - 300.0, target[1] - 300.0))
            .then(cat);
        let hiding = cover >= 0.5;
        let beans = !hiding && cheer.max(wave) > 0.5;
        scene.add("paw", hand, f32::from(!beans && !hiding));
        scene.add("paw_up", hand, f32::from(hiding));
        scene.add("paw_beans", hand, f32::from(beans));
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
/// number of them; what is not wanted is added with no opacity.
#[derive(Default)]
struct Scene(Vec<Placement>);

impl Scene {
    fn add(&mut self, part: &'static str, transform: Transform, opacity: f32) {
        self.0.push(Placement {
            part,
            transform,
            opacity,
            order: self.0.len() as i32,
            is_text: false,
        });
    }

    fn add_text(&mut self, part: &'static str, transform: Transform, opacity: f32) {
        self.add(part, transform, opacity);
        if let Some(placement) = self.0.last_mut() {
            placement.is_text = true;
        }
    }
}
