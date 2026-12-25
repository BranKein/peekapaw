//! The cat away from its seat: walking, peeking in from an edge, or gone.
//!
//! The overlay decides when and where; this only draws it. The walk is seen from the
//! side with parts of its own, and the head is the seated cat's.

use crate::rig::{CANVAS, HEAD_Y, Scene, Transform, X, centred, curve};
use std::f32::consts::TAU;

/// Where the cat is while the overlay sends it away. Directions are `-1` for left and
/// `1` for right, as shown on the desktop.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Outing {
    #[default]
    Home,
    /// Still in its seat, but it has noticed.
    Startled,
    Walking {
        /// `0` seated, `1` on its feet. The two pictures swap at the middle.
        up: f32,
        /// The way it faces; in between it turns around.
        facing: f32,
        /// Strides made so far.
        strides: f32,
        /// How far to the right of its place in the window, in window widths.
        shift: f32,
    },
    Peeking {
        peek: Peek,
        /// The edge of the window it comes in from, unless that is the bottom.
        side: f32,
        /// `0` outside, `1` as far in as it comes.
        out: f32,
    },
    Gone,
}

/// The ways to look in from outside.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Peek {
    /// From the side, with a paw on the edge.
    Paw,
    /// From the side, with the head lying over.
    Sideways,
    /// From below, on two paws.
    Bottom,
}

impl Outing {
    /// The same in a picture that is about to be mirrored.
    pub(crate) fn mirrored(self) -> Self {
        match self {
            Self::Walking {
                up,
                facing,
                strides,
                shift,
            } => Self::Walking {
                up,
                facing: -facing,
                strides,
                shift: -shift,
            },
            Self::Peeking { peek, side, out } => Self::Peeking {
                peek,
                side: -side,
                out,
            },
            other => other,
        }
    }

    /// How much of the seated cat is left before it stands up.
    fn seated(self) -> f32 {
        match self {
            Self::Home | Self::Startled => 1.0,
            Self::Walking { up, .. } if up < SWAP => 1.0 - up,
            _ => 0.0,
        }
    }

    pub(crate) fn is_seated(self) -> bool {
        self.seated() > 0.0
    }

    /// The keyboard and all else that stays behind.
    pub(crate) fn desk(self) -> f32 {
        1.0 - (1.0 - self.seated()) / SWAP.min(1.0 - SWAP)
    }

    /// Standing up squeezes the seated cat until the other picture takes over.
    pub(crate) fn seat(self) -> Transform {
        let narrow = Transform::about([MIDDLE, FLOOR], 0.0, [self.seated(), 1.0]);
        match self {
            Self::Walking { shift, .. } => {
                narrow.then(Transform::translate(shift * CANVAS[0], 0.0))
            }
            _ => narrow,
        }
    }

    /// Where it looks, and how wide its eyes are, unless it is in its seat.
    pub(crate) fn look(self) -> Option<([f32; 2], f32)> {
        match self {
            Self::Walking { .. } if !self.is_seated() => Some(([0.9, 0.1], 0.0)),
            Self::Peeking { peek, .. } => Some(match peek {
                Peek::Paw => ([-0.8, 0.1], 0.8),
                Peek::Sideways => ([0.0, 0.4], 0.6),
                Peek::Bottom => ([-0.4, -0.5], 0.8),
            }),
            _ => None,
        }
    }

    /// Where the head is, unless the cat is in its seat.
    pub(crate) fn head(self, time: f32) -> Option<Transform> {
        let head = |[x, y]: [f32; 2], degrees: f32, scale: f32| {
            Transform::about([X, HEAD_Y], degrees, [scale; 2])
                .then(Transform::translate(x - X, y - HEAD_Y))
        };
        match self {
            Self::Walking { strides, .. } if !self.is_seated() => {
                let step = strides * TAU;
                let at = [142.0 * UNIT, (-104.0 + (step * 2.0).sin() * 3.0) * UNIT];
                Some(head(at, 3.0 + step.sin() * 2.0, 0.887 * UNIT).then(self.walker()?))
            }
            Self::Peeking { peek, side, out } => {
                let (rock, back) = ((time * 2.0).sin(), 1.0 - out);
                let (at, degrees) = match peek {
                    // Ears and whiskers stand out further than the head.
                    Peek::Paw => (
                        [118.0 - 150.0 * out + 60.0 * back, -10.0],
                        -16.0 - 6.0 * rock * out,
                    ),
                    Peek::Sideways => {
                        ([120.0 - 164.0 * out + 60.0 * back, 0.0], -96.0 + 4.0 * rock)
                    }
                    Peek::Bottom => ([0.0, 150.0 - 196.0 * out + 20.0 * back], 4.0 * rock),
                };
                Some(head(at, degrees, 1.0).then(edge(peek, side)))
            }
            _ => None,
        }
    }

    /// From the walking cat's middle to the canvas.
    fn walker(self) -> Option<Transform> {
        let Self::Walking {
            up,
            facing,
            strides,
            shift,
        } = self
        else {
            return None;
        };
        let way = if facing < 0.0 { -1.0 } else { 1.0 };
        let width = up * facing.abs().max(0.15);
        let bob = (strides * TAU).sin().abs() * -4.0;
        Some(
            Transform::about([0.0; 2], 0.0, [way * width, 1.0]).then(Transform::translate(
                // The head stands out further than the tail does.
                MIDDLE - way * 46.0 * width + shift * CANVAS[0],
                FLOOR - (139.0 - bob) * UNIT,
            )),
        )
    }

