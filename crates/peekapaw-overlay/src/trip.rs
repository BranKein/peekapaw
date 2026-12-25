//! The way out of a full-screen picture, and back.
//!
//! The cat notices, walks to an edge of its display, peeks in once and stays away until
//! the picture is over; a model that cannot walk fades instead. This module holds the
//! portable part: when the cat leaves, where its window is and what it does there.
//!
//! If another display is joined to that edge, the cat goes there instead and sits down
//! until the picture is over.
//!
//! The window is always on one display. What would be beyond the edge is drawn outside
//! of the window, which cuts it off, and the cat enters a display after it has left the
//! other: a window across two displays is shown on only one of them by macOS.
//!
//! None of these places is the user's: [`Trip::home`] is where the window belongs.

use crate::{
    OverlayScreenBounds, OverlayWindowBounds,
    placement::{correction_for_screens, nearest_screen},
};
use peekapaw_runtime::{Outing, Peek};
use std::time::Duration;

/// How often the desktop is asked.
const LOOK_EVERY: Duration = Duration::from_secs(1);
/// How long the answer must stay the same. A video that is paused for a moment, or
/// looks for its place, must not make the cat run back and forth.
const LEAVES_AFTER: Duration = Duration::from_secs(1);
const RETURNS_AFTER: Duration = Duration::from_secs(if cfg!(target_os = "macos") { 3 } else { 1 });
#[cfg(any(target_os = "macos", test))]
const PACE: Duration = Duration::from_millis(90);
#[cfg(any(target_os = "macos", test))]
const GESTURE: Duration = Duration::from_millis(50);
/// AppKit measures upwards.
const UPWARD: bool = cfg!(target_os = "macos");

const STARTLED: f32 = 0.7;
const STANDS_UP: f32 = 0.45;
const TURNS: f32 = 0.35;
const WAITS: f32 = 1.0;
const PEEKS: f32 = 2.0;
const PEEKS_OUT: f32 = 0.35;
/// In window widths, by the second and by the stride.
const SPEED: f32 = 0.4;
const STRIDE: f32 = 0.22;
/// How far from the edge it sits down on another display, in window widths.
const ASIDE: f32 = 0.25;
/// However far it is, the way takes no longer.
const LONGEST_WALK: f32 = 6.0;
/// A longer pause is a stall or a computer that slept.
const MAXIMUM_STEP: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Startled(f32),
    /// Either way, by what is wanted now.
    Walking,
    /// On the display beside, so far from its edge.
    Visiting(f32),
    Outside(f32),
    Peeking(Peek, f32),
    Gone,
}

/// One trip, from the seat it began in.
#[derive(Clone, Copy, Debug)]
struct Journey {
    stage: Stage,
    home: OverlayWindowBounds,
    display: OverlayScreenBounds,
    beside: Option<OverlayScreenBounds>,
    /// The window as it is on the display beside, where its size may differ.
    guest: OverlayWindowBounds,
    walks: bool,
    /// The edge it leaves by: `-1` left, `1` right.
    side: f32,
    distance: f32,
    travelled: f32,
    /// `1` on its feet, or faded out if it cannot walk.
    up: f32,
    facing: f32,
}

/// What the window shows meanwhile.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TripView {
    bounds: OverlayWindowBounds,
    outing: Outing,
    visible: f64,
}

#[derive(Debug, Default)]
pub(crate) struct Trip {
    looked_at: Option<Duration>,
    /// The last answer and since when it is the same.
    seen: Option<(bool, Duration)>,
    /// Since when the display beside is of no use either.
    beside_taken: Option<Duration>,
    screens: Vec<OverlayScreenBounds>,
    wanted: bool,
    last: Option<Duration>,
    journey: Option<Journey>,
    shown: Option<TripView>,
}

impl Trip {
    /// Whether the window is not the user's to touch or to place.
    pub(crate) fn is_away(&self) -> bool {
        self.journey.is_some_and(|journey| !journey.is_settled())
    }

