//! Where each part goes for the motion the cat is in.
//!
//! Coordinates are the art's own canvas pixels with y pointing down, the same
//! numbers `tools/peekapaw-art/build.py` draws with. The cats share every number
//! here except those in their `Shape`.

use crate::{
    CatInput, Pose, Shape,
    motion::{GROOM_DURATION, Motion, Part, Play, Startle, Swipe, YAWN_DURATION, shoulder, twitch},
    outing::Outing,
    work::Pile,
};
use std::{f32::consts::TAU, time::Duration};

pub(crate) const CANVAS: [f32; 2] = [640.0, 620.0];

/// Every part the rig draws; a layer list without one of them is refused.
pub(crate) const PARTS: [&str; 91] = [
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
    "notice_round",
    "notice_pill",
    "notice_note",
    "note_tape",
    "notice_card",
    "badge_finished",
    "badge_attention",
    "badge_track",
    "badge_arc",
    "print",
    "ear_folded_left",
    "ear_folded_right",
    "ear_back_left",
    "ear_back_right",
    "mouth_angry",
    "mouth_o",
    "eyes_angry",
    "eyes_smile",
    "eye_wink_left",
    "eye_wink",
    "head_back",
    "body_back",
    "tail_back",
    "body_lie",
    "shade_lie_rest",
    "shade_lie_flop",
    "shade_lie_bat",
    "shade_lie_hug",
    "arm",
    "paw_lie",
    "yarn",
    "yarn_blue",
    "yarn_gold",
    "yarn_green",
    "yarn_violet",
    "wheel_stand",
    "wheel",
    "mouse_run",
    "mouse_leg",
    "paper",
    "paper_cover",
    "drop",
    "sigh",
    "spiral",
    "thread",
    "mark_angry",
    "mark_surprise",
    "swat",
    "walk_body",
    "walk_marks",
    "walk_leg",
    "walk_leg_far",
    "walk_haunch",
    "walk_haunch_far",
    "walk_paw",
    "walk_paw_far",
];

pub(crate) const X: f32 = 300.0;
pub(crate) const HEAD_Y: f32 = 208.0;
const EYE_Y: f32 = 212.0;
/// The middle of the whiskers; the cats differ by less than two.
const WHISKERS_Y: f32 = 247.0;
const CHIN: [f32; 2] = [X, 280.0];
const FEET: [f32; 2] = [X, 500.0];
const BLINK_PERIOD: f32 = 4.3;
const BLINK_CLOSED: f32 = 0.13;
/// How far a drowsy eye's upper lid hangs down, as a part of being shut.
const DROWSY_LID: f32 = 0.6;
/// The furthest the head tilts to its left while it calls or looks around.
const TILT: f32 = 10.0;
/// So many jobs at once are too many for a cat. Then its head spins this often, and for
/// so many seconds.
pub(crate) const TOO_MANY: usize = 4;
const DIZZY_PERIOD: f32 = 30.0;
const DIZZY: f32 = 3.0;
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
/// How long a part quivers after it was let go.
const QUIVER: f32 = 0.45;
/// How long the cheek and the eye twitch when whiskers are touched.
const CHEEK_TWITCH: Duration = Duration::from_millis(350);
/// How far from the middle of the tail a finger still touches it, and how much
/// further a part must be left behind until it is let go.
const TAIL_REACH: f32 = 26.0;
const LET_GO: f32 = 12.0;
/// A longer pause between frames is a stall or a hidden window, not motion.
const MAXIMUM_STEP: f32 = 0.1;

/// A 2D affine map, `[a c x; b d y]`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Transform([f32; 6]);

impl Transform {
    pub(crate) fn translate(x: f32, y: f32) -> Self {
        Self([1.0, 0.0, 0.0, 1.0, x, y])
    }