    /// All of the walking cat but its head.
    pub(crate) fn place_walker(self, scene: &mut Scene) {
        let walker = self.walker().filter(|_| !self.is_seated());
        let shown = f32::from(walker.is_some());
        let to = walker.unwrap_or(Transform::translate(0.0, 0.0));
        let step = match self {
            Self::Walking { strides, .. } => strides * TAU,
            _ => 0.0,
        };
        let part = |x: f32, y: f32, degrees: f32, scale: [f32; 2]| {
            Transform::about([X, X], degrees, scale)
                .then(Transform::translate(x * UNIT - X, y * UNIT - X))
                .then(to)
        };
        let points = |points: Vec<[f32; 2]>| -> Vec<[f32; 2]> {
            points
                .into_iter()
                .map(|[x, y]| [x * UNIT, y * UNIT])
                .collect()
        };
        let leg = |scene: &mut Scene, x: f32, phase: f32, far: bool, hind: bool| {
            let at = step + phase * TAU;
            let (swing, lift) = (at.sin() * 26.0, at.cos().max(0.0) * 18.0);
            let (foot, top) = ([x + swing, 136.0 - lift], if hind { 22.0 } else { 16.0 });
            let knee_y = 84.0 - lift * 0.45;
            let (knee_x, bow) = if hind {
                (x - 9.0 + swing * 0.25, 20.0)
            } else {
                (x + 5.0 + swing * 0.4 + lift * 0.5, 4.0)
            };
            let knee = [knee_x, knee_y];
            let bent = quadratic([x, top], [knee_x + bow, knee_y - 26.0], knee).chain(
                quadratic(
                    knee,
                    [knee_x - bow, knee_y + 26.0],
                    [foot[0], foot[1] - 8.0],
                )
                .skip(1),
            );
            let [strip, haunch, paw] = if far {
                ["walk_leg_far", "walk_haunch_far", "walk_paw_far"]
            } else {
                ["walk_leg", "walk_haunch", "walk_paw"]
            };
            scene.add_ribbon(strip, points(bent.collect()), to, shown);
            let hip = if hind {
                let turn = 12.0 - swing * 0.3;
                let [dx, dy] = Transform::about([0.0, 6.0], turn, [1.0; 2]).apply([6.0, 0.0]);
                part(x + dx, 20.0 + dy, turn, [1.0; 2])
            } else {
                // The same drawing as a shoulder.
                part(x, 14.0, 0.0, [0.85, 0.83])
            };
            scene.add(haunch, hip, shown);
            scene.add(
                paw,
                part(foot[0] + 6.0, foot[1] + 1.0, 0.0, [1.0; 2]),
                shown,
            );
        };
        let sway = step.sin() * 9.0;
        let tail = curve([
            [-85.0, -8.0],
            [-141.0, -2.0],
            [-169.0, -44.0],
            [-149.0, -92.0 + sway],
        ])
        .chain(
            curve([
                [-149.0, -92.0 + sway],
                [-141.0, -116.0 + sway],
                [-157.0, -134.0 + sway],
                [-177.0, -134.0 + sway],
            ])
            .skip(1),
        );
        scene.add_ribbon("tail", points(tail.collect()), to, shown);
        leg(scene, -44.0, 0.5, true, true);
        leg(scene, 88.0, 0.0, true, false);
        scene.add("walk_body", part(0.0, 0.0, 0.0, [1.0; 2]), shown);
        leg(scene, -60.0, 0.0, false, true);
        leg(scene, 74.0, 0.5, false, false);
        scene.add("walk_marks", part(0.0, 0.0, 0.0, [1.0; 2]), shown);
    }

    /// The paws on the edge, in front of the face.
    pub(crate) fn place_paws(self, scene: &mut Scene) {
        let paws = match self {
            Self::Peeking { peek, side, out } => {
                let on_edge = edge(peek, side);
                let back = (1.0 - out) * 20.0;
                let paw = |x: f32, y: f32, degrees: f32| {
                    let paw = Transform::about([X, X], degrees, [0.83; 2]);
                    let placed = paw.then(Transform::translate(x - X, y - X)).then(on_edge);
                    (placed, 1.0)
                };
                match peek {
                    Peek::Paw => [paw(14.0 - 26.0 * out + back, 74.0, -90.0), (on_edge, 0.0)],
                    Peek::Sideways => [(on_edge, 0.0); 2],
                    Peek::Bottom => [-62.0, 62.0].map(|x| paw(x, 28.0 - 26.0 * out + back, 0.0)),
                }
            }
            _ => [(centred([X, X], [1.0; 2]), 0.0); 2],
        };
        for (at, shown) in paws {
            scene.add("paw", at, shown);
        }
    }
}

/// Where standing up swaps one picture for the other.
const SWAP: f32 = 0.5;
/// Canvas pixels in one unit of the walking cat's drawing.
const UNIT: f32 = 1.18;
/// Where the walking cat stands on the canvas, a little below the seat.
const MIDDLE: f32 = 320.0;
const FLOOR: f32 = 602.0;
/// A cat that peeks in is this much larger, for there is little of it to see.
const PEEK_SIZE: f32 = 1.35;

/// From the point of the edge the cat peeks over, with the inside to the left or above,
/// to the canvas.
fn edge(peek: Peek, side: f32) -> Transform {
    let (x, y, way) = match peek {
        Peek::Bottom => (CANVAS[0] * 0.5, CANVAS[1], 1.0),
        _ => (CANVAS[0] * (0.5 + 0.5 * side), CANVAS[1] * 0.5, side),
    };
    Transform::about([0.0; 2], 0.0, [way * PEEK_SIZE, PEEK_SIZE]).then(Transform::translate(x, y))
}

fn quadratic(from: [f32; 2], bend: [f32; 2], to: [f32; 2]) -> impl Iterator<Item = [f32; 2]> {
    let toward = |end: [f32; 2]| [0, 1].map(|axis| (end[axis] + 2.0 * bend[axis]) / 3.0);
    curve([from, toward(from), toward(to), to])
}