    pub(crate) fn outing(&self) -> Outing {
        self.shown.map_or(Outing::Home, |view| view.outing)
    }

    /// Multiplies the window's opacity.
    pub(crate) fn visible(&self) -> f64 {
        self.shown.map_or(1.0, |view| view.visible)
    }

    /// Whether it is time to [`look`](Self::look) again.
    pub(crate) fn wants_look(&self, now: Duration) -> bool {
        self.looked_at
            .is_none_or(|at| now.saturating_sub(at) >= LOOK_EVERY)
    }

    /// Take note of whether the cat is in the way, which `wanted` tells of a display, and
    /// of the displays there are.
    ///
    /// Returns where the window belongs if the displays changed under a trip, which
    /// then is over.
    pub(crate) fn look(
        &mut self,
        window: OverlayWindowBounds,
        screens: Vec<OverlayScreenBounds>,
        wanted: impl Fn(OverlayScreenBounds) -> bool,
        now: Duration,
    ) -> Option<OverlayWindowBounds> {
        self.looked_at = Some(now);
        let changed = self.screens != screens;
        self.screens = screens;
        if changed && let Some(home) = self.end() {
            return Some(home);
        }
        let planned = self
            .journey
            .or_else(|| Journey::begin(window, true, &self.screens));
        let in_the_way = planned.is_some_and(|journey| wanted(journey.display));
        if self.seen.is_none_or(|(before, _)| before != in_the_way) {
            self.seen = Some((in_the_way, now));
        }
        let beside_taken = in_the_way
            && planned
                .and_then(|journey| journey.beside)
                .is_some_and(wanted);
        self.beside_taken = beside_taken.then(|| self.beside_taken.unwrap_or(now));
        None
    }

    /// Break off at once. Returns where the window belongs, or `None` if it is there.
    pub(crate) fn end(&mut self) -> Option<OverlayWindowBounds> {
        self.seen = None;
        self.beside_taken = None;
        self.wanted = false;
        let home = self.home()?;
        self.journey = None;
        self.shown = None;
        let visible = self.screens.iter().any(|screen| {
            let [left, bottom] = [screen.x, screen.y];
            i64::from(home.x) < i64::from(left) + i64::from(screen.width)
                && i64::from(home.x) + i64::from(home.width) > i64::from(left)
                && i64::from(home.y) < i64::from(bottom) + i64::from(screen.height)
                && i64::from(home.y) + i64::from(home.height) > i64::from(bottom)
        });
        if visible {
            Some(home)
        } else {
            correction_for_screens(&self.screens, home).or(Some(home))
        }
    }

    /// Where the window belongs while it is somewhere else.
    pub(crate) fn home(&self) -> Option<OverlayWindowBounds> {
        self.journey.map(|journey| journey.home)
    }

    /// How soon to [`advance`](Self::advance) again while something moves. Moving the
    /// window costs more than drawing the cat, so on its way it steps no faster than its
    /// legs need. The Windows loop runs at its own rate.
    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn next_step(&self) -> Option<Duration> {
        let journey = self.journey.as_ref()?;
        match journey.stage {
            Stage::Gone => None,
            _ if journey.is_settled() => None,
            Stage::Walking | Stage::Visiting(_) if journey.is_under_way() => Some(PACE),
            _ => Some(GESTURE),
        }
    }

