//! What stands beside the keyboard while coding agents work: for each job a mouse in
//! the wheel, a bundle of papers or a ball of yarn.

use crate::rig::{Scene, Transform, ease, smooth, spun};

/// What shows that coding agents work.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum WorkDisplay {
    #[default]
    Mice,
    Paper,
    Yarn,
    /// Nothing: the cat only reports what is finished or waits.
    None,
}

/// More jobs than these look the same; the notice has the number.
const MOST: usize = 5;
/// The middle of the free place beside the keyboard, and the desk.
const PLACE: [f32; 2] = [563.0, 598.0];
/// Half the width of that place.
const HALF: f32 = 77.0;
/// How large the drawings are there.
const SCALE: f32 = 0.83;
const YARN_SCALE: f32 = 0.78;
/// The wheel's radius as drawn, and how high its axle is over the desk for it.
const WHEEL: f32 = 60.0;
const AXLE: f32 = 1.175;
const PAPER: f32 = 40.0;
const COATS: [u32; MOST] = [0xff_ffff, 0xcf_c7d6, 0xf3_d9b8, 0xb9_a79a, 0xff_ffff];
const COVERS: [u32; MOST] = [0x5b_8def, 0x3f_b27f, 0xf0_913a, 0xb0_7ad6, 0xe8_677a];
const YARNS: [(&str, [f32; 2]); MOST] = [
    ("yarn", [-18.5, -38.0]),
    ("yarn_blue", [55.5, -38.0]),
    ("yarn_gold", [18.5, -101.0]),
    ("yarn_green", [-55.5, -101.0]),
    ("yarn_violet", [-18.5, -164.0]),
];

/// The wheel's radius, the size of the mice in it and the degrees between them.
type Wheel = [f32; 3];

