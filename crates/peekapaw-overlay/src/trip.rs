//! The way out of a full-screen picture, and back.
//!
//! The cat notices, walks to an edge of its display, peeks in once and stays away until
//! the picture is over; a model that cannot walk fades instead. This module holds the
//! portable part: when the cat leaves, where its window is and what it does there.
//!
//! The window itself never leaves the display. What would be beyond the edge is drawn
//! outside of the window, which cuts it off, so nothing shows on a display next to it.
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
/// However far it is, the way takes no longer.
const LONGEST_WALK: f32 = 6.0;
/// A longer pause is a stall or a computer that slept.
const MAXIMUM_STEP: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Startled(f32),
    /// Either way, by what is wanted now.
    Walking,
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
    screens: Vec<OverlayScreenBounds>,
    wanted: bool,
    last: Option<Duration>,
    journey: Option<Journey>,
    shown: Option<TripView>,
}

impl Trip {
    /// Whether the window is not the user's to touch or to place.
    pub(crate) fn is_away(&self) -> bool {
        self.journey.is_some()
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

    /// Take note of whether the cat is in the way, and of the displays there are.
    ///
    /// Returns where the window belongs if the displays changed under a trip, which
    /// then is over.
    pub(crate) fn look(
        &mut self,
        in_the_way: bool,
        screens: Vec<OverlayScreenBounds>,
        now: Duration,
    ) -> Option<OverlayWindowBounds> {
        self.looked_at = Some(now);
        let changed = self.screens != screens;
        self.screens = screens;
        if changed && let Some(home) = self.end() {
            return Some(home);
        }
        if self.seen.is_none_or(|(before, _)| before != in_the_way) {
            self.seen = Some((in_the_way, now));
        }
        None
    }

    /// Break off at once. Returns where the window belongs, or `None` if it is there.
    pub(crate) fn end(&mut self) -> Option<OverlayWindowBounds> {
        self.seen = None;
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
            Stage::Walking if journey.is_under_way() => Some(PACE),
            Stage::Startled(_) | Stage::Walking | Stage::Outside(_) | Stage::Peeking(..) => {
                Some(GESTURE)
            }
            Stage::Gone => None,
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
        let home = journey.home;
        self.shown = journey
            .advance(self.wanted, step, now)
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
        let nearest = if to_left < to_right { -1.0 } else { 1.0 };
        let joined = |side: f32| {
            screens.iter().any(|other| {
                let beside = i64::from(other.y) < right(home.y, home.height)
                    && right(other.y, other.height) > i64::from(home.y);
                *other != display
                    && beside
                    && if side < 0.0 {
                        i64::from(other.x) < i64::from(display.x)
                            && right(other.x, other.width) >= i64::from(display.x)
                    } else {
                        i64::from(other.x) <= right(display.x, display.width)
                            && right(other.x, other.width) > right(display.x, display.width)
                    }
            })
        };
        let side = if joined(nearest) && !joined(-nearest) {
            -nearest
        } else {
            nearest
        };
        Some(Self {
            stage: if walks {
                Stage::Startled(0.0)
            } else {
                Stage::Walking
            },
            home,
            display,
            walks,
            side,
            distance: (if side < 0.0 { to_left } else { to_right }).max(1) as f32,
            travelled: 0.0,
            up: 0.0,
            facing: side,
        })
    }

    /// Whether it is on its feet and not turning.
    #[cfg(any(target_os = "macos", test))]
    fn is_under_way(&self) -> bool {
        self.walks && self.up >= 1.0 && self.facing.abs() >= 1.0
    }

    /// Returns whether the trip goes on.
    fn advance(&mut self, wanted: bool, step: f32, now: Duration) -> bool {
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
            Stage::Walking => return self.walk(wanted, step),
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

    fn walk(&mut self, wanted: bool, step: f32) -> bool {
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
            let way = if wanted { self.side } else { -self.side };
            if self.facing != way {
                let turn = way * step * 2.0 / TURNS;
                self.facing = (self.facing + turn).clamp(-1.0, 1.0);
            } else {
                let width = self.home.width as f32;
                let speed = (SPEED * width).max(self.distance / LONGEST_WALK);
                self.travelled =
                    (self.travelled + self.side * way * speed * step).clamp(0.0, self.distance);
                if wanted && self.travelled >= self.distance {
                    self.stage = Stage::Outside(0.0);
                }
            }
        }
        true
    }

    fn view(&self) -> TripView {
        let inside = self.home.clamp_to(self.display);
        let far_right = self
            .display
            .x
            .saturating_add_unsigned(self.display.width.saturating_sub(self.home.width));
        let (bounds, outing) = match self.stage {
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
                    Outing::Walking {
                        up: self.up,
                        facing: self.facing,
                        strides: self.travelled / (STRIDE * width),
                        shift: (x - place as f32) / width,
                    },
                )
            }
            Stage::Peeking(peek, age) => {
                let bounds = if peek == Peek::Bottom {
                    let bottom = if UPWARD {
                        self.display.y
                    } else {
                        let spare = self.display.height.saturating_sub(self.home.height);
                        self.display.y.saturating_add_unsigned(spare)
                    };
                    OverlayWindowBounds {
                        y: bottom,
                        ..inside
                    }
                } else {
                    let edge = if self.side < 0.0 {
                        self.display.x
                    } else {
                        far_right
                    };
                    OverlayWindowBounds { x: edge, ..inside }
                };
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
                if self.trip.wants_look(now)
                    && let Some(home) = self.trip.look(in_the_way, self.screens.clone(), now)
                {
                    self.window = home;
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
                Peek::Bottom => window(100, bottom),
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
    fn it_takes_the_edge_no_other_display_is_at() {
        let side = |home, screens: &[_]| {
            let mut desk = Desk::new(home, screens);
            desk.until(true, is_walking);
            desk.trip.journey.expect("on its way").side
        };
        assert_eq!(side(HOME, &[MAIN]), 1.0);
        assert_eq!(side(window(100, 300), &[MAIN]), -1.0);
        assert_eq!(side(HOME, &[MAIN, RIGHT]), -1.0);
        assert_eq!(side(window(100, 300), &[LEFT, MAIN]), 1.0);
        assert_eq!(side(HOME, &[LEFT, MAIN, RIGHT]), 1.0);
        // A display that is beside the edge only further down is not in the way.
        assert_eq!(side(HOME, &[MAIN, screen(1000, 700, 1000, 800)]), 1.0);
    }

    #[test]
    fn the_window_stays_on_its_display_between_two_others() {
        let below = screen(0, -800, 1000, 800);
        let above = screen(0, 800, 1000, 800);
        for offset in 0..12 {
            let mut desk = Desk::new(HOME, &[LEFT, MAIN, RIGHT, below, above]);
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