    /// `ready` is false while the user has hold of the window, from which no trip begins.
    /// Returns where the window has to be, or nothing for a cat that stays at home.
    pub(crate) fn advance(
        &mut self,
        window: OverlayWindowBounds,
        walks: bool,
        ready: bool,
        now: Duration,
    ) -> Option<OverlayWindowBounds> {
        let step = self.last.replace(now).map_or(0.0, |last| {
            now.saturating_sub(last).as_secs_f32().min(MAXIMUM_STEP)
        });
        if let Some((in_the_way, since)) = self.seen {
            let after = if in_the_way {
                LEAVES_AFTER
            } else {
                RETURNS_AFTER
            };
            if now.saturating_sub(since) >= after {
                self.wanted = in_the_way;
            }
        }
        if self.journey.is_none() && self.wanted && ready {
            self.journey = Journey::begin(window, walks, &self.screens);
        }
        let journey = self.journey.as_mut()?;
        if journey.is_settled() {
            let moved = self
                .shown
                .is_some_and(|view| [view.bounds.x, view.bounds.y] != [window.x, window.y]);
            if moved {
                // The user put it somewhere, and that is where it lives now.
                *self = Self {
                    last: self.last,
                    ..Self::default()
                };
                return None;
            }
            if !ready {
                return None;
            }
        }
        if matches!(journey.stage, Stage::Visiting(_)) {
            journey.guest = window;
        }
        let home = journey.home;
        let beside_free = self
            .beside_taken
            .is_none_or(|since| now.saturating_sub(since) < LEAVES_AFTER);
        self.shown = journey
            .advance(self.wanted, beside_free, step, now)
            .then(|| journey.view());
        if self.shown.is_none() {
            self.journey = None;
        }
        Some(self.shown.map_or(home, |view| view.bounds))
    }
}

impl Journey {
    fn begin(
        home: OverlayWindowBounds,
        walks: bool,
        screens: &[OverlayScreenBounds],
    ) -> Option<Self> {
        let display = nearest_screen(screens, home)?;
        let right = |x: i32, width: u32| i64::from(x) + i64::from(width);
        let to_left = right(home.x, home.width) - i64::from(display.x);
        let to_right = right(display.x, display.width) - i64::from(home.x);
        let side = if to_left < to_right { -1.0 } else { 1.0 };
        let beside = screens.iter().copied().find(|other| {
            i64::from(other.y) < right(display.y, display.height)
                && right(other.y, other.height) > i64::from(display.y)
                && if side < 0.0 {
                    right(other.x, other.width) == i64::from(display.x)
                } else {
                    i64::from(other.x) == right(display.x, display.width)
                }
        });
        Some(Self {
            stage: if walks {
                Stage::Startled(0.0)
            } else {
                Stage::Walking
            },
            home,
            display,
            beside: beside.filter(|_| walks),
            guest: home,
            walks,
            side,
            distance: (if side < 0.0 { to_left } else { to_right }).max(1) as f32,
            travelled: 0.0,
            up: 0.0,
            facing: side,
        })
    }

    /// Whether it sits on the display beside, where it is as much at home.
    fn is_settled(&self) -> bool {
        matches!(self.stage, Stage::Visiting(_)) && self.up <= 0.0
    }

    /// Turn, then walk; returns the distance, negative towards the seat it left.
    fn pace(&mut self, onwards: bool, step: f32) -> f32 {
        let way = if onwards { self.side } else { -self.side };
        if self.facing != way {
            let turn = way * step * 2.0 / TURNS;
            self.facing = (self.facing + turn).clamp(-1.0, 1.0);
            return 0.0;
        }
        let speed = (SPEED * self.home.width as f32).max(self.distance / LONGEST_WALK);
        self.side * way * speed * step
    }

    /// Whether it is on its feet and not turning.
    #[cfg(any(target_os = "macos", test))]
    fn is_under_way(&self) -> bool {
        self.walks && self.up >= 1.0 && self.facing.abs() >= 1.0
    }