fn wheel(jobs: usize) -> Wheel {
    match jobs {
        0 | 1 => [58.0, 0.95, 42.0],
        2 | 3 => [72.0, 0.72, 42.0],
        _ => [82.0, 0.62, 36.0],
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Pile {
    jobs: usize,
    /// How much there is of each display, and of the thing for each job.
    kinds: [f32; 3],
    there: [f32; MOST],
    /// Follow the number of jobs.
    count: f32,
    wheel: Wheel,
    turn: f32,
    settled: bool,
}

impl Pile {
    pub(crate) fn advance(&mut self, display: WorkDisplay, jobs: usize, step: f32) {
        self.jobs = jobs.min(MOST);
        let shown = [WorkDisplay::Mice, WorkDisplay::Paper, WorkDisplay::Yarn]
            .map(|kind| f32::from(kind == display && jobs > 0));
        let there: [f32; MOST] = std::array::from_fn(|index| f32::from(index < self.jobs));
        // What goes away keeps its place meanwhile.
        if self.jobs > 0 {
            let (count, wheel) = (self.jobs as f32, wheel(self.jobs));
            if self.kinds == [0.0; 3] {
                (self.count, self.wheel) = (count, wheel);
            }
            ease(&mut self.count, count, 7.0, step);
            for (value, target) in self.wheel.iter_mut().zip(wheel) {
                ease(value, target, 7.0, step);
            }
        }
        self.settled = true;
        let own = self.kinds.iter_mut().chain(&mut self.there);
        for (value, target) in own.zip(shown.into_iter().chain(there)) {
            ease(value, target, 7.0, step);
            if (*value - target).abs() < 0.01 {
                *value = target;
            } else {
                self.settled = false;
            }
        }
        // Slower than a spoke would seem to turn back at ten frames a second.
        self.turn = (self.turn + step * (60.0 + self.count * 20.0)) % 360.0;
    }

    /// Whether a pointer here is on it.
    pub(crate) fn holds(&self, [x, y]: [f32; 2]) -> bool {
        let shown = self.kinds.iter().position(|kind| *kind > 0.5);
        let height = match (self.jobs, shown) {
            (0, _) | (_, None) => return false,
            (_, Some(0)) => self.wheel[0] * (AXLE + 1.0) * SCALE,
            (jobs, Some(1)) => jobs as f32 * PAPER * SCALE,
            (jobs, _) => (11.0 + 63.0 * [1.0, 1.0, 2.0, 2.0, 3.0][jobs - 1]) * YARN_SCALE,
        };
        (x - PLACE[0]).abs() < HALF && (PLACE[1] - height - 6.0..PLACE[1] + 6.0).contains(&y)
    }

    pub(crate) fn place(&self, scene: &mut Scene, time: f32, desk: f32) {
        let from = scene.0.len();
        let on_desk = |scale: f32| {
            Transform::about([0.0; 2], 0.0, [scale; 2])
                .then(Transform::translate(PLACE[0], PLACE[1]))
        };
        let [mice, paper, yarn] = self.kinds.map(|kind| kind * desk);
        let wobbles = f32::from(self.jobs > 3);

        let base = on_desk(SCALE);
        let [radius, size, apart] = self.wheel;
        let axle = [0.0, -radius * AXLE];
        let wheel = |degrees| spun(axle, degrees, radius / WHEEL).then(base);
        scene.add("wheel_stand", wheel(0.0), mice);
        scene.add("wheel", wheel(-self.turn), mice);
        for (index, there) in self.there.into_iter().enumerate() {
            let place = index as f32;
            let degrees = (place - (self.count - 1.0) * 0.5) * apart;
            let (sin, cos) = degrees.to_radians().sin_cos();
            let out = radius - 24.0 * size - 5.0;
            let bob = (time * 9.0 + place * 2.0).sin().abs() * -5.0;
            let mouse = Transform::translate(0.0, bob)
                .then(Transform::about([0.0; 2], degrees, [size * there; 2]))
                .then(Transform::translate(-sin * out, axle[1] + cos * out))
                .then(base);
            let stride = (time * 9.0 + place * 2.0).sin() * 38.0;
            for (x, stride) in [(-10.0, stride), (10.0, -stride)] {
                scene.add(
                    "mouse_leg",
                    spun([x, 14.0], stride, 1.0).then(mouse),
                    mice * there,
                );
            }
            scene.add(
                "mouse_run",
                spun([0.0; 2], 0.0, 1.0).then(mouse),
                mice * there,
            );
            scene.tint(color(COATS[index]));
        }
        for (index, there) in self.there.into_iter().enumerate() {
            let (place, side) = (index as f32, if index % 2 == 0 { 1.0 } else { -1.0 });
            let lean = wobbles * (time * 2.0 + place * 0.5).sin() * place * 1.6;
            let fall = (1.0 - there) * -70.0;
            let at = [side * -4.5 + lean, -14.0 - place * PAPER + fall];
            let bundle = spun(at, side * 1.5, 1.0).then(base);
            scene.add("paper", bundle, paper * there);
            scene.add("paper_cover", bundle, paper * there);
            scene.tint(color(COVERS[index]));
        }
        let base = on_desk(YARN_SCALE);
        for (index, ((part, [x, y]), there)) in YARNS.into_iter().zip(self.there).enumerate() {
            let place = index as f32;
            let sway = wobbles * (time * 3.0 + place).sin() * 2.0;
            let turn = time * if index % 2 == 0 { -40.0 } else { 40.0 };
            let at = [x + sway, y - (1.0 - there) * 60.0];
            scene.add(
                part,
                spun(at, turn, 37.0 / 34.0).then(base),
                yarn * smooth(there),
            );
        }
        if self.settled {
            for part in &mut scene.0[from..] {
                part.paced = true;
            }
        }
    }
}

pub(crate) const fn color(rgb: u32) -> [f32; 4] {
    let [_, red, green, blue] = rgb.to_be_bytes();
    [
        red as f32 / 255.0,
        green as f32 / 255.0,
        blue as f32 / 255.0,
        1.0,
    ]
}
