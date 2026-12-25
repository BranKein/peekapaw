//! Which motion the cat is in, and why.
//!
//! Everything here is a decision about time and facts; nothing here knows where
//! a paw is drawn. `Pose` is ordered by priority, and the highest one that
//! currently applies wins.

use crate::{CatInput, Outing, PawInput};
use peekapaw_agent_events::{AgentEvent, AgentEventKind};
use std::{collections::VecDeque, time::Duration};

/// What the cat is doing, lowest priority first. Typing is not a pose: a paw
/// that no pose needs keeps following the keyboard.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub enum Pose {
    #[default]
    Idle,
    Grooming,
    Playing,
    Yawning,
    SleepingUpright,
    SleepingLoaf,
    HoldingMouse,
    Batting,
    Petted,
    Clicked,
    /// Clicked too often. Petting makes up for it at once.
    Angry,
    /// And still clicked after that.
    Sulking,
    AgentFinished,
    AgentNeedsAttention,
    /// Above the agent poses, because a cat cannot sit and wave in mid-air. The
    /// speech bubble does not depend on the pose and shows meanwhile.
    Lifted,
    /// First, because a password must not wait for a reaction to end.
    CoveringEyes,
}

/// A process that forgets to turn secure input off must not leave the cat
/// hiding forever. The pose comes back only after the signal has been off.
pub(crate) const COVER_LIMIT: Duration = Duration::from_secs(30);
pub(crate) const CLICK_DURATION: Duration = Duration::from_millis(750);
const FINISHED_DURATION: Duration = Duration::from_secs(5);
const ATTENTION_DURATION: Duration = Duration::from_secs(12);
/// A press held longer, or moved further, is not a click.
const CLICK_MAXIMUM_PRESS: Duration = Duration::from_millis(400);
/// The pointer may be one frame old when the press arrives, so this also has to
/// fit the last bit of a hand coming to rest.
const CLICK_MAXIMUM_TRAVEL: f64 = 12.0;
/// A window that moved this far under a held button is being dragged.
const LIFT_TRAVEL: i32 = 3;
/// How long the notice about running work stays when the number of jobs changes, and
/// after the pointer left what stands for them.
const WORK_DURATION: Duration = Duration::from_secs(5);
const WORK_LINGER: Duration = Duration::from_millis(400);
/// A pointer that has not moved for this long is nothing to look at any more.
const POINTER_RESTS: Duration = Duration::from_secs(2);
const MAXIMUM_WAITING_EVENTS: usize = 4;
/// Canvas pixels stroked over the head before it counts as petting.
const PET_STROKE: f32 = 110.0;
const PET_LINGER: Duration = Duration::from_millis(1200);

/// Stands for "never" and leaves room to add to it.
const NEVER: Duration = Duration::from_secs(u32::MAX as u64);
/// Comes first, so that falling asleep is announced.
pub(crate) const YAWN_DURATION: Duration = Duration::from_millis(2200);
/// The head shake on waking.
pub(crate) const WAKE_DURATION: Duration = Duration::from_millis(1000);

/// This many clicks within the window make the cat angry. Touches of the whiskers
/// or the tail add to the same annoyance, each its share for as long as its window.
pub(crate) const ANGER_CLICKS: u8 = 5;
pub(crate) const ANGER_WINDOW: Duration = Duration::from_secs(3);
pub(crate) const ANGER_TOUCHES: u8 = 4;
pub(crate) const TOUCH_WINDOW: Duration = Duration::from_secs(6);
pub(crate) const ANGER_DURATION: Duration = Duration::from_secs(2);
/// This many more while it is angry make it turn its back.
pub(crate) const SULK_CLICKS: u8 = 3;
pub(crate) const SULK_TOUCHES: u8 = 2;
pub(crate) const SULK_DURATION: Duration = Duration::from_secs(5);
/// Each touch of the tail while it sulks adds this, up to the longest.
pub(crate) const SULK_MORE: Duration = Duration::from_millis(1500);
pub(crate) const SULK_LONGEST: Duration = Duration::from_secs(10);
/// A pointer that leaves again before this only crossed, unless it was there just
/// before, within `TOUCH_AGAIN`.
pub(crate) const TOUCH_DWELL: Duration = Duration::from_millis(100);
pub(crate) const TOUCH_AGAIN: Duration = Duration::from_millis(1500);
/// Coming back sooner than this is still the same touch.
pub(crate) const TOUCH_GAP: Duration = Duration::from_millis(120);
/// A hand that held the button may still be on the part it let go over.
const TOUCH_AFTER_BUTTON: Duration = Duration::from_millis(300);