    /// Returns whether the trip goes on.
    fn advance(&mut self, wanted: bool, beside_free: bool, step: f32, now: Duration) -> bool {
        match &mut self.stage {
            Stage::Startled(age) => {
                *age += step;
                if !wanted {
                    return false;
                }
                if *age >= STARTLED {
                    self.stage = Stage::Walking;
                }
            }
            Stage::Walking => return self.walk(wanted, beside_free, step),
            Stage::Visiting(inside) => {
                let inside = *inside;
                self.visit(inside, wanted, beside_free, step);
            }
            Stage::Outside(age) => {
                *age += step;
                if !wanted {
                    self.stage = Stage::Walking;
                } else if *age >= WAITS {
                    let peek =
                        [Peek::Paw, Peek::Sideways, Peek::Bottom][(now.as_micros() % 3) as usize];
                    self.stage = Stage::Peeking(peek, 0.0);
                }
            }
            Stage::Peeking(_, age) => {
                *age += step;
                if !wanted {
                    // Draws back from as far as it has come.
                    *age = age.max(PEEKS - age.min(PEEKS_OUT));
                }
                if *age >= PEEKS {
                    self.stage = if wanted { Stage::Gone } else { Stage::Walking };
                }
            }
            Stage::Gone if !wanted => self.stage = Stage::Walking,
            Stage::Gone => {}
        }
        true
    }

    fn walk(&mut self, wanted: bool, beside_free: bool, step: f32) -> bool {
        if self.travelled <= 0.0 && !wanted {
            self.up = (self.up - step / STANDS_UP).max(0.0);
            return self.up > 0.0;
        }
        if self.up < 1.0 {
            self.up = (self.up + step / STANDS_UP).min(1.0);
        } else if !self.walks {
            if wanted {
                self.stage = Stage::Gone;
            } else {
                self.travelled = 0.0;
            }
        } else {
            let distance = self.pace(wanted, step);
            self.travelled = (self.travelled + distance).clamp(0.0, self.distance);
            if wanted && self.travelled >= self.distance {
                self.stage = match self.beside {
                    Some(_) if beside_free => Stage::Visiting(0.0),
                    _ => Stage::Outside(0.0),
                };
            }
        }
        true
    }

    /// On the display beside: to the seat there, or back to the edge.
    fn visit(&mut self, inside: f32, wanted: bool, beside_free: bool, step: f32) {
        let seat = self.guest.width as f32 * (1.0 + ASIDE);
        let stays = wanted && beside_free;
        if stays && inside >= seat {
            self.up = (self.up - step / STANDS_UP).max(0.0);
        } else if self.up < 1.0 {
            self.up = (self.up + step / STANDS_UP).min(1.0);
        } else {
            let inside = (inside + self.pace(stays, step)).clamp(0.0, seat);
            self.stage = if stays || inside > 0.0 {
                Stage::Visiting(inside)
            } else if wanted {
                Stage::Outside(0.0)
            } else {
                Stage::Walking
            };
        }
    }

    fn on_its_way(&self, strides: f32, shift: f32) -> Outing {
        Outing::Walking {
            up: self.up,
            facing: self.facing,
            strides,
            shift,
        }
    }