    /// Scale, then rotate, about `pivot`.
    pub(crate) fn about(pivot: [f32; 2], degrees: f32, scale: [f32; 2]) -> Self {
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
    pub(crate) fn then(self, outer: Self) -> Self {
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

    /// The point that `apply` brings here.
    fn undo(self, [px, py]: [f32; 2]) -> [f32; 2] {
        let [a, b, c, d, x, y] = self.0;
        let (px, py, area) = (px - x, py - y, a * d - b * c);
        [(d * px - c * py) / area, (a * py - b * px) / area]
    }

    /// Keep the line from `base` to `end` in place and bring `tip` to `target`.
    fn bend(base: [f32; 2], end: [f32; 2], tip: [f32; 2], target: [f32; 2]) -> Self {
        let normal = [base[1] - end[1], end[0] - base[0]];
        let height = normal[0] * (tip[0] - base[0]) + normal[1] * (tip[1] - base[1]);
        let [x, y] = [(target[0] - tip[0]) / height, (target[1] - tip[1]) / height];
        let offset = normal[0] * base[0] + normal[1] * base[1];
        Self([
            1.0 + x * normal[0],
            y * normal[0],
            x * normal[1],
            1.0 + y * normal[1],
            -x * offset,
            -y * offset,
        ])
    }

    fn mix(self, to: Self, amount: f32) -> Self {
        Self(std::array::from_fn(|index| {
            mix(self.0[index], to.0[index], amount)
        }))
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Mesh {
    /// The part as it was drawn.
    Quad,
    /// A straight strip bent along these points.
    Ribbon(Vec<[f32; 2]>),
    /// One of the snapshot's texts, in this box.
    Line(usize, [f32; 4]),
}

#[derive(Clone, Debug)]
pub(crate) struct Placement {
    pub(crate) part: &'static str,
    pub(crate) mesh: Mesh,
    pub(crate) transform: Transform,
    pub(crate) opacity: f32,
    pub(crate) order: i32,
    pub(crate) is_text: bool,
    /// What the part's own colors are multiplied by.
    pub(crate) tint: [f32; 4],
    /// Looks right at however few frames, and so does not ask for more.
    pub(crate) paced: bool,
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
#[derive(Clone, Debug, Default)]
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
    /// How much of the desk mouse there is: `0` when the user wants none.
    mouse_shown: f32,
    mouse_offset: [f32; 2],
    /// For either paw, how far it is out and where to.
    bat: [f32; 2],
    bat_target: [[f32; 2]; 2],
    /// The side that hits hard, and how fresh the hit is.
    swat: [f32; 2],
    /// How far chest and head lean over from the seat, in degrees.
    lean: f32,
    knead: f32,
    yawn: f32,
    groom: f32,
    /// `1` while the paw is at the mouth, `0` while it wipes the cheek.
    lick: f32,
    groom_target: [f32; 2],
    anger: f32,
    surprise: f32,
    wink: f32,
    /// `1` with the back to us.
    turned: f32,
    fold: [Spring; 2],
    whiskers: [Spring; 2],
    /// The cheek and the eye above the whiskers.
    twinge: [f32; 2],
    tail: Spring,
    /// Where the tail would be if nobody touched it, as far as it shows.
    tail_at: Vec<[f32; 2]>,
    /// Where the last frame put the head, to tell what the pointer touches.
    head: Option<Transform>,
    play: PlayState,
    pub(crate) pile: Pile,
    /// `1` with a few jobs at work, and `1` with too many.
    busy: f32,
    tired: f32,
}

/// A part that gives way to a finger and springs back.
#[derive(Clone, Copy, Debug, Default)]
struct Spring {
    /// `1` as far as it goes.
    out: f32,
    /// The way it gives, `-1` or `1`.
    way: f32,
    let_go: Option<Duration>,
}

impl Spring {
    fn advance(&mut self, out: f32, step: f32, now: Duration) {
        if out > 0.0 {
            self.let_go = None;
        } else if self.out > 0.1 && self.let_go.is_none() {
            self.let_go = Some(now);
        }
        ease(&mut self.out, out, 20.0, step);
    }

    /// Swings about zero for a moment after it was let go.
    fn quiver(&self, now: Duration) -> f32 {
        self.let_go.map_or(0.0, |at| {
            let age = now.saturating_sub(at).as_secs_f32() / QUIVER;
            (age * TAU * 2.0).sin() * (1.0 - age).max(0.0)
        })
    }
}

/// The eased values of what the cat plays.
#[derive(Clone, Copy, Debug, Default)]
struct PlayState {
    plan: Plan,
    /// `1` lying down.
    lie: f32,
    /// How much of each `Lying` there is.
    weights: [f32; 4],
    /// Head, arm and paws, as `Lying::pose` lists them.
    pose: [f32; 15],
    yarn: f32,
}

/// The ways to lie in the side view.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Lying {
    #[default]
    Rest,
    /// The head tipped over, with a smile.
    Flop,
    /// One paw at the yarn.
    Bat,
    /// The yarn between both paws.
    Hug,
}

impl Lying {
    const SHADES: [&str; 4] = [
        "shade_lie_rest",
        "shade_lie_flop",
        "shade_lie_bat",
        "shade_lie_hug",
    ];

    /// The head's center and angle; the reaching leg's start, bend and end; then
    /// place and angle of its paw and of the other one.
    fn pose(self) -> [f32; 15] {
        match self {
            Self::Rest => [
                196.0, 416.0, -7.0, 232.0, 484.0, 190.0, 492.0, 150.0, 491.0, 136.0, 491.0, 0.0,
                206.0, 495.0, 0.0,
            ],
            Self::Flop => [
                192.0, 430.0, -30.0, 232.0, 480.0, 180.0, 494.0, 128.0, 490.0, 112.0, 490.0, -6.0,
                238.0, 495.0, 0.0,
            ],
            Self::Bat => [
                198.0, 404.0, -9.0, 176.0, 484.0, 158.0, 474.0, 132.0, 456.0, 118.0, 452.0, -14.0,
                214.0, 495.0, 0.0,
            ],
            Self::Hug => [
                200.0, 388.0, 8.0, 208.0, 484.0, 190.0, 488.0, 172.0, 486.0, 158.0, 482.0, 58.0,
                234.0, 482.0, -58.0,
            ],
        }
    }
}

/// What a play asks for at one moment.
#[derive(Clone, Copy, Debug, Default)]
struct Plan {
    lying: Option<Lying>,
    /// Rolling, or how far down the paw is that bats.
    swing: f32,
    /// While there is one, the ball of yarn: its center and size.
    yarn: Option<[f32; 3]>,
    /// The paw that reaches for it from the seat.
    paw: f32,
}

/// Kept small so the sines stay precise after days of running.
fn seconds(now: Duration) -> f32 {
    (now.as_secs_f64() % 3600.0) as f32
}

/// Rises and falls once between two moments.
fn bump(at: f32, from: f32, to: f32) -> f32 {
    (((at - from) / (to - from)).clamp(0.0, 1.0) * TAU * 0.5).sin()
}

impl Plan {
    fn at(play: Play, at: f32) -> Self {
        let end = play.duration().as_secs_f32();
        match play {
            Play::Roll => Self {
                lying: (at < end - 0.8).then_some(if (1.4..end - 1.6).contains(&at) {
                    Lying::Flop
                } else {
                    Lying::Rest
                }),
                swing: 0.5 - 0.5 * ((at - 1.4).max(0.0) * TAU / 1.5).cos(),
                ..Self::default()
            },
            Play::Yarn => {
                // Each tap sends it off, and it rolls back; after the last it is gone.
                let taps = [2.0, 3.6, 5.2];
                let away = taps[..2]
                    .iter()
                    .map(|tap| bump(at, *tap, tap + 1.2) * 88.0)
                    .sum::<f32>();
                let gone = smooth((at - taps[2]) / 0.8) * 130.0;
                let come = 1.0 - smooth(at / 1.4);
                Self {
                    lying: None,
                    swing: taps.iter().map(|tap| bump(at, tap - 0.3, tap + 0.3)).sum(),
                    yarn: (at < taps[2] + 0.7).then_some([
                        470.0 + (come * 130.0).max(away).max(gone),
                        476.0,
                        36.0,
                    ]),
                    paw: taps
                        .iter()
                        .map(|tap| smooth(bump(at, tap - 0.55, tap + 0.55) * 1.5))
                        .sum(),
                }
            }
            Play::YarnLying => {
                let taps = [3.2, 4.4, 5.6];
                let away = taps
                    .iter()
                    .map(|tap| bump(at, *tap, tap + 0.9) * 22.0)
                    .sum::<f32>();
                let hold = smooth((at - 6.6) / 0.6) * (1.0 - smooth((at - 11.0) / 0.8));
                let come = 1.0 - smooth((at - 1.3) / 0.9);
                let leave = smooth((at - 11.0) / 0.8);
                Self {
                    lying: (at < end - 0.8).then_some(match at {
                        2.2..6.8 => Lying::Bat,
                        6.8..11.0 => Lying::Hug,
                        _ => Lying::Rest,
                    }),
                    swing: if at < 6.8 {
                        // Lifted before each tap, and down with it.
                        taps.iter()
                            .map(|tap| {
                                bump(at, *tap - 0.1, tap + 0.3) - 3.0 * bump(at, tap - 0.6, *tap)
                            })
                            .sum()
                    } else {
                        ((at - 6.8) * TAU / 1.3).sin()
                    },
                    yarn: (1.3..11.8).contains(&at).then_some([
                        84.0 - away - (come + leave) * 42.0 + hold * 112.0,
                        462.0 + hold * 12.0,
                        33.0,
                    ]),
                    paw: 0.0,
                }
            }
        }
    }

    fn look(&self) -> [f32; 2] {
        match (self.lying, self.yarn) {
            (Some(Lying::Bat), _) => [-0.9, 0.5],
            (Some(Lying::Hug), _) => [0.0, 0.8],
            (Some(_), None) => [0.0, 0.1],
            (Some(_), Some(_)) => [-0.8, 0.5],
            (None, Some(_)) => [0.9, 0.8],
            (None, None) => [0.0; 2],
        }
    }
}

fn mix(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

fn mix_point(from: [f32; 2], to: [f32; 2], amount: f32) -> [f32; 2] {
    [mix(from[0], to[0], amount), mix(from[1], to[1], amount)]
}

pub(crate) fn smooth(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

/// Whether the next blink is only a frame or two away. It closes the eyes too
/// quickly to be noticed late.
pub(crate) fn about_to_blink(now: Duration) -> bool {
    until_blink(now).is_zero()
}

/// How long until [`about_to_blink`].
pub(crate) fn until_blink(now: Duration) -> Duration {
    Duration::from_secs_f32((BLINK_PERIOD - 0.035 - blink_phase(now)).max(0.0))
}

fn blink_phase(now: Duration) -> f32 {
    (now.as_secs_f64() % 3600.0) as f32 % BLINK_PERIOD
}

/// Move toward `target` at a rate independent of the frame rate.
pub(crate) fn ease(value: &mut f32, target: f32, rate: f32, step: f32) {
    *value = mix(*value, target, 1.0 - (-rate * step).exp());
}

/// Overshoots once and settles at `1`.
pub(crate) fn pop(progress: f32) -> f32 {
    let t = progress.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * t * t * t + 1.7 * t * t
}

/// A cubic curve as a run of points.
pub(crate) fn curve(points: [[f32; 2]; 4]) -> impl Iterator<Item = [f32; 2]> {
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
        let time = seconds(now);
        self.advance_moods(pose, motion, step, now);
        self.advance(pose, motion, input, step, first, now);
        let event = motion.event(now);
        let event_age = event.map_or(0.0, |(_, age)| age.as_secs_f32());
        let click = motion
            .click_age(now)
            .filter(|_| pose == Pose::Clicked)
            .map_or(0.0, |age| age.as_secs_f32());
        let startle = (pose == Pose::Clicked).then(|| motion.startle());
        let waking = motion.wake_age(now).map(|age| age.as_secs_f32());
        let turned = smooth(self.turned);
        let behind = turned > 0.5;
        let front = f32::from(!behind);
        let lie = smooth(self.play.lie);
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
        ))
        // Turning around narrows it for a moment.
        .then(Transform::about(
            FEET,
            0.0,
            [1.0 - 0.3 * (turned * TAU * 0.5).sin(), 1.0],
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
            + self.wink * 9.0
            - self.tired * 5.0
            // Flinches away from a touched cheek.
            + (self.twinge[0] - self.twinge[1]) * 3.0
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
                    + self.tired * (12.0 + (time * 2.4).sin() * 4.0)
                    - self.yawn * 9.0
                    - self.surprise * 10.0,
            ))
            .then(upper);
        let [flop, bat, hug] = [1, 2, 3].map(|way| self.play.weights[way]);
        let roll = flop * self.play.plan.swing;
        let head = head.mix(self.lying_head(roll, breath).then(cat), lie);

        let outing = input.outing();
        let head = outing.head(time).unwrap_or(head);

        let mut scene = Scene::default();

        // Lying down squeezes one body into the other and swaps them midway,
        // where the two outlines are about the same.
        let low = loaf.max(lie);
        let down = (low / 0.5).min(1.0);
        let up = ((loaf - 0.4) / 0.6).max(0.0);
        // On its side the head leaves the neck, which has to stay below it.
        let height = if lie > 0.0 { 0.5 } else { 0.75 };
        let body = Transform::about(FEET, 0.0, [mix(1.0, 1.2, down), mix(1.0, height, down)])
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
        let lie_up = ((lie - 0.4) / 0.6).max(0.0);
        let on_side = Transform::about(
            [335.0, 504.0],
            0.0,
            [
                mix(0.85, 1.0, lie_up) + roll * 0.012,
                mix(1.32, 1.0, lie_up) + breath * 0.015 - roll * 0.02,
            ],
        )
        .then(cat);
        let sitting = f32::from(low < 0.62);
        let standing = 1.0 - smooth(low * 3.0);
        self.tail(
            &mut scene,
            shape,
            now,
            front * (1.0 - smooth(loaf * 2.5 - 0.7)),
            cat,
        );
        for side in [-1.0, 1.0] {
            scene.add(
                "hind",
                Transform::translate(side * (shape.body - 34.0), 0.0).then(cat),
                standing * (1.0 - lift),
            );
        }
        scene.add("body", body, sitting * front);
        scene.add(
            "shade",
            body,
            sitting * front * (1.0 - sleep.max((low * 3.0).min(1.0))),
        );
        scene.add("body_back", body, sitting * (1.0 - front));
        scene.add("shade_asleep", body, sitting * sleep * standing);
        scene.add("body_loaf", lying, smooth(up * 5.0));
        scene.add("shade_loaf", lying, smooth(loaf * 4.0 - 3.0));

        let desk = (1.0 - lift) * outing.desk();
        scene.add("keyboard", Transform::translate(0.0, taps * 1.2), desk);
        let legs = [-1.0, 1.0].map(|side| self.leg(side, shape, lean, time));
        for (paw, leg) in self.paws.iter().zip(&legs) {
            // The key nearest the paw in the middle row, the first one it does not hide.
            let column = ((leg[4][0] - 142.3) / 27.8).round().clamp(0.0, 10.0);
            scene.add(
                "key",
                Transform::translate(142.3 + column * 27.8 - X, 550.5 - X + taps * 1.2),
                desk * front * smooth(paw.tap * 1.6 - 0.4),
            );
        }
        let [mouse_x, mouse_y] = self.mouse_shift();
        scene.add(
            "mouse",
            Transform::translate(mouse_x, mouse_y),
            desk * self.mouse_shown,
        );
        self.pile.place(&mut scene, time, desk);
        // On top of the keyboard, which the seated cat's paws are, too.
        scene.add("body_lie", on_side, smooth(lie_up * 5.0));
        for (part, weight) in Lying::SHADES.iter().zip(self.play.weights) {
            scene.add(part, on_side, weight * smooth(lie * 4.0 - 3.0));
        }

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
            let shown = standing * front * f32::from(!self.raised(index));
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

        // It lashes: quickly over, and a moment of rest at either end.
        let lash = ((time * TAU / 0.8).sin() * 1.6).clamp(-1.0, 1.0) * 0.5 + 0.5;
        let away = self.tail_away(now);
        let tail = |away: f32| {
            curve([
                [X, 483.0],
                [X, 518.0],
                [X + 100.0, 522.0],
                [X + 120.0, 493.0],
            ])
            .chain(
                curve([
                    [X + 120.0, 493.0],
                    [X + 136.0 + away * 0.3, 469.0],
                    [X + 110.0 + lash * 30.0 + away * 0.8, 447.0],
                    [X + 124.0 + lash * 34.0 + away * 1.3, 423.0],
                ])
                .skip(1),
            )
            .collect::<Vec<_>>()
        };
        if behind {
            self.tail_at = tail(0.0)
                .into_iter()
                .map(|point| cat.apply(point))
                .collect();
        }
        scene.add_ribbon("tail_back", tail(away), cat, 1.0 - front);
        // In front of the body, and of the head once it is held.
        let held = f32::from(hug > 0.5);
        let reaching = f32::from(bat > 0.5);
        let tucked = (1.0 - held) * (1.0 - reaching);
        self.lying_legs(&mut scene, cat, lie, [1.0 - held, tucked, tucked]);
        self.yarn(&mut scene, 1.0 - held);

        let seat_to = scene.0.len();
        outing.place_walker(&mut scene);
        let face_from = scene.0.len();
        let droop = self.pet * 9.0 + cover * 7.0 + sleep * 5.0 - self.wave * 4.0 + self.yawn * 13.0;
        let flick = twitch(now, sleep > 0.5).map_or((0.0, 0.0), |(side, age)| {
            (side, (age * TAU * 2.0).sin() * (1.0 - age) * 13.0)
        });
        let ears = [-1.0, 1.0].map(|side| {
            let pivot = [X + side * head_width * 0.59, HEAD_Y - head_height * 0.55];
            let quiver = self.fold[usize::from(side > 0.0)].quiver(now) * 13.0;
            Transform::about(
                pivot,
                side * droop + lag * 0.9 + quiver + if side == flick.0 { flick.1 } else { 0.0 },
                [1.0, 1.0],
            )
            .then(head)
        });
        for (index, (part, folded)) in [
            ("ear_left", "ear_folded_left"),
            ("ear_right", "ear_folded_right"),
        ]
        .into_iter()
        .enumerate()
        {
            // The tip bows as far as the folded drawing is high, which then takes over.
            let fold = self.fold[index].out;
            let bow = self.ear_bow(shape, index, fold.min(0.5) * 0.72);
            scene.add(part, bow.then(ears[index]), f32::from(fold < 0.5));
            scene.add(folded, ears[index], f32::from(fold >= 0.5));
        }
        let closing = match waking {
            // Shut for the shake, then one blink to get used to the light.
            Some(age) => f32::from(age < SHAKE || (0.86..0.96).contains(&age)),
            None if !matches!(pose, Pose::Batting | Pose::Angry)
                && blink_phase(now) < BLINK_CLOSED =>
            {
                1.0
            }
            None if pose == Pose::Idle => motion.slow_blink(now),
            None => 0.0,
        };
        // Too much is dizzying, but only now and then.
        let dizzy = pose == Pose::Idle && self.tired > 0.9 && time % DIZZY_PERIOD < DIZZY;
        let eyes = if dizzy {
            "spiral"
        } else {
            self.eyes(pose, startle, closing)
        };
        self.face(&mut scene, eyes, shape, head, closing, step);
        let open = match pose {
            Pose::AgentFinished => 0.85,
            Pose::Clicked if startle == Some(Startle::Squint) => 0.6,
            Pose::Lifted => 0.45,
            Pose::AgentNeedsAttention if (time * 2.2).fract() < 0.55 => 0.6,
            Pose::Grooming => 0.5 * self.lick,
            _ if self.yawn > 0.08 => self.yawn * 1.35,
            _ => 0.0,
        };
        let line = f32::from(open == 0.0);
        let (cross, round) = (self.anger.max(self.tired) > 0.5, self.surprise > 0.5);
        scene.add("mouth", head, line * f32::from(!cross && !round));
        scene.add("mouth_angry", head, line * f32::from(cross));
        scene.add("mouth_o", head, line * f32::from(round && !cross));
        scene.add(
            "mouth_open",
            Transform::about([X, 288.0], 0.0, [open, open])
                .then(Transform::translate(0.0, nose_y + 11.0 - 288.0))
                .then(head),
            f32::from(open > 0.0),
        );
        for (index, part) in ["whiskers_left", "whiskers_right"].into_iter().enumerate() {
            let side = index as f32 * 2.0 - 1.0;
            let whiskers = self.whiskers[index];
            let bend = whiskers.out * 26.0 + whiskers.quiver(now) * 9.0;
            scene.add(
                part,
                Transform::about(
                    [X + side * head_width * 0.72, nose_y + 8.0],
                    lag + side * whiskers.way * bend,
                    [1.0 - whiskers.out * 0.12, 1.0],
                )
                // The cheek pulls back and up.
                .then(Transform::translate(
                    side * self.twinge[index] * -4.0,
                    self.twinge[index] * -5.0,
                ))
                .then(head),
                1.0,
            );
        }
        if behind {
            for part in &mut scene.0[face_from..] {
                part.opacity = 0.0;
            }
        }
        let face_to = scene.0.len();
        outing.place_paws(&mut scene);
        let seat_again = scene.0.len();
        for (part, ear) in ["ear_back_left", "ear_back_right"].into_iter().zip(ears) {
            scene.add(part, ear, 1.0 - front);
        }
        scene.add("head_back", head, 1.0 - front);
        self.yarn(&mut scene, held);
        let raised = reaching * (1.0 - held);
        self.lying_legs(&mut scene, cat, lie, [held, held + raised, raised]);

        for (index, leg) in legs.iter().enumerate() {
            let shown = standing * front * f32::from(self.raised(index));
            scene.add_ribbon("leg_up", curve_of(*leg), cat, shown);
            scene.add("paw_up", place_paw(leg[4]).then(cat), shown);
        }
        let [side, hit] = self.swat;
        let [paw_x, paw_y] = legs[usize::from(side > 0.0)][4];
        scene.add(
            "swat",
            centred([paw_x - side * 13.0, paw_y - 40.0], [side, 1.0]).then(cat),
            hit,
        );
        // Sweat runs down beside the head, on both sides once it is too much.
        for (at, delay, shown) in [
            (
                [X + head_width + 8.0, 176.0],
                0.0,
                self.busy.max(self.tired),
            ),
            ([X - head_width - 10.0, 190.0], 0.5, self.tired),
        ] {
            let run = (time * 0.85 + delay).fract();
            scene.add(
                "drop",
                centred([at[0], at[1] + run * 26.0], [1.0; 2]).then(head),
                shown * front * smooth(run * 6.0) * (1.0 - smooth(run * 4.0 - 3.0)),
            );
            scene.pace();
        }
        scene.add(
            "sigh",
            centred([X - head_width - 28.0, 290.0], [1.0; 2]).then(head),
            self.tired * front * (0.5 + 0.5 * (time * 2.4).sin()),
        );
        scene.pace();
        let throb = 1.0 + (time * TAU / 0.5).sin() * 0.08;
        scene.add(
            "mark_angry",
            centred([X + (head_width + 16.0).max(110.0), 112.0], [throb; 2]),
            self.anger * front,
        );
        let size = pop(click / 0.2).max(0.01);
        scene.add(
            "mark_surprise",
            centred([X + 142.0, 104.0], [size; 2]),
            self.surprise,
        );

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
            let (opacity, size, point) = if click > 0.0 && startle == Some(Startle::Squint) {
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
        self.head = Some(head);
        if outing.is_seated() {
            let seat = outing.seat();
            let seat_parts = scene.0.iter_mut().enumerate();
            let walker = seat_to..face_from;
            for (_, part) in seat_parts.filter(|(index, _)| !walker.contains(index)) {
                part.transform = part.transform.then(seat);
            }
        } else {
            for (index, part) in scene.0.iter_mut().enumerate() {
                let face = (face_from..face_to).contains(&index) && outing != Outing::Gone;
                let away =
                    (seat_to..face_from).contains(&index) || (face_to..seat_again).contains(&index);
                if !face && !away {
                    part.opacity = 0.0;
                }
            }
        }
        scene.0
    }

    /// Bend an ear's tip towards the middle of its foot, and to wherever the mood
    /// puts it.
    fn ear_bow(&self, shape: &Shape, index: usize, fold: f32) -> Transform {
        let side = index as f32 * 2.0 - 1.0;
        let [width, height] = shape.head;
        let [base, tip, end] = ear(shape, side);
        let at = |x: f32, y: f32| [X + side * x, HEAD_Y - y];
        let angry = drooping_tip(shape, side);
        let surprised = at(width * 0.68, height * 0.86 + shape.ear * 1.1);
        let target = mix_point(tip, mix_point(base, end, 0.5), fold);
        let target = mix_point(target, surprised, self.surprise);
        let down = self.anger.max(self.tired);
        Transform::bend(base, end, tip, mix_point(target, angry, down))
    }

    #[cfg(test)]
    pub(crate) fn folds(&self) -> [f32; 2] {
        self.fold.map(|ear| ear.out)
    }

    /// How far the whiskers and the tail give way.
    #[cfg(test)]
    pub(crate) fn given_way(&self) -> [f32; 3] {
        [self.whiskers[0].out, self.whiskers[1].out, self.tail.out]
    }

    #[cfg(test)]
    pub(crate) fn tail_tip(&self) -> [f32; 2] {
        self.tail_at[self.tail_at.len() - 5]
    }

    /// What a finger at this point of the canvas touches, by where the last frame
    /// put it. `held` is what it touched before, which reaches a little further.
    pub(crate) fn touches(
        &self,
        shape: &Shape,
        pose: Pose,
        point: [f32; 2],
        held: Option<Part>,
    ) -> Option<Part> {
        if matches!(pose, Pose::Playing | Pose::Lifted | Pose::CoveringEyes) {
            return None;
        }
        let asleep = matches!(pose, Pose::SleepingUpright | Pose::SleepingLoaf);
        let near = |part| if held == Some(part) { LET_GO } else { 0.0 };
        if pose != Pose::Sulking {
            let ears = self.touches_ear(shape, point);
            if !asleep
                && pose != Pose::Angry
                && let Some(index) = ears.iter().position(|ear| *ear)
            {
                return Some(Part::Ear(index as f32 * 2.0 - 1.0));
            }
            // The paws are busy with the pointer anyway.
            if pose == Pose::Batting {
                return None;
            }
            if let Some([x, y]) = self.head.map(|head| head.undo(point)) {
                let side = if x < X { -1.0 } else { 1.0 };
                let whiskers = Part::Whiskers(side);
                let out = (x - X) * side - shape.head[0] * 0.72;
                let more = near(whiskers);
                if (-2.0 - more..56.0 + more).contains(&out) && (y - WHISKERS_Y).abs() < 28.0 + more
                {
                    return Some(whiskers);
                }
            }
        }
        // What is in front of the tail is the body, unless we see its back.
        let hidden = pose != Pose::Sulking && (point[0] - X).abs() < shape.body * 0.95;
        let reach = TAIL_REACH + near(Part::Tail);
        let on_tail = |at: &[f32; 2]| (at[0] - point[0]).hypot(at[1] - point[1]) < reach;
        (!hidden && self.tail_at.iter().any(on_tail)).then_some(Part::Tail)
    }

    /// Which ear is under this point of the canvas, by where the head is now.
    fn touches_ear(&self, shape: &Shape, point: [f32; 2]) -> [bool; 2] {
        let Some(point) = self.head.map(|head| head.undo(point)) else {
            return [false; 2];
        };
        [-1.0, 1.0].map(|side| {
            let [base, tip, end] = ear(shape, side);
            let cross = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
                (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
            };
            let area = cross(base, tip, end);
            let [to_tip, to_base, to_end] = [
                cross(base, point, end) / area,
                cross(point, tip, end) / area,
                cross(base, tip, point) / area,
            ];
            // Below the first the head begins. The rim is wider than the triangle.
            to_tip > 0.2 && to_base > -0.15 && to_end > -0.15
        })
    }

    fn lying_head(&self, roll: f32, breath: f32) -> Transform {
        let [x, y, turn, ..] = self.play.pose;
        Transform::about([X, HEAD_Y], turn + roll * 6.0, [1.0, 1.0]).then(Transform::translate(
            x - X - roll * 5.0,
            y - HEAD_Y + breath * 1.5,
        ))
    }

    /// The front legs in the side view. `opacity` is for the far paw, the near one
    /// and its leg.
    fn lying_legs(&self, scene: &mut Scene, cat: Transform, lie: f32, opacity: [f32; 3]) {
        let [far, near, leg] = opacity.map(|part| part * smooth(lie * 4.0 - 3.0));
        let [_, bat, hug] = [1, 2, 3].map(|way| self.play.weights[way]);
        let swing = self.play.plan.swing;
        let tap = swing * 8.0 * bat;
        let [
            _,
            _,
            _,
            ax,
            ay,
            bx,
            by,
            cx,
            cy,
            px,
            py,
            turn,
            qx,
            qy,
            other_turn,
        ] = self.play.pose;
        let (start, bend, end) = ([ax, ay], [bx, by], [cx, cy + tap]);
        let arm = curve([
            start,
            mix_point(start, bend, 2.0 / 3.0),
            mix_point(end, bend, 2.0 / 3.0),
            end,
        ]);
        let paw = |at: [f32; 2], degrees: f32| {
            Transform::about([X, X], degrees, [1.0, 1.0])
                .then(Transform::translate(at[0] - X, at[1] - X))
                .then(cat)
        };
        // Holding on, the paws take turns.
        let knead = swing * 5.0 * hug;
        scene.add("paw_lie", paw([qx, qy - knead], other_turn), far);
        scene.add_ribbon("arm", arm.collect(), cat, leg);
        scene.add("paw_lie", paw([px, py + tap + knead], turn), near);
    }

    fn yarn(&self, scene: &mut Scene, shown: f32) {
        let [x, y, radius] = self.play.plan.yarn.unwrap_or([X, 476.0, 34.0]);
        let shown = shown * self.play.yarn;
        // It comes from the nearer edge, where its thread leads.
        let side = if x < X { -1.0 } else { 1.0 };
        let edge = if side < 0.0 { 8.0 } else { 632.0 };
        let from = [x + side * radius * 0.6, y + radius * 0.62];
        let [middle_x, floor] = [(from[0] + edge) * 0.5, y + 28.0];
        scene.add_ribbon(
            "thread",
            curve([
                from,
                [middle_x, floor + 14.0],
                [middle_x, floor - 8.0],
                [edge, floor + 2.0],
            ])
            .collect(),
            Transform::translate(0.0, 0.0),
            shown,
        );
        let turn = (x / radius).to_degrees() + self.play.plan.swing * 12.0 * self.play.weights[3];
        scene.add(
            "yarn",
            Transform::about([X, X], turn, [radius / 34.0; 2])
                .then(Transform::translate(x - X, y - X)),
            shown,
        );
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
        let plan = motion
            .play(now)
            .filter(|_| pose == Pose::Playing)
            .map(|(play, age)| Plan::at(play, age.as_secs_f32()));
        let look = motion
            .pointer()
            .filter(|_| awake && plan.is_none() && pose != Pose::Sulking)
            .map_or(plan.map_or([0.0; 2], |plan| plan.look()), |[x, y]| {
                let [dx, dy] = [x - X, y - EYE_Y];
                let distance = dx.hypot(dy).max(1.0);
                let far = (distance / 170.0).min(1.0) / distance;
                let sign = input.gaze.unwrap_or([0.0; 2]);
                [dx * far * sign[0], dy * far * sign[1]]
            });
        // With nothing to follow the eyes go over the work, or hang.
        let look = if pose == Pose::Idle && motion.pointer_rests(now) {
            let over = [(seconds(now) * 1.8).sin() * 0.8, 0.3];
            mix_point(mix_point(look, over, self.busy), [0.0, 0.6], self.tired)
        } else {
            look
        };
        let away = input.outing().look();
        let look = away.map_or(look, |(look, _)| look);
        ease(&mut self.gaze[0], look[0], 13.0, step);
        ease(&mut self.gaze[1], look[1], 13.0, step);
        let interest = match pose {
            Pose::AgentNeedsAttention | Pose::Lifted => 0.7,
            Pose::Clicked => f32::from(motion.startle() == Startle::Surprise),
            Pose::Playing => f32::from(plan.is_some_and(|plan| plan.yarn.is_some())),
            _ => f32::from(awake && motion.watching()),
        };
        let interest = away.map_or(interest, |(_, interest)| interest);
        ease(&mut self.dilated, interest, 8.0, step);

        ease(&mut self.mouse, on(Pose::HoldingMouse), 9.0, step);
        let shown = f32::from(input.settings.desk_mouse);
        if first {
            self.mouse_shown = shown;
        }
        ease(&mut self.mouse_shown, shown, 9.0, step);
        let [x, y] = motion.pointer_step();
        for (offset, (moved, limit)) in self.mouse_offset.iter_mut().zip([(x, 14.0), (y, 9.0)]) {
            *offset = (*offset + moved * 0.05).clamp(-limit, limit);
            ease(offset, 0.0, 1.2, step);
        }

        self.play.advance(plan, step);
        self.pile
            .advance(input.settings.work_display, motion.jobs(), step);

        let mut reach = [0.0; 2];
        let mut lean = MOUSE_LEAN * on(Pose::HoldingMouse);
        let mut lean_rate = 12.0;
        ease(&mut self.swat[1], 0.0, 9.0, step);
        if let (Some(bat), Some([x, y])) = (motion.bat(), motion.pointer()) {
            let age = now.saturating_sub(bat.since).as_secs_f32();
            let left = bat.swipe.duration().as_secs_f32() - age;
            let out = (age * 6.0).min(left * 6.0).clamp(0.0, 1.0);
            // `1` with the paw on the pointer, `0` above it.
            let tap = match bat.swipe {
                Swipe::Tap => bump(age, 0.22, 0.62),
                Swipe::DoubleTap => bump(age, 0.2, 0.44) + bump(age, 0.5, 0.74),
                // Draws back, then comes down at once.
                Swipe::Swat => {
                    smooth((age - 0.34) / 0.07) * (1.0 + bump(age, 0.02, 0.4) * 0.9)
                        - bump(age, 0.02, 0.4) * 0.9
                }
                Swipe::Catch => smooth((age - 0.25) / 0.15),
            };
            let right = usize::from(bat.side > 0.0);
            let [x, y] = [x - bat.side * 4.0, y + 6.0 - (1.0 - tap) * 34.0];
            if bat.swipe == Swipe::Catch {
                // From both sides, and held for a moment.
                let apart = mix(64.0, 27.0, tap);
                reach = [out; 2];
                self.bat_target = [[x - apart, y], [x + apart, y]];
            } else {
                reach[right] = out;
                self.bat_target[right] = [x, y];
            }
            // Leaning makes up for some of what the leg does not reach.
            let [from_x, from_y] = shoulder(bat.side);
            let distance = (x - from_x).hypot(y - from_y);
            lean = bat.side * out * ((distance - 95.0) * 0.075).clamp(0.0, 9.0);
            if bat.swipe == Swipe::Swat {
                lean = bat.side * out * (tap * 12.0).max(-4.0);
                lean_rate = 28.0;
                if (0.4..0.5).contains(&age) {
                    self.swat = [bat.side, 1.0];
                }
            }
        } else if let Some(plan) = plan.filter(|plan| plan.lying.is_none())
            && let Some([x, y, _]) = plan.yarn
        {
            reach[1] = plan.paw;
            self.bat_target[1] = [x.min(476.0), y - 96.0 + plan.swing * 40.0];
            lean = plan.paw * 4.0;
        }
        // Follows the plan closely, but eases out when batting is cut short.
        for (bat, reach) in self.bat.iter_mut().zip(reach) {
            ease(bat, reach, 24.0, step);
        }
        ease(&mut self.lean, lean, lean_rate, step);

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

    fn advance_moods(&mut self, pose: Pose, motion: &Motion, step: f32, now: Duration) {
        let startled = |wanted| f32::from(pose == Pose::Clicked && motion.startle() == wanted);
        ease(&mut self.surprise, startled(Startle::Surprise), 22.0, step);
        ease(&mut self.wink, startled(Startle::Wink), 22.0, step);
        ease(&mut self.anger, f32::from(pose == Pose::Angry), 14.0, step);
        ease(
            &mut self.turned,
            f32::from(pose == Pose::Sulking),
            9.0,
            step,
        );

        // Moods under the poses in which nobody does anything to the cat.
        let calm = matches!(
            pose,
            Pose::Idle | Pose::Grooming | Pose::Yawning | Pose::HoldingMouse | Pose::Batting
        );
        let jobs = if calm { motion.jobs() } else { 0 };
        let busy = f32::from((2..TOO_MANY).contains(&jobs));
        ease(&mut self.busy, busy, 5.0, step);
        ease(&mut self.tired, f32::from(jobs >= TOO_MANY), 5.0, step);

        let touched = motion.touched();
        let at = motion.pointer().unwrap_or_default();
        let by = |part: Part| touched.filter(|touch| touch.part == part);
        // Asleep it only twitches.
        let far = if matches!(pose, Pose::SleepingUpright | Pose::SleepingLoaf) {
            0.25
        } else {
            1.0
        };
        for (index, side) in [-1.0, 1.0].into_iter().enumerate() {
            let ear = f32::from(by(Part::Ear(side)).is_some());
            self.fold[index].advance(ear, step, now);

            let touch = by(Part::Whiskers(side));
            let whiskers = &mut self.whiskers[index];
            if touch.is_some_and(|touch| touch.since == now) {
                // Up from a finger below them, and down from one above.
                let height = self.head.map_or(at[1], |head| head.undo(at)[1]);
                whiskers.way = if height > WHISKERS_Y { -1.0 } else { 1.0 };
            }
            let out = touch.map_or(0.0, |_| far);
            whiskers.advance(out, step, now);
            let twinge = touch.is_some_and(|touch| now.saturating_sub(touch.since) < CHEEK_TWITCH);
            ease(&mut self.twinge[index], f32::from(twinge) * far, 24.0, step);
        }
        let touch = by(Part::Tail);
        if touch.is_some_and(|touch| touch.since == now) {
            let nearest = self.tail_at.iter().copied().min_by(|a, b| {
                let distance = |p: &[f32; 2]| (p[0] - at[0]).hypot(p[1] - at[1]);
                distance(a).total_cmp(&distance(b))
            });
            self.tail.way = if nearest.is_some_and(|point| at[0] > point[0]) {
                -1.0
            } else {
                1.0
            };
        }
        self.tail.advance(touch.map_or(0.0, |_| far), step, now);
    }

    /// How far aside the tail is after a touch.
    fn tail_away(&self, now: Duration) -> f32 {
        self.tail.way * (self.tail.out * 38.0 - self.tail.quiver(now) * 14.0)
    }

    /// Whether a front leg is drawn before the head.
    fn raised(&self, index: usize) -> bool {
        let side = index as f32 * 2.0 - 1.0;
        let own = if side > 0.0 {
            self.wave.max(self.groom)
        } else {
            0.0
        };
        self.cover.max(self.cheer).max(own).max(self.bat[index]) > 0.2
    }

    fn mouse_shift(&self) -> [f32; 2] {
        let slide = smooth(self.mouse);
        std::array::from_fn(|axis| MOUSE_SLIDE[axis] * slide + self.mouse_offset[axis] * self.mouse)
    }

    fn leg(&self, side: f32, shape: &Shape, lean: Transform, time: f32) -> Leg {
        let index = usize::from(side > 0.0);
        let paw = self.paws[index];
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
        if self.bat[index] > 0.0 {
            let batting = foreleg(shoulder(side), self.bat_target[index], side);
            now = mix_leg(now, batting.map(|point| lean.apply(point)), self.bat[index]);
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

    fn tail(
        &mut self,
        scene: &mut Scene,
        shape: &Shape,
        now: Duration,
        opacity: f32,
        cat: Transform,
    ) {
        let time = seconds(now);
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
        let sway = (time * TAU / 2.6).sin();
        let lying = [
            [456.0, 484.0],
            [520.0, 500.0],
            [556.0, 480.0],
            [548.0 + sway * 5.0, 440.0],
            [544.0 + sway * 7.0, 420.0],
            [556.0 + sway * 9.0, 408.0],
            [570.0 + sway * 9.0, 412.0 - sway * 3.0],
        ];
        let (lift, lie) = (smooth(self.lift), smooth(self.play.lie));
        let p: [[f32; 2]; 7] = std::array::from_fn(|index| {
            mix_point(
                mix_point(sitting[index], lying[index], lie),
                hanging[index],
                lift,
            )
        });
        let points = |away: f32| {
            // Its foot stays, and the tip goes furthest.
            let p: [[f32; 2]; 7] = std::array::from_fn(|index| {
                let far = (index as f32 - 1.0).max(0.0) / 5.0;
                [
                    p[index][0] + away * far,
                    p[index][1] + away.abs() * far * 0.2,
                ]
            });
            curve([p[0], p[1], p[2], p[3]])
                .chain(curve([p[3], p[4], p[5], p[6]]).skip(1))
                .collect::<Vec<_>>()
        };
        self.tail_at.clear();
        if opacity > 0.5 {
            let at_rest = points(0.0).into_iter().map(|point| cat.apply(point));
            self.tail_at.extend(at_rest);
        }
        scene.add_ribbon("tail", points(self.tail_away(now)), cat, opacity);
    }

    /// The part that draws the shut eyes of a pose, or nothing for open ones.
    fn eyes(&self, pose: Pose, startle: Option<Startle>, closing: f32) -> &'static str {
        match pose {
            Pose::Clicked if startle == Some(Startle::Squint) => "eyes_squint",
            Pose::Playing if self.play.weights[1] > 0.4 => "eyes_smile",
            Pose::Petted | Pose::AgentFinished => "eyes_happy",
            Pose::Yawning if self.yawn > 0.4 => "eyes_squint",
            Pose::Yawning
            | Pose::Grooming
            | Pose::CoveringEyes
            | Pose::SleepingUpright
            | Pose::SleepingLoaf => "eyes_closed",
            _ if closing >= 1.0 => "eyes_closed",
            _ => "",
        }
    }

    fn face(
        &mut self,
        scene: &mut Scene,
        line: &str,
        shape: &Shape,
        head: Transform,
        closing: f32,
        step: f32,
    ) {
        // The lids follow the pose without a jump, however it changes.
        let target = if line.is_empty() { closing } else { 1.0 };
        ease(&mut self.lids, target, 35.0, step);
        let shut = self.lids > 0.85;
        let hanging = if shape.lid {
            DROWSY_LID - 0.37 * self.dilated
        } else {
            0.0
        }
        .max(self.tired * DROWSY_LID);
        let upper = if shut {
            1.0
        } else {
            mix(hanging, 1.0, self.lids)
        };
        let lower = if shut { 1.0 } else { self.lids };

        // The opening narrows towards the line the eye shuts at, and a lid from
        // either side follows it, so that a closing eye stays round. What is seen
        // through it narrows too, or the lids would cut the pupil flat.
        let narrowed = Transform::about([X, EYE_Y + 5.0], 0.0, [1.0, 1.0 - lower]).then(head);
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
                scene.add(part, placed.then(narrowed), 1.0);
            }
        }
        scene.add("lids", narrowed, f32::from(lower > 0.01));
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
            f32::from((shape.lid || self.tired > 0.5) && !shut && self.anger < 0.5),
        );
        scene.add("eyes_angry", head, self.anger * f32::from(!shut));
        let open = f32::from(!shut);
        scene.add("eye_wink_left", head, self.twinge[0] * open);
        scene.add("eye_wink", head, self.wink.max(self.twinge[1]) * open);
        let spin = seconds(self.last.unwrap_or_default()) * -4.0;
        for side in [-1.0, 1.0] {
            let at = [X + side * shape.eye, EYE_Y];
            let spiral = spun(at, spin.to_degrees(), 1.0).then(head);
            scene.add("spiral", spiral, f32::from(shut && line == "spiral"));
            scene.pace();
        }
        for part in ["eyes_closed", "eyes_happy", "eyes_squint", "eyes_smile"] {
            // While the eyes open again no pose names a line any more.
            let shown = if line.is_empty() { "eyes_closed" } else { line };
            scene.add(part, head, f32::from(shut && shown == part));
        }
    }
}

/// Placements in drawing order.
///
/// A renderer matches a drawable by its index, so every frame must add the same
/// ones; what is not wanted is added with no opacity.
#[derive(Default)]
pub(crate) struct Scene(pub(crate) Vec<Placement>);

impl Scene {
    pub(crate) fn add(&mut self, part: &'static str, transform: Transform, opacity: f32) {
        self.0.push(Placement {
            part,
            mesh: Mesh::Quad,
            transform,
            opacity,
            order: self.0.len() as i32,
            is_text: false,
            tint: [1.0; 4],
            paced: false,
        });
    }

    pub(crate) fn add_ribbon(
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

    /// Color the part that was added last.
    pub(crate) fn tint(&mut self, tint: [f32; 4]) {
        if let Some(placement) = self.0.last_mut() {
            placement.tint = tint;
        }
    }

    /// Let the part that was added last do with few frames.
    pub(crate) fn pace(&mut self) {
        if let Some(placement) = self.0.last_mut() {
            placement.paced = true;
        }
    }

    pub(crate) fn add_line(
        &mut self,
        index: usize,
        rect: [f32; 4],
        transform: Transform,
        opacity: f32,
    ) {
        self.add_text("", transform, opacity);
        if let Some(placement) = self.0.last_mut() {
            placement.mesh = Mesh::Line(index, rect);
        }
    }

    pub(crate) fn add_text(&mut self, part: &'static str, transform: Transform, opacity: f32) {
        self.add(part, transform, opacity);
        if let Some(placement) = self.0.last_mut() {
            placement.is_text = true;
        }
    }
}

impl PlayState {
    fn advance(&mut self, plan: Option<Plan>, step: f32) {
        // Taking its time over it, and up at once when something happens.
        let lying = plan.and_then(|plan| plan.lying);
        let rate = match (plan, lying) {
            (_, Some(_)) => 3.2,
            (Some(_), None) => 4.5,
            (None, _) => 9.0,
        };
        let way = lying.unwrap_or_default();
        if self.lie < 0.02 {
            self.pose = way.pose();
            self.weights = [0.0; 4];
            self.weights[way as usize] = 1.0;
        }
        ease(&mut self.lie, f32::from(lying.is_some()), rate, step);
        if lying.is_some() {
            for (value, target) in self.pose.iter_mut().zip(way.pose()) {
                ease(value, target, 7.0, step);
            }
            for (index, weight) in self.weights.iter_mut().enumerate() {
                ease(weight, f32::from(index == way as usize), 9.0, step);
            }
        }
        let plan = plan.unwrap_or_default();
        ease(&mut self.yarn, f32::from(plan.yarn.is_some()), 9.0, step);
        ease(&mut self.plan.swing, plan.swing, 30.0, step);
        // What was cut short fades where it is.
        self.plan.yarn = plan.yarn.or(self.plan.yarn);
    }
}

/// An ear's triangle in the head's own place: foot, tip and foot.
fn ear(shape: &Shape, side: f32) -> [[f32; 2]; 3] {
    let [width, height] = shape.head;
    [
        [0.34, height * 0.8],
        [0.72, height * 0.82 + shape.ear],
        [0.84, height * 0.34],
    ]
    .map(|[x, y]| [X + side * width * x, HEAD_Y - y])
}

/// The point beside the head, on the right for `1`, from which a notice grows. It stays there when the head
/// tilts, so it has to be out of reach of the ears, also when so many jobs make them
/// droop.
pub(crate) fn beside_head(shape: &Shape, jobs: usize, side: f32) -> [f32; 2] {
    let [_, tip, foot] = ear(shape, 1.0);
    let tilted = |point, degrees| Transform::about(CHIN, degrees, [1.0, 1.0]).apply(point)[0];
    let upright = tilted(tip, TILT).max(tilted(foot, TILT));
    let reach = if jobs < TOO_MANY {
        upright
    } else {
        upright.max(tilted(drooping_tip(shape, 1.0), TILT * 0.5))
    };
    [X + side * (reach + 12.0 - X), 148.0]
}

/// Where the tip of an ear is that lies back.
fn drooping_tip(shape: &Shape, side: f32) -> [f32; 2] {
    let [width, height] = shape.head;
    [
        X + side * (width * 1.06 + shape.ear * 0.28),
        HEAD_Y - height * 0.8 - shape.ear * 0.12,
    ]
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
pub(crate) fn centred([x, y]: [f32; 2], scale: [f32; 2]) -> Transform {
    Transform::about([X, X], 0.0, scale).then(Transform::translate(x - X, y - X))
}

/// The same, turned about its middle.
pub(crate) fn spun([x, y]: [f32; 2], degrees: f32, scale: f32) -> Transform {
    Transform::about([X, X], degrees, [scale; 2]).then(Transform::translate(x - X, y - X))
}

fn place_paw(at: [f32; 2]) -> Transform {
    centred(at, [1.0, 1.0])
}