/// Seconds between two bouts of batting.
const BAT_REST: [f32; 2] = [2.2, 5.7];
/// How far from the shoulder a pointer is worth reaching for.
const BAT_DISTANCE: f32 = 225.0;
/// Below this the pointer is among the keys.
const BAT_LOWEST: f32 = 560.0;
/// Recent pointer travel, in canvas pixels, that is brisk enough to notice.
const BRISK: f32 = 90.0;

/// A paw goes to the mouse beyond the first distance and stays until within the
/// second, so that a pointer near the border does not make it flicker.
const MOUSE_DISTANCE: [f32; 2] = [380.0, 320.0];
const MOUSE_LINGER: Duration = Duration::from_millis(1500);
/// Hands that have just typed are not free for the pointer yet.
const TYPING_LINGER: Duration = Duration::from_millis(1200);
const MAXIMUM_STEP: f32 = 0.1;

pub(crate) const GROOM_DURATION: Duration = Duration::from_millis(3200);
/// Seconds between two washes.
const GROOM_REST: [f32; 2] = [180.0, 420.0];
/// Nothing may have happened for this long before a wash.
const GROOM_QUIET: Duration = Duration::from_secs(10);
/// Seconds between two plays, which need the same quiet as a wash.
const PLAY_REST: [f32; 2] = [150.0, 420.0];
/// Petting that lasts this long makes the cat knead.
const KNEAD_AFTER: Duration = Duration::from_millis(2500);
/// Seconds a pointer rests near the cat before it gets a slow blink.
const SLOW_BLINK_REST: [f32; 2] = [3.0, 5.0];
const SLOW_BLINK_DISTANCE: f32 = 420.0;
/// An ear twitches at most once in each of these.
const TWITCH_SLOT: f32 = 9.0;
const TWITCH: f32 = 0.45;

/// Spread from the clock: a test chooses the moment, and so the outcome.
pub(crate) fn chance(now: Duration) -> f32 {
    let mut bits = (now.as_nanos() as u64).wrapping_add(0x9e37_79b9_7f4a_7c15);
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((bits ^ (bits >> 31)) >> 40) as f32 / (1 << 24) as f32
}

fn between([low, high]: [f32; 2], now: Duration) -> Duration {
    Duration::from_secs_f32(low + (high - low) * chance(now))
}

#[derive(Clone, Copy, Debug)]
struct Press {
    at: Duration,
    screen: [f64; 2],
    window_origin: [i32; 2],
    on_cat: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Stroke {
    last_x: f32,
    direction: f32,
    length: f32,
    /// A pointer merely passing over the head never turns around.
    turned: bool,
    last_moved: Duration,
}

/// How the cat goes for a pointer.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Swipe {
    Tap,
    DoubleTap,
    Swat,
    /// With both paws, for a pointer in front of the chest.
    Catch,
}

impl Swipe {
    /// Each with its weight. The catch comes last, for it is not always possible.
    const ALL: [(Self, f32); 4] = [
        (Self::Tap, 4.0),
        (Self::DoubleTap, 3.0),
        (Self::Swat, 1.5),
        (Self::Catch, 2.0),
    ];
    const CATCH_WIDTH: f32 = 140.0;

    pub(crate) fn duration(self) -> Duration {
        Duration::from_millis(match self {
            Self::Tap => 900,
            Self::DoubleTap => 1050,
            Self::Swat => 1100,
            Self::Catch => 1400,
        })
    }
}

/// What a pointer can touch on the cat, with the side, `-1` for the left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Part {
    Ear(f32),
    Whiskers(f32),
    Tail,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Touch {
    pub(crate) part: Part,
    pub(crate) since: Duration,
    counted: bool,
}

/// The face a click gets.
#[derive(Clone, Copy, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Startle {
    #[default]
    Squint,
    Surprise,
    Wink,
}

impl Startle {
    const ALL: [(Self, f32); 3] = [
        (Self::Squint, 1.0),
        (Self::Surprise, 1.0),
        (Self::Wink, 1.0),
    ];
}

/// What the cat does to pass the time.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Play {
    /// Lies down and rolls about.
    Roll,
    /// Bats at a ball of yarn that rolls in.
    Yarn,
    /// Lies down to it, bats it and holds it.
    YarnLying,
}

impl Play {
    const ALL: [(Self, f32); 3] = [(Self::Roll, 1.0), (Self::Yarn, 1.0), (Self::YarnLying, 1.0)];
    const LONGEST: Duration = Self::YarnLying.duration();

    pub(crate) const fn duration(self) -> Duration {
        Duration::from_millis(match self {
            Self::Roll => 9_000,
            Self::Yarn => 7_200,
            Self::YarnLying => 13_500,
        })
    }
}