    fn view(&self) -> TripView {
        let inside = self.home.clamp_to(self.display);
        let far_right = self
            .display
            .x
            .saturating_add_unsigned(self.display.width.saturating_sub(self.home.width));
        let (bounds, outing) = match self.stage {
            Stage::Visiting(inside) => {
                let display = self.beside.unwrap_or(self.display);
                let width = self.guest.width as f32;
                let x = if self.side < 0.0 {
                    display.x as f32 + display.width as f32 - inside
                } else {
                    display.x as f32 - width + inside
                };
                let bounds = OverlayWindowBounds {
                    x: x.round() as i32,
                    y: self.home.y,
                    ..self.guest
                }
                .clamp_to(display);
                if self.is_settled() {
                    (bounds, Outing::Home)
                } else {
                    let strides = (self.travelled + inside) / (STRIDE * width);
                    let shift = (x - bounds.x as f32) / width;
                    (bounds, self.on_its_way(strides, shift))
                }
            }
            Stage::Startled(_) => (self.home, Outing::Startled),
            Stage::Walking | Stage::Outside(_) if self.walks => {
                let x = self.home.x as f32 + self.side * self.travelled;
                // Part of the window may have been outside from the start.
                let place = (x.round() as i32)
                    .clamp(self.home.x.min(self.display.x), self.home.x.max(far_right));
                let width = self.home.width as f32;
                (
                    OverlayWindowBounds {
                        x: place,
                        ..self.home
                    },
                    self.on_its_way(
                        self.travelled / (STRIDE * width),
                        (x - place as f32) / width,
                    ),
                )
            }
            Stage::Peeking(peek, age) => {
                // Where it went out, or it would have run around the display.
                let x = if self.side < 0.0 {
                    self.display.x
                } else {
                    far_right
                };
                let y = if peek != Peek::Bottom {
                    inside.y
                } else if UPWARD {
                    self.display.y
                } else {
                    let spare = self.display.height.saturating_sub(self.home.height);
                    self.display.y.saturating_add_unsigned(spare)
                };
                let bounds = OverlayWindowBounds { x, y, ..inside };
                let out = (age.min(PEEKS - age) / PEEKS_OUT).clamp(0.0, 1.0);
                let out = out * out * (3.0 - 2.0 * out);
                let side = self.side;
                (bounds, Outing::Peeking { peek, side, out })
            }
            Stage::Gone => (inside, Outing::Gone),
            Stage::Walking | Stage::Outside(_) => (self.home, Outing::Home),
        };
        let visible = match self.stage {
            Stage::Gone => 0.0,
            _ if self.walks => 1.0,
            _ => f64::from(1.0 - self.up),
        };
        TripView {
            bounds,
            outing,
            visible,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: OverlayScreenBounds = screen(-1000, 0, 1000, 800);
    const MAIN: OverlayScreenBounds = screen(0, 0, 1000, 800);
    const RIGHT: OverlayScreenBounds = screen(1000, 0, 1000, 800);
    const HOME: OverlayWindowBounds = window(600, 300);
    const FRAME: u64 = 20;

    const fn screen(x: i32, y: i32, width: u32, height: u32) -> OverlayScreenBounds {
        OverlayScreenBounds {
            x,
            y,
            width,
            height,
        }
    }

    const fn window(x: i32, y: i32) -> OverlayWindowBounds {
        OverlayWindowBounds {
            x,
            y,
            width: 200,
            height: 200,
        }
    }

    /// A desktop, the window on it and what was seen of it.
    struct Desk {
        trip: Trip,
        screens: Vec<OverlayScreenBounds>,
        window: OverlayWindowBounds,
        /// Displays that are always taken, besides the first one the cat was on.
        taken: Vec<OverlayScreenBounds>,
        walks: bool,
        ready: bool,
        now: u64,
        seen: Vec<(OverlayWindowBounds, Outing, f64)>,
    }

    impl Desk {
        fn new(home: OverlayWindowBounds, screens: &[OverlayScreenBounds]) -> Self {
            Self {
                trip: Trip::default(),
                screens: screens.to_vec(),
                window: home,
                taken: Vec::new(),
                walks: true,
                ready: true,
                now: 5_000,
                seen: Vec::new(),
            }
        }

        fn run(&mut self, in_the_way: bool, millis: u64) {
            let end = self.now + millis;
            while self.now < end {
                self.now += FRAME;
                let now = Duration::from_millis(self.now);
                if self.trip.wants_look(now) {
                    let at = self.trip.home().unwrap_or(self.window);
                    let own = nearest_screen(&self.screens, at);
                    let wanted = |screen: OverlayScreenBounds| {
                        self.taken.contains(&screen) || in_the_way && own == Some(screen)
                    };
                    if let Some(home) =
                        self.trip
                            .look(self.window, self.screens.clone(), wanted, now)
                    {
                        self.window = home;
                    }
                }
                if let Some(bounds) = self.trip.advance(self.window, self.walks, self.ready, now) {
                    self.window = bounds;
                }
                self.seen
                    .push((self.window, self.trip.outing(), self.trip.visible()));
            }
        }

        fn until(&mut self, in_the_way: bool, reached: impl Fn(Outing) -> bool) {
            for _ in 0..2_000 {
                self.run(in_the_way, FRAME);
                if reached(self.trip.outing()) {
                    return;
                }
            }
            panic!("never happened, but {:?}", self.trip.outing());
        }

        /// The steps, each once.
        fn story(&self) -> Vec<&'static str> {
            let mut story: Vec<_> = self
                .seen
                .iter()
                .map(|(_, outing, _)| match outing {
                    Outing::Home => "home",
                    Outing::Startled => "startled",
                    Outing::Walking { .. } => "walking",
                    Outing::Peeking { .. } => "peeking",
                    Outing::Gone => "gone",
                })
                .collect();
            story.dedup();
            story
        }

        /// Where the middle of the cat is, wherever the window ends.
        fn cats(&self) -> Vec<f32> {
            self.seen
                .iter()
                .filter_map(|(bounds, outing, _)| match outing {
                    Outing::Walking { shift, .. } => {
                        Some(bounds.x as f32 + shift * bounds.width as f32)
                    }
                    Outing::Home | Outing::Startled => Some(bounds.x as f32),
                    _ => None,
                })
                .collect()
        }
    }

    fn is_walking(outing: Outing) -> bool {
        matches!(outing, Outing::Walking { up, .. } if up >= 1.0)
    }

    #[test]
    fn it_leaves_peeks_once_stays_away_and_returns_to_its_place() {
        let mut desk = Desk::new(HOME, &[MAIN]);
        desk.run(false, 2_000);
        assert_eq!(desk.story(), ["home"]);
        desk.run(true, 60_000);
        assert_eq!(
            desk.story(),
            ["home", "startled", "walking", "peeking", "gone"]
        );
        assert_eq!(
            desk.trip.next_step(),
            None,
            "nothing is drawn while it is gone"
        );
        assert_eq!(desk.trip.visible(), 0.0);
        assert_eq!(desk.trip.home(), Some(HOME), "the place to be saved");
        for (bounds, outing, _) in &desk.seen {
            assert!(bounds.x >= 0 && bounds.x + 200 <= 1000, "{bounds:?}");
            if let Outing::Walking { up, facing, .. } = outing
                && *up > 0.0
            {
                assert_eq!(*facing, 1.0, "to the nearest edge");
            }
        }
        let furthest = desk.cats().into_iter().fold(0.0, f32::max);
        assert_eq!(furthest, 1000.0, "all of the window's width is outside");

        desk.seen.clear();
        desk.run(false, 60_000);
        assert_eq!(desk.story(), ["gone", "walking", "home"]);
        assert_eq!(desk.window, HOME);
        assert!(!desk.trip.is_away());
        assert_eq!(desk.trip.visible(), 1.0);
        let gone = desk
            .seen
            .iter()
            .filter(|(_, outing, _)| *outing == Outing::Gone);
        let waited = gone.count() as u64 * FRAME;
        let least = RETURNS_AFTER.as_millis() as u64;
        assert!((least - 500..=least + 1_100).contains(&waited), "{waited}");
    }

    #[test]
    fn every_way_to_peek_is_drawn_at_its_edge() {
        let mut found = Vec::new();
        for offset in 0..40 {
            let mut desk = Desk::new(window(100, 300), &[MAIN]);
            // Microseconds decide, and the test counts in milliseconds.
            desk.now += offset;
            desk.until(true, |outing| matches!(outing, Outing::Peeking { .. }));
            let Outing::Peeking { peek, side, .. } = desk.trip.outing() else {
                unreachable!()
            };
            assert_eq!(side, -1.0);
            let bottom = if UPWARD { 0 } else { 600 };
            let place = match peek {
                Peek::Bottom => window(0, bottom),
                _ => window(0, 300),
            };
            assert_eq!(desk.window, place);
            if !found.contains(&peek) {
                found.push(peek);
            }
        }
        assert_eq!(found.len(), 3);
    }

    #[test]
    fn a_change_of_mind_never_makes_it_jump() {
        // Turn around after so many milliseconds on the way out, and again on the way in.
        for turns_after in (1_000..14_000).step_by(700) {
            let mut desk = Desk::new(HOME, &[MAIN]);
            desk.run(true, turns_after);
            desk.run(false, 4_500);
            desk.run(true, 2_500);
            desk.run(false, 60_000);
            assert_eq!(desk.window, HOME, "{turns_after}");
            assert!(!desk.trip.is_away());
            let mut before = HOME.x as f32;
            for cat in desk.cats() {
                assert!((cat - before).abs() < 8.0, "{turns_after}: {before} {cat}");
                before = cat;
            }
            let mut last_out = 0.0;
            for (_, outing, _) in &desk.seen {
                let out = match outing {
                    Outing::Peeking { out, .. } => *out,
                    _ => 0.0,
                };
                assert!((out - last_out).abs() < 0.12, "{turns_after}");
                last_out = out;
            }
        }
    }

    #[test]
    fn a_short_pause_does_not_bring_it_back() {
        let mut desk = Desk::new(HOME, &[MAIN]);
        desk.until(true, |outing| outing == Outing::Gone);
        desk.seen.clear();
        for _ in 0..5 {
            desk.run(false, 400);
            desk.run(true, 3_000);
        }
        assert_eq!(desk.story(), ["gone"], "and it does not peek again");
        let mut desk = Desk::new(HOME, &[MAIN]);
        for _ in 0..5 {
            desk.run(true, 400);
            desk.run(false, 1_500);
        }
        assert_eq!(desk.story(), ["home"]);
    }

    #[test]
    fn it_takes_the_nearest_edge_whatever_is_beyond() {
        let side = |home, screens: &[_]| {
            let mut desk = Desk::new(home, screens);
            desk.until(true, is_walking);
            desk.trip.journey.expect("on its way").side
        };
        assert_eq!(side(HOME, &[MAIN]), 1.0);
        assert_eq!(side(window(100, 300), &[MAIN]), -1.0);
        assert_eq!(side(HOME, &[MAIN, RIGHT]), 1.0);
        assert_eq!(side(window(100, 300), &[LEFT, MAIN]), -1.0);
        assert_eq!(side(HOME, &[LEFT, MAIN, RIGHT]), 1.0);
    }

    #[test]
    fn it_sits_on_the_display_beside_until_the_picture_is_over() {
        for (home, beside, seat) in [
            (HOME, RIGHT, window(1050, 300)),
            (window(100, 300), LEFT, window(-250, 300)),
            // Lower than the display beside begins.
            (
                window(600, 0),
                screen(1000, 400, 900, 500),
                window(1050, 400),
            ),
        ] {
            let mut desk = Desk::new(home, &[MAIN, beside]);
            desk.run(true, 60_000);
            assert_eq!(desk.story(), ["home", "startled", "walking", "home"]);
            assert_eq!(desk.window, seat);
            assert!(!desk.trip.is_away(), "the user can touch it there");
            assert_eq!(desk.trip.home(), Some(home), "but that is not its place");
            assert_eq!(desk.trip.next_step(), None);
            for (bounds, _, _) in &desk.seen {
                let on = |screen: OverlayScreenBounds| bounds.clamp_to(screen) == *bounds;
                assert!(on(MAIN) || on(beside), "{bounds:?} is across two displays");
            }
            desk.seen.clear();
            desk.run(false, 60_000);
            assert_eq!(desk.story(), ["home", "walking", "home"]);
            assert_eq!((desk.window, desk.trip.home()), (home, None));
        }
    }

    #[test]
    fn it_hides_after_all_when_the_display_beside_is_wanted_too() {
        let mut desk = Desk::new(HOME, &[MAIN, RIGHT]);
        desk.run(true, 30_000);
        desk.seen.clear();
        desk.taken = vec![RIGHT];
        desk.run(true, 30_000);
        assert_eq!(desk.story(), ["home", "walking", "peeking", "gone"]);
        desk.run(false, 30_000);
        assert_eq!((desk.window, desk.trip.home()), (HOME, None));
    }

    #[test]
    fn where_the_user_puts_it_meanwhile_is_its_new_place() {
        let mut desk = Desk::new(HOME, &[MAIN, RIGHT]);
        desk.run(true, 30_000);
        desk.ready = false;
        desk.window = window(1500, 200);
        desk.run(false, 200);
        desk.ready = true;
        assert_eq!(desk.trip.home(), None);
        desk.run(false, 30_000);
        assert_eq!(desk.window, window(1500, 200));
    }

    #[test]
    fn the_window_stays_on_its_display_between_two_others() {
        let below = screen(0, -800, 1000, 800);
        let above = screen(0, 800, 1000, 800);
        for offset in 0..12 {
            let mut desk = Desk::new(HOME, &[LEFT, MAIN, RIGHT, below, above]);
            desk.taken = vec![RIGHT];
            desk.now += offset;
            desk.until(true, |outing| outing == Outing::Gone);
            for (bounds, _, _) in &desk.seen {
                assert!((0..=800).contains(&bounds.x), "{bounds:?}");
                assert!((0..=600).contains(&bounds.y), "{bounds:?}");
            }
        }
    }

    #[test]
    fn a_changed_desktop_or_a_switched_off_setting_ends_it_in_a_visible_place() {
        let mut desk = Desk::new(HOME, &[MAIN]);
        desk.until(true, |outing| outing == Outing::Gone);
        assert_eq!(desk.trip.end(), Some(HOME));
        assert_eq!(desk.trip.end(), None);
        assert_eq!(
            (desk.trip.outing(), desk.trip.visible()),
            (Outing::Home, 1.0)
        );

        let mut desk = Desk::new(window(1600, 300), &[MAIN, RIGHT]);
        desk.until(true, |outing| outing == Outing::Gone);
        desk.screens = vec![MAIN];
        desk.run(false, 1_000);
        assert!(!desk.trip.is_away());
        assert_eq!(desk.window, window(800, 300), "its display is gone");
    }

    #[test]
    fn nothing_begins_in_the_users_hand() {
        let mut desk = Desk::new(HOME, &[MAIN]);
        desk.ready = false;
        desk.run(true, 5_000);
        assert_eq!(desk.story(), ["home"]);
        desk.ready = true;
        desk.run(true, FRAME);
        assert_eq!(desk.trip.outing(), Outing::Startled);
    }

    #[test]
    fn a_long_pause_is_not_walked_through() {
        let mut desk = Desk::new(window(400, 300), &[MAIN]);
        desk.until(true, is_walking);
        let before = desk.trip.journey.expect("on its way").travelled;
        desk.now += 8 * 60 * 60 * 1000;
        desk.run(true, FRAME);
        let after = desk.trip.journey.expect("on its way").travelled;
        assert!(after - before < 20.0);
    }

    #[test]
    fn a_model_that_cannot_walk_fades_where_it_is() {
        let mut desk = Desk::new(HOME, &[MAIN]);
        desk.walks = false;
        desk.run(true, 10_000);
        assert_eq!(desk.story(), ["home", "gone"]);
        assert_eq!(desk.trip.visible(), 0.0);
        desk.run(false, 10_000);
        assert_eq!(desk.story(), ["home", "gone", "home"]);
        assert!(!desk.trip.is_away());
        let mut before = 1.0;
        for (bounds, _, visible) in &desk.seen {
            assert_eq!(*bounds, HOME);
            assert!((visible - before).abs() < 0.1);
            before = *visible;
        }
    }

    #[test]
    fn a_window_partly_outside_begins_where_it_is() {
        let mut desk = Desk::new(window(-80, 300), &[MAIN]);
        desk.until(true, is_walking);
        desk.run(true, 200);
        let mut before = -80.0;
        for cat in desk.cats() {
            assert!((cat - before).abs() < 8.0);
            before = cat;
        }
        desk.until(true, |outing| outing == Outing::Gone);
        desk.run(false, 20_000);
        assert_eq!(desk.window, window(-80, 300));
    }
}