/// Pick by weight, but never the same one three times in a row.
fn pick<T: Copy + PartialEq>(options: &[(T, f32)], last: &mut [Option<T>; 2], now: Duration) -> T {
    let allowed = |option: &&(T, f32)| last.iter().any(|last| *last != Some(option.0));
    let total: f32 = options
        .iter()
        .filter(allowed)
        .map(|(_, weight)| weight)
        .sum();
    let mut left = chance(now) * total;
    let mut picked = options[0].0;
    for (option, weight) in options.iter().filter(allowed) {
        picked = *option;
        left -= weight;
        if left < 0.0 {
            break;
        }
    }
    *last = [last[1], Some(picked)];
    picked
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bat {
    pub(crate) since: Duration,
    pub(crate) swipe: Swipe,
    /// `-1` for the left paw, `1` for the right one.
    pub(crate) side: f32,
}

#[derive(Debug, Default)]
pub(crate) struct Motion {
    last_update: Option<Duration>,
    covering_since: Option<Duration>,
    showing: Option<(AgentEvent, Duration)>,
    waiting: VecDeque<AgentEvent>,
    jobs: usize,
    /// Since when and until when the notice about them shows.
    work_notice: Option<[Duration; 2]>,
    mouse_was_down: bool,
    mouse_presses: u64,
    press: Option<Press>,
    lifted: bool,
    clicked_at: Option<Duration>,
    startles: [Option<Startle>; 2],
    /// Since when it has noticed that it had better leave.
    startled_since: Option<Duration>,
    /// Shares of the next worse mood, and until when each counts.
    annoyance: VecDeque<(f32, Duration)>,
    /// `Angry` or `Sulking`, since when and until when.
    mood: Option<(Pose, [Duration; 2])>,
    touched: Option<Touch>,
    /// The touch before, and when it ended.
    let_go: Option<(Touch, Duration)>,
    button_held_at: Option<Duration>,
    stroke: Option<Stroke>,

    screen: Option<[f64; 2]>,
    pointer: Option<[f32; 2]>,
    /// How far the pointer came since the last update, on the canvas.
    moved: [f32; 2],
    /// The same on the desktop, sideways only.
    dragged: f32,
    /// Travel that fades within a second or two.
    brisk: f32,
    pointer_moved_at: Duration,
    paws: [PawInput; 2],
    typed_at: Option<Duration>,

    quiet_since: Duration,
    sleep_after: Duration,
    asleep: Option<Pose>,
    woke_at: Option<Duration>,
    bat: Option<Bat>,
    bat_rests_until: Duration,
    swipes: [Option<Swipe>; 2],
    holding_mouse: bool,

    petted_since: Option<Duration>,
    groomed_at: Option<Duration>,
    grooms_after: Option<Duration>,
    playing: Option<(Play, Duration)>,
    plays_after: Option<Duration>,
    plays: [Option<Play>; 2],
}

impl Motion {
    pub(crate) fn notify(&mut self, event: AgentEvent, now: Duration) {
        let shows_now = self.showing.as_ref().is_none_or(|(current, _)| {
            current.kind == AgentEventKind::Finished && event.kind == AgentEventKind::NeedsAttention
        });
        if shows_now {
            self.showing = Some((event, now));
            return;
        }
        if self.waiting.len() == MAXIMUM_WAITING_EVENTS {
            self.waiting.pop_front();
        }
        self.waiting.push_back(event);
    }

    pub(crate) fn update(&mut self, input: &CatInput, now: Duration) -> Pose {
        if input.signals.outing != Outing::Home {
            return self.away(input, now);
        }
        self.startled_since = None;
        if input.signals.secure_input {
            self.covering_since.get_or_insert(now);
        } else {
            self.covering_since = None;
        }
        self.sleep_after = input.settings.sleep_after.unwrap_or(NEVER);
        self.advance_events(now);
        self.advance_mood(now);
        let tapped = self.track_button(input, now);
        self.track_stroke(input, now);
        if self.petting(now) {
            self.calm();
        }
        let pointer_moved = self.track_pointer(input, now);
        // The first update only learns how much was typed before the cat came.
        let typing = input.paws.iter().any(|paw| paw.held)
            || (self.last_update.is_some() && self.paws != input.paws);
        self.paws = input.paws;
        if typing {
            self.typed_at = Some(now);
        }

        let reaction = self.reaction(now);
        let first = self.last_update.replace(now).is_none();
        if first
            || pointer_moved
            || typing
            || input.mouse_left_down
            || tapped
            || input.other_input
            || reaction.is_some()
        {
            self.quiet_since = now;
            if self.asleep.take().is_some() {
                self.woke_at = Some(now);
            }
        }
        if reaction == Some(Pose::Petted) {
            self.petted_since.get_or_insert(now);
        } else {
            self.petted_since = None;
        }
        if let Some(pose) = reaction {
            self.woke_at = None;
            self.stop_batting(now);
            self.holding_mouse = false;
            self.stop_grooming(now);
            self.stop_playing(now);
            return pose;
        }

        let hands_free = !self.typed_within(TYPING_LINGER, now) && self.wake_age(now).is_none();
        let at_rest = hands_free && !input.mouse_left_down && !input.other_input;
        self.advance_bat(input, at_rest && input.settings.batting, now);
        self.advance_mouse(hands_free && input.settings.desk_mouse, now);
        let quiet = now.saturating_sub(self.quiet_since);
        let free = at_rest && self.bat.is_none() && !self.holding_mouse && quiet < self.sleep_after;
        self.advance_grooming(free && self.playing.is_none(), quiet, now);
        // Lying down and rolling yarn need the place where the jobs are.
        let room = self.groomed_at.is_none() && self.jobs == 0;
        self.advance_play(free && room, quiet, now);
        if self.bat.is_some() {
            Pose::Batting
        } else if self.holding_mouse {
            Pose::HoldingMouse
        } else if self.groomed_at.is_some() {
            Pose::Grooming
        } else if self.playing.is_some() {
            Pose::Playing
        } else if (self.sleep_after..self.sleep_after + YAWN_DURATION).contains(&quiet) {
            Pose::Yawning
        } else if quiet >= self.sleep_after {
            *self.asleep.get_or_insert(if chance(now) < 0.5 {
                Pose::SleepingUpright
            } else {
                Pose::SleepingLoaf
            })
        } else {
            Pose::Idle
        }
    }

    /// The cat has left or is about to. It takes no notice of anything, and is wide
    /// awake when it returns.
    fn away(&mut self, input: &CatInput, now: Duration) -> Pose {
        self.advance_events(now);
        self.stop_batting(now);
        self.stop_grooming(now);
        self.stop_playing(now);
        self.calm();
        self.holding_mouse = false;
        self.covering_since = None;
        self.press = None;
        self.lifted = false;
        self.stroke = None;
        self.pointer = None;
        self.asleep = None;
        self.woke_at = None;
        self.paws = input.paws;
        self.mouse_was_down = input.mouse_left_down;
        self.mouse_presses = input.mouse_left_presses;
        self.quiet_since = now;
        self.last_update = Some(now);
        if input.signals.outing != Outing::Startled {
            self.clicked_at = None;
            return Pose::Idle;
        }
        if self.startled_since.is_none() {
            self.startled_since = Some(now);
            self.clicked_at = Some(now);
            self.startles[1] = Some(Startle::Surprise);
        }
        if self.click_age(now).is_some() {
            Pose::Clicked
        } else {
            Pose::Idle
        }
    }

    /// What somebody or something is doing to the cat right now.
    fn reaction(&self, now: Duration) -> Option<Pose> {
        if self
            .covering_since
            .is_some_and(|since| now.saturating_sub(since) < COVER_LIMIT)
        {
            return Some(Pose::CoveringEyes);
        }
        if self.lifted {
            return Some(Pose::Lifted);
        }
        if let Some((event, _)) = &self.showing {
            return Some(match event.kind {
                AgentEventKind::NeedsAttention => Pose::AgentNeedsAttention,
                _ => Pose::AgentFinished,
            });
        }
        if let Some((mood, _)) = self.mood {
            return Some(mood);
        }
        if self.click_age(now).is_some() {
            return Some(Pose::Clicked);
        }
        self.petting(now).then_some(Pose::Petted)
    }

    fn petting(&self, now: Duration) -> bool {
        self.stroke.is_some_and(|stroke| {
            stroke.turned
                && stroke.length >= PET_STROKE
                && now.saturating_sub(stroke.last_moved) < PET_LINGER
        })
    }

    /// The event in the speech bubble and how long it has been there. The bubble
    /// stays readable while the paws cover the eyes.
    pub(crate) fn event(&self, now: Duration) -> Option<(&AgentEvent, Duration)> {
        self.showing
            .as_ref()
            .map(|(event, since)| (event, now.saturating_sub(*since)))
    }

    /// Take note of how many jobs run, before `update` for the same moment. `asked` is
    /// whether the user points at what stands for them.
    pub(crate) fn work(&mut self, jobs: usize, asked: bool, now: Duration) {
        let changed = std::mem::replace(&mut self.jobs, jobs) != jobs;
        self.work_notice = self
            .work_notice
            .filter(|[_, until]| jobs > 0 && now < *until);
        let lasts = if changed { WORK_DURATION } else { WORK_LINGER };
        if jobs > 0 && (changed || asked) {
            let [since, until] = self.work_notice.unwrap_or([now; 2]);
            self.work_notice = Some([since, until.max(now + lasts)]);
        }
        // An event goes first, and this has its time after that.
        if self.showing.is_some() && self.work_notice.is_some() {
            self.work_notice = Some([now, now + WORK_DURATION]);
        }
    }

    pub(crate) fn jobs(&self) -> usize {
        self.jobs
    }

    /// How long the notice about running work has been there.
    pub(crate) fn work_notice_age(&self, now: Duration) -> Option<Duration> {
        self.work_notice
            .filter(|_| self.showing.is_none())
            .map(|[since, _]| now.saturating_sub(since))
    }

    /// Whether there is no pointer to follow with the eyes.
    pub(crate) fn pointer_rests(&self, now: Duration) -> bool {
        self.pointer.is_none() || now.saturating_sub(self.pointer_moved_at) >= POINTER_RESTS
    }

    pub(crate) fn click_age(&self, now: Duration) -> Option<Duration> {
        self.clicked_at
            .map(|at| now.saturating_sub(at))
            .filter(|age| *age < CLICK_DURATION)
    }

    /// The face the last click got.
    pub(crate) fn startle(&self) -> Startle {
        self.startles[1].unwrap_or_default()
    }

    pub(crate) fn activity(&self, pose: Pose) -> String {
        match (pose, self.bat, self.playing) {
            (Pose::Batting, Some(bat), _) => format!("{pose:?} {:?}", bat.swipe),
            (Pose::Playing, _, Some((play, _))) => format!("{pose:?} {play:?}"),
            (Pose::Clicked, ..) => format!("{pose:?} {:?}", self.startle()),
            _ => format!("{pose:?}"),
        }
    }

    pub(crate) fn play(&self, now: Duration) -> Option<(Play, Duration)> {
        self.playing
            .map(|(play, since)| (play, now.saturating_sub(since)))
    }

    pub(crate) fn wake_age(&self, now: Duration) -> Option<Duration> {
        self.woke_at
            .map(|at| now.saturating_sub(at))
            .filter(|age| *age < WAKE_DURATION)
    }

    pub(crate) fn groom_age(&self, now: Duration) -> Option<Duration> {
        self.groomed_at.map(|at| now.saturating_sub(at))
    }

    /// How long the yawn has lasted. Only meaningful while the cat yawns.
    pub(crate) fn yawn_age(&self, now: Duration) -> Duration {
        now.saturating_sub(self.quiet_since + self.sleep_after)
    }

    pub(crate) fn kneading(&self, now: Duration) -> bool {
        self.petted_since
            .is_some_and(|since| now.saturating_sub(since) >= KNEAD_AFTER)
    }

    /// How far the eyes are shut by the slow blink a resting pointer gets.
    pub(crate) fn slow_blink(&self, now: Duration) -> f32 {
        let near = self
            .pointer
            .is_some_and(|[x, y]| (x - 300.0).hypot(y - 350.0) < SLOW_BLINK_DISTANCE);
        if !near || self.typed_within(TYPING_LINGER, now) {
            return 0.0;
        }
        let begins = self.pointer_moved_at + between(SLOW_BLINK_REST, self.pointer_moved_at);
        let age = now.saturating_sub(begins).as_secs_f32();
        (age / 0.5).min((1.5 - age) / 0.6).clamp(0.0, 1.0)
    }

    pub(crate) fn bat(&self) -> Option<Bat> {
        self.bat
    }

    /// Where the pointer is on the canvas, unless the cat is told to ignore it.
    pub(crate) fn pointer(&self) -> Option<[f32; 2]> {
        self.pointer
    }

    pub(crate) fn pointer_step(&self) -> [f32; 2] {
        self.moved
    }

    pub(crate) fn drag_step(&self) -> f32 {
        self.dragged
    }

    /// Whether a pointer worth batting at is near.
    pub(crate) fn watching(&self) -> bool {
        self.bat.is_some() || (self.brisk > BRISK && self.pointer.is_some_and(within_reach))
    }

    fn typed_within(&self, period: Duration, now: Duration) -> bool {
        self.typed_at
            .is_some_and(|at| now.saturating_sub(at) < period)
    }

    fn advance_events(&mut self, now: Duration) {
        let expired = self.showing.as_ref().is_some_and(|(event, since)| {
            let duration = match event.kind {
                AgentEventKind::NeedsAttention => ATTENTION_DURATION,
                _ => FINISHED_DURATION,
            };
            now.saturating_sub(*since) >= duration
        });
        if expired {
            self.showing = self.waiting.pop_front().map(|event| (event, now));
        }
    }

    /// Returns whether a press came and went between two frames.
    // shortcut: the pointer is compared with the window's box, so a click on
    // another window lying over the cat also counts; use the native window's own
    // mouse messages if that is ever noticed.
    fn track_button(&mut self, input: &CatInput, now: Duration) -> bool {
        let down = input.mouse_left_down;
        let hand = input.hand();
        let pointer = input.signals.pointer.filter(|_| hand.is_some());
        let pressed = self.last_update.is_some() && self.mouse_presses != input.mouse_left_presses;
        self.mouse_presses = input.mouse_left_presses;
        // Came and went since the last frame, too short to have gone anywhere.
        let tapped = pressed && !down && !self.mouse_was_down;
        if down && !self.mouse_was_down {
            self.press = pointer.map(|pointer| Press {
                at: now,
                screen: pointer.screen,
                window_origin: pointer.window_origin,
                on_cat: hand.is_some_and(over_cat),
            });
        } else if !down && self.mouse_was_down {
            let clicked = self
                .press
                .take()
                .zip(pointer)
                .is_some_and(|(press, pointer)| {
                    press.on_cat
                        && !self.lifted
                        && now.saturating_sub(press.at) <= CLICK_MAXIMUM_PRESS
                        && (pointer.screen[0] - press.screen[0])
                            .hypot(pointer.screen[1] - press.screen[1])
                            <= CLICK_MAXIMUM_TRAVEL
                });
            if clicked {
                self.click(now);
            }
        } else if tapped && hand.is_some_and(over_cat) {
            self.click(now);
        }
        // Only the window following the hand is a drag, so this stays right
        // whatever decides that a window may be moved.
        self.lifted = down
            && (self.lifted
                || self.press.zip(pointer).is_some_and(|(press, pointer)| {
                    (0..2).any(|axis| {
                        (pointer.window_origin[axis] - press.window_origin[axis]).abs()
                            >= LIFT_TRAVEL
                    })
                }));
        self.mouse_was_down = down;
        tapped
    }

    fn click(&mut self, now: Duration) {
        self.clicked_at = Some(now);
        pick(&Startle::ALL, &mut self.startles, now);
        // Strokes from before the click do not make up for it.
        self.stroke = None;
        // A click also acknowledges the event the cat is showing, and nobody is
        // cross about that.
        if self.showing.take().is_some() {
            self.showing = self.waiting.pop_front().map(|event| (event, now));
            return;
        }
        self.annoy([ANGER_CLICKS, SULK_CLICKS], ANGER_WINDOW, now);
    }

    /// Something that alone makes the cat angry when done as often as the first
    /// count within `window`, and makes it sulk as often as the second after that.
    fn annoy(&mut self, [to_anger, to_sulk]: [u8; 2], window: Duration, now: Duration) {
        self.annoyance.retain(|(_, until)| now < *until);
        let (next, lasting, times) = match self.mood {
            None => (Pose::Angry, ANGER_DURATION, to_anger),
            Some((Pose::Angry, _)) => (Pose::Sulking, SULK_DURATION, to_sulk),
            Some(_) => return,
        };
        self.annoyance
            .push_back((1.0 / f32::from(times), now + window));
        // Thirds and fifths do not add up to one exactly.
        if self.annoyance.iter().map(|(share, _)| share).sum::<f32>() > 0.999 {
            self.annoyance.clear();
            self.mood = Some((next, [now, now + lasting]));
        }
    }

    fn calm(&mut self) {
        self.mood = None;
        self.annoyance.clear();
    }

    pub(crate) fn touched(&self) -> Option<Touch> {
        self.touched
    }

    /// Take note of what the pointer touches, before `update` for the same moment.
    pub(crate) fn touch(&mut self, part: Option<Part>, button_down: bool, now: Duration) {
        if button_down {
            self.button_held_at = Some(now);
        }
        // Holding, dragging and stroking are something else, and a cat that calls
        // or sleeps is not cross.
        let innocent = self
            .button_held_at
            .is_some_and(|at| now.saturating_sub(at) < TOUCH_AFTER_BUTTON)
            || self.showing.is_some()
            || self.asleep.is_some()
            || self.petting(now)
            || matches!(part, Some(Part::Ear(_)));
        if self.touched.map(|touch| touch.part) != part {
            if let Some(touch) = self.touched {
                self.let_go = Some((touch, now));
            }
            let before = self
                .let_go
                .filter(|(touch, _)| Some(touch.part) == part)
                .map(|(touch, ended)| (touch, now.saturating_sub(ended)));
            self.touched = part.map(|part| match before {
                Some((touch, gap)) if gap < TOUCH_GAP => touch,
                before => {
                    let again = before.is_some_and(|(_, gap)| gap < TOUCH_AGAIN);
                    if again && !innocent {
                        self.count_touch(now);
                    }
                    Touch {
                        part,
                        since: now,
                        counted: again,
                    }
                }
            });
        }
        if let Some(touch) = &mut self.touched
            && !touch.counted
            && (innocent || now.saturating_sub(touch.since) >= TOUCH_DWELL)
        {
            touch.counted = true;
            if !innocent {
                self.count_touch(now);
            }
        }
    }

    fn count_touch(&mut self, now: Duration) {
        if let Some((Pose::Sulking, [since, until])) = &mut self.mood {
            *until = (*until + SULK_MORE).min(*since + SULK_LONGEST);
        } else {
            self.annoy([ANGER_TOUCHES, SULK_TOUCHES], TOUCH_WINDOW, now);
        }
    }

    fn advance_mood(&mut self, now: Duration) {
        if self.mood.is_some_and(|(_, [_, until])| now >= until) {
            self.calm();
        }
    }

    fn track_stroke(&mut self, input: &CatInput, now: Duration) {
        let Some([x, _]) = input
            .hand()
            .filter(|point| !input.mouse_left_down && over_head(*point))
            // Whiskers are not for petting; strokes between them count.
            .filter(|_| {
                !self
                    .touched
                    .is_some_and(|touch| matches!(touch.part, Part::Whiskers(_)))
            })
        else {
            // Petting ends by itself, so a pointer that slips off keeps the glow.
            if self
                .stroke
                .is_some_and(|stroke| now.saturating_sub(stroke.last_moved) >= PET_LINGER)
            {
                self.stroke = None;
            }
            return;
        };
        let stroke = self.stroke.get_or_insert(Stroke {
            last_x: x,
            last_moved: now,
            ..Stroke::default()
        });
        if now.saturating_sub(stroke.last_moved) >= PET_LINGER {
            stroke.length = 0.0;
            stroke.turned = false;
        }
        let moved = x - stroke.last_x;
        // Below this a resting hand would count as stroking.
        if moved.abs() < 2.0 {
            return;
        }
        if stroke.direction * moved < 0.0 {
            stroke.turned = true;
        }
        stroke.direction = moved.signum();
        stroke.length += moved.abs();
        stroke.last_x = x;
        stroke.last_moved = now;
    }

    /// Returns whether the pointer moved on the desktop.
    fn track_pointer(&mut self, input: &CatInput, now: Duration) -> bool {
        let step = self.last_update.map_or(0.0, |last| {
            now.saturating_sub(last).as_secs_f32().min(MAXIMUM_STEP)
        });
        self.brisk *= (-1.5 * step).exp();
        let last = self.pointer;
        self.pointer = input.gaze.and_then(|_| input.pointer_on_canvas());
        self.moved = match (last, self.pointer) {
            (Some(from), Some(to)) => [to[0] - from[0], to[1] - from[1]],
            _ => [0.0; 2],
        };
        self.brisk += self.moved[0].hypot(self.moved[1]);

        let screen = input.signals.pointer.map(|pointer| pointer.screen);
        let [x, y] = match (self.screen, screen) {
            (Some(from), Some(to)) => [to[0] - from[0], to[1] - from[1]],
            _ => [0.0; 2],
        };
        self.screen = screen.or(self.screen);
        self.dragged = x as f32;
        let moved = x.hypot(y) >= 0.5;
        if moved {
            self.pointer_moved_at = now;
        }
        moved
    }

    fn advance_bat(&mut self, input: &CatInput, allowed: bool, now: Duration) {
        let target = self
            .pointer
            .filter(|point| allowed && input.hand().is_some() && point[1] <= BAT_LOWEST);
        if let Some(bat) = self.bat {
            if target.is_none() || now.saturating_sub(bat.since) >= bat.swipe.duration() {
                self.stop_batting(now);
            }
        } else if let Some(point) = target
            && self.brisk > BRISK
            && now >= self.bat_rests_until
            && self.touched.is_none()
            && within_reach(point)
        {
            let options = if (point[0] - 300.0).abs() < Swipe::CATCH_WIDTH {
                &Swipe::ALL[..]
            } else {
                &Swipe::ALL[..3]
            };
            self.bat = Some(Bat {
                since: now,
                swipe: pick(options, &mut self.swipes, now),
                side: side_of(point),
            });
        }
    }

    fn stop_batting(&mut self, now: Duration) {
        if self.bat.take().is_some() {
            self.bat_rests_until = now + between(BAT_REST, now);
        }
    }

    fn advance_grooming(&mut self, allowed: bool, quiet: Duration, now: Duration) {
        let after = *self
            .grooms_after
            .get_or_insert_with(|| now + between(GROOM_REST, now));
        if let Some(age) = self.groom_age(now) {
            if !allowed || age >= GROOM_DURATION {
                self.stop_grooming(now);
            }
        } else if allowed
            && now >= after
            && (GROOM_QUIET..self.sleep_after.saturating_sub(GROOM_DURATION)).contains(&quiet)
        {
            self.groomed_at = Some(now);
        }
    }

    fn stop_grooming(&mut self, now: Duration) {
        if self.groomed_at.take().is_some() {
            self.grooms_after = Some(now + between(GROOM_REST, now));
        }
    }

    fn advance_play(&mut self, allowed: bool, quiet: Duration, now: Duration) {
        let after = *self
            .plays_after
            .get_or_insert_with(|| now + between(PLAY_REST, now));
        if let Some((play, age)) = self.play(now) {
            // The quiet is shorter than the play once anything has happened.
            if !allowed || quiet < age || age >= play.duration() {
                self.stop_playing(now);
            }
        } else if allowed
            && now >= after
            && (GROOM_QUIET..self.sleep_after.saturating_sub(Play::LONGEST)).contains(&quiet)
        {
            self.playing = Some((pick(&Play::ALL, &mut self.plays, now), now));
        }
    }

    fn stop_playing(&mut self, now: Duration) {
        if self.playing.take().is_some() {
            self.plays_after = Some(now + between(PLAY_REST, now));
        }
    }

    fn advance_mouse(&mut self, allowed: bool, now: Duration) {
        let distance = self
            .pointer
            .filter(|_| allowed)
            .map_or(0.0, |[x, y]| (x - 300.0).hypot(y - 350.0));
        self.holding_mouse = if self.holding_mouse {
            distance > MOUSE_DISTANCE[1] && now.saturating_sub(self.pointer_moved_at) < MOUSE_LINGER
        } else {
            distance > MOUSE_DISTANCE[0] && self.brisk > BRISK
        };
    }
}

/// Which ear twitches and how far into it, from `0` to `1`.
pub(crate) fn twitch(now: Duration, asleep: bool) -> Option<(f32, f32)> {
    let slot = Duration::from_secs_f32(TWITCH_SLOT);
    let index = (now.as_secs_f64() / f64::from(TWITCH_SLOT)) as u64;
    let begins = slot * u32::try_from(index).ok()?;
    let pick = |salt| chance(begins + Duration::from_nanos(salt));
    if pick(1) > if asleep { 0.25 } else { 0.7 } {
        return None;
    }
    let age =
        (now.saturating_sub(begins).as_secs_f32() - pick(2) * (TWITCH_SLOT - TWITCH)) / TWITCH;
    let side = if pick(3) < 0.5 { -1.0 } else { 1.0 };
    (0.0..1.0).contains(&age).then_some((side, age))
}

/// Where a front leg that reaches out begins, at the side of the chest.
pub(crate) fn shoulder(side: f32) -> [f32; 2] {
    [300.0 + side * 42.0, 372.0]
}

fn side_of(point: [f32; 2]) -> f32 {
    if point[0] < 300.0 { -1.0 } else { 1.0 }
}

fn inside(point: [f32; 2], center: [f32; 2], radius: [f32; 2]) -> bool {
    let x = (point[0] - center[0]) / radius[0];
    let y = (point[1] - center[1]) / radius[1];
    x * x + y * y <= 1.0
}

fn over_head(point: [f32; 2]) -> bool {
    inside(point, [300.0, 195.0], [125.0, 118.0])
}

fn over_cat(point: [f32; 2]) -> bool {
    over_head(point)
        || inside(point, [300.0, 400.0], [145.0, 170.0])
        || ((118.0..=482.0).contains(&point[0]) && (500.0..=600.0).contains(&point[1]))
}

fn within_reach(point: [f32; 2]) -> bool {
    // A finger there pets the head or folds an ear.
    let on_face = (point[0] - 300.0).abs() < 85.0 && (50.0..287.0).contains(&point[1]);
    let [x, y] = shoulder(side_of(point));
    !on_face && (point[0] - x).hypot(point[1] - y) < BAT_DISTANCE
}
