use super::*;
use peekapaw_agent_events::{AgentEventKind, AgentSource, ProjectName};
use peekapaw_model::{ModelId, ModelPackageLimits, PresetModelCatalog};
use peekapaw_render::validate_render_snapshot;
use std::path::Path;

const CLAUDE_FINISHED: AgentEvent = AgentEvent {
    source: AgentSource::Claude,
    kind: AgentEventKind::Finished,
    project: None,
    session: None,
};
const CODEX_WAITS: AgentEvent = AgentEvent {
    source: AgentSource::Codex,
    kind: AgentEventKind::NeedsAttention,
    project: None,
    session: None,
};

const CATS: [&str; 5] = ["calico", "tuxedo", "grey", "siamese", "cheese"];

fn preset(id: &str) -> LayeredCat {
    let models = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/models");
    let model = PresetModelCatalog::open(models, ModelPackageLimits::default())
        .expect("preset catalog")
        .load(&ModelId::parse(id).expect("model id"))
        .expect("cat package");
    LayeredCat::load(&model).expect("layered cat")
}

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

/// The default time until the cat sleeps.
const SLEEP_AFTER: Duration = Duration::from_secs(60);

fn at(x: f32, y: f32) -> CatInput {
    CatInput {
        signals: CompanionSignals {
            pointer: Some(WindowPointer {
                window: [x, y],
                screen: [f64::from(x) * 350.0, f64::from(y) * 339.0],
                window_origin: [0, 0],
                reachable: true,
            }),
            secure_input: false,
            outing: Outing::Home,
        },
        gaze: Some([1.0, 1.0]),
        ..CatInput::default()
    }
}

fn pressing(input: CatInput) -> CatInput {
    CatInput {
        mouse_left_down: true,
        ..input
    }
}

fn secure() -> CatInput {
    CatInput {
        signals: CompanionSignals {
            pointer: None,
            secure_input: true,
            outing: Outing::Home,
        },
        ..CatInput::default()
    }
}

/// Rub the head from `from` for a second and return the pose at the end.
fn rub(motion: &mut Motion, from: u64) -> Pose {
    (0..60).fold(Pose::Idle, |_, step| {
        let x = 0.47 + 0.1 * (step as f32 * 0.4).sin();
        motion.update(&at(x, 0.33), ms(from + step * 16))
    })
}

#[test]
fn poses_are_ordered_by_priority() {
    let mut motion = Motion::default();
    assert_eq!(rub(&mut motion, 0), Pose::Petted);
    motion.update(&pressing(at(0.47, 0.33)), ms(1000));
    assert_eq!(motion.update(&at(0.47, 0.33), ms(1050)), Pose::Clicked);
    motion.notify(CLAUDE_FINISHED, ms(1100));
    assert_eq!(
        motion.update(&at(0.47, 0.33), ms(1100)),
        Pose::AgentFinished
    );
    motion.notify(CODEX_WAITS, ms(1150));
    assert_eq!(
        motion.update(&at(0.47, 0.33), ms(1150)),
        Pose::AgentNeedsAttention
    );
    assert_eq!(motion.update(&secure(), ms(1200)), Pose::CoveringEyes);
    assert_eq!(
        motion.event(ms(1200)).map(|(event, _)| event),
        Some(&CODEX_WAITS),
        "the bubble stays while the eyes are covered"
    );
}

#[test]
fn eyes_are_covered_only_while_input_is_secure() {
    let mut motion = Motion::default();
    assert_eq!(motion.update(&secure(), ms(0)), Pose::CoveringEyes);
    assert_eq!(motion.update(&secure(), ms(5_000)), Pose::CoveringEyes);
    assert_eq!(motion.update(&CatInput::default(), ms(5_016)), Pose::Idle);
}

#[test]
fn secure_input_left_on_does_not_hide_the_cat_forever() {
    let mut motion = Motion::default();
    motion.update(&secure(), ms(0));
    assert_eq!(motion.update(&secure(), motion::COVER_LIMIT), Pose::Idle);
    assert_ne!(motion.update(&secure(), ms(3_600_000)), Pose::CoveringEyes);
    // The next password field works again once the signal has been off.
    motion.update(&CatInput::default(), ms(3_600_016));
    assert_eq!(motion.update(&secure(), ms(3_600_032)), Pose::CoveringEyes);
}

#[test]
fn events_wait_their_turn_and_expire() {
    let mut motion = Motion::default();
    motion.notify(CODEX_WAITS, ms(0));
    motion.notify(CLAUDE_FINISHED, ms(10));
    assert_eq!(
        motion.update(&CatInput::default(), ms(20)),
        Pose::AgentNeedsAttention,
        "a finished agent does not hide one that is waiting"
    );
    assert_eq!(
        motion.update(&CatInput::default(), ms(12_000)),
        Pose::AgentFinished
    );
    assert_eq!(motion.update(&CatInput::default(), ms(17_000)), Pose::Idle);
    for _ in 0..100 {
        motion.notify(CLAUDE_FINISHED, ms(17_000));
    }
    assert_eq!(
        motion.update(&CatInput::default(), ms(60_000)),
        Pose::AgentFinished
    );
    let mut now = 60_000;
    while motion.update(&CatInput::default(), ms(now)) != Pose::Idle {
        now += 1_000;
    }
    assert!(now < 90_000, "the queue is bounded");
}

#[test]
fn clicking_the_cat_acknowledges_its_event() {
    let mut motion = Motion::default();
    motion.notify(CODEX_WAITS, ms(0));
    motion.update(&pressing(at(0.47, 0.33)), ms(100));
    assert_eq!(motion.update(&at(0.47, 0.33), ms(150)), Pose::Clicked);
    assert!(motion.event(ms(150)).is_none());
}

#[test]
fn dragging_holding_and_clicking_elsewhere_are_not_clicks() {
    let released = |down: CatInput, up: CatInput, held: u64| {
        let mut motion = Motion::default();
        motion.update(&down, ms(0));
        motion.update(&up, ms(held))
    };
    let on_cat = at(0.47, 0.33);
    assert_eq!(released(pressing(on_cat), on_cat, 80), Pose::Clicked);
    assert_eq!(released(pressing(on_cat), on_cat, 900), Pose::Idle);
    assert_eq!(
        released(pressing(at(0.02, 0.02)), at(0.02, 0.02), 80),
        Pose::Idle,
        "the empty corner is not the cat"
    );
    // A window drag keeps the pointer at one place in the window.
    let shifted = |distance: f64| {
        let mut input = on_cat;
        if let Some(pointer) = &mut input.signals.pointer {
            pointer.screen[0] += distance;
        }
        input
    };
    assert_eq!(released(pressing(on_cat), shifted(40.0), 80), Pose::Idle);
    assert_eq!(
        released(pressing(on_cat), shifted(7.0), 34),
        Pose::Clicked,
        "the press may still carry the previous frame's pointer"
    );
    let mut through = on_cat;
    if let Some(pointer) = &mut through.signals.pointer {
        pointer.reachable = false;
    }
    assert_eq!(
        released(pressing(through), through, 80),
        Pose::Idle,
        "a click that passes through belongs to what is beneath"
    );
}

#[test]
fn petting_needs_strokes_and_stops_with_the_hand() {
    let mut crossing = Motion::default();
    for step in 0..30 {
        let pose = crossing.update(&at(step as f32 / 30.0, 0.33), ms(step * 16));
        assert_ne!(pose, Pose::Petted, "passing over the head is not petting");
    }
    let mut motion = Motion::default();
    assert_eq!(rub(&mut motion, 0), Pose::Petted);
    let still = at(0.47, 0.33);
    motion.update(&still, ms(1_000));
    assert_eq!(motion.update(&still, ms(2_300)), Pose::Idle);
}

#[test]
fn every_cat_loads_and_every_frame_keeps_its_drawables() {
    for id in CATS {
        let mut cat = preset(id);
        let resources = cat.render_resources();
        let vertices = |snapshot: &RenderSnapshot| {
            snapshot
                .drawables
                .iter()
                .map(|drawable| drawable.vertices.len())
                .collect::<Vec<_>>()
        };
        let expected = vertices(&cat.frame(&CatInput::default(), Duration::ZERO));
        let mut seen = std::collections::BTreeSet::new();
        for step in 0..7_000_u64 {
            if step == 250 {
                cat.notify(CODEX_WAITS, ms(4_000));
                cat.notify(
                    AgentEvent {
                        project: ProjectName::new("peekapaw"),
                        ..CLAUDE_FINISHED
                    },
                    ms(4_000),
                );
            }
            let input = match step {
                0..200 => rubbing(step),
                1_400..1_450 => secure(),
                1_450..1_500 => dragged(step as i32),
                1_600..1_800 => near(step),
                1_900..2_100 => far(step),
                6_900.. => typing(),
                _ => CatInput::default(),
            };
            let snapshot = cat.frame(&input, ms(step * 16));
            validate_render_snapshot(&resources, &snapshot).expect("valid snapshot");
            assert_eq!(vertices(&snapshot), expected);
            seen.insert(cat.pose());
        }
        assert!(seen.len() >= 9, "{id} only did {seen:?}");
    }
}

fn rubbing(step: u64) -> CatInput {
    at(0.47 + 0.1 * (step as f32 * 0.4).sin(), 0.33)
}

#[test]
fn a_tap_moves_the_paw_that_types() {
    let paws = |snapshot: &RenderSnapshot, cat: &LayeredCat| {
        let [left, top, ..] = cat.parts["paw"].atlas;
        let uv = [left / cat.texture_size[0], 1.0 - top / cat.texture_size[1]];
        snapshot
            .drawables
            .iter()
            .filter(|drawable| drawable.visible && drawable.vertices[0].uv == uv)
            .map(|drawable| drawable.vertices[0].position[1])
            .collect::<Vec<_>>()
    };
    let mut cat = preset("grey");
    let frame = cat.frame(&CatInput::default(), ms(1_000));
    let resting = paws(&frame, &cat);
    cat.frame(&typing(), ms(1_016));
    let frame = cat.frame(&typing(), ms(1_032));
    let typed = paws(&frame, &cat);
    assert_eq!([resting.len(), typed.len()], [2, 2]);
    assert!((resting[0] - typed[0]).abs() > 0.01);
    assert!((resting[1] - typed[1]).abs() < 0.002);
}

/// The first press, still held.
fn typing() -> CatInput {
    typed([1, 0], [true, false])
}

/// Presses so far of the left and the right paw, and which of them is held.
fn typed(presses: [u64; 2], held: [bool; 2]) -> CatInput {
    let paws = [0, 1].map(|index| PawInput {
        presses: presses[index],
        held: held[index],
    });
    CatInput {
        paws,
        ..CatInput::default()
    }
}

/// A pointer hurrying about beside the cat, within reach of a paw.
fn near(step: u64) -> CatInput {
    at(0.75 + 0.05 * (step as f32 * 0.5).sin(), 0.4)
}

/// A pointer at work far away from the cat.
fn far(step: u64) -> CatInput {
    at(-1.5 + 0.3 * (step as f32 * 0.1).sin(), 0.6)
}

/// A window that has come this far with the hand that holds it.
fn dragged(distance: i32) -> CatInput {
    let mut input = pressing(at(0.47, 0.33));
    if let Some(pointer) = &mut input.signals.pointer {
        pointer.window_origin[0] += distance;
        pointer.screen[0] += f64::from(distance);
    }
    input
}

/// Run a motion from `from` for `frames` and return every pose it took.
fn run(motion: &mut Motion, from: u64, frames: u64, input: impl Fn(u64) -> CatInput) -> Vec<Pose> {
    (0..frames)
        .map(|step| motion.update(&input(step), ms(from + step * 16)))
        .collect()
}

/// A motion that fell asleep, and the time.
fn asleep(offset: u64) -> (Motion, u64) {
    let mut motion = Motion::default();
    motion.update(&CatInput::default(), ms(offset));
    let now = offset + SLEEP_AFTER.as_millis() as u64;
    assert_eq!(
        motion.update(&CatInput::default(), ms(now - 1)),
        Pose::Idle,
        "not a moment too early"
    );
    assert_eq!(motion.update(&CatInput::default(), ms(now)), Pose::Yawning);
    let now = now + motion::YAWN_DURATION.as_millis() as u64;
    let pose = motion.update(&CatInput::default(), ms(now));
    assert!(matches!(pose, Pose::SleepingUpright | Pose::SleepingLoaf));
    (motion, now)
}

#[test]
fn a_quiet_cat_sleeps_in_both_ways_and_stays_in_one() {
    let mut ways = std::collections::BTreeSet::new();
    for offset in 0..32 {
        let (mut motion, now) = asleep(offset);
        let poses = run(&mut motion, now, 600, |_| CatInput::default());
        assert!(poses.iter().all(|pose| *pose == poses[0]));
        ways.insert(poses[0]);
    }
    assert_eq!(ways.len(), 2);
}

#[test]
fn any_input_or_event_wakes_the_cat() {
    let other = CatInput {
        other_input: true,
        ..CatInput::default()
    };
    for input in [typing(), pressing(CatInput::default()), other] {
        let (mut motion, now) = asleep(0);
        assert_eq!(motion.update(&input, ms(now + 16)), Pose::Idle);
        assert!(motion.wake_age(ms(now + 16)).is_some());
    }
    let mut motion = Motion::default();
    let still = far(0);
    motion.update(&still, ms(0));
    assert_ne!(motion.update(&still, ms(63_000)), Pose::Idle);
    assert_eq!(motion.update(&far(5), ms(63_016)), Pose::Idle);

    let (mut motion, now) = asleep(0);
    motion.notify(CODEX_WAITS, ms(now + 16));
    assert_eq!(
        motion.update(&CatInput::default(), ms(now + 16)),
        Pose::AgentNeedsAttention
    );
}

#[test]
fn the_head_shakes_once_per_waking() {
    let (mut motion, now) = asleep(0);
    // More input during and after the shake does not start another one.
    let shaking: Vec<bool> = (1..300)
        .map(|step| {
            let at = ms(now + step * 16);
            motion.update(&typing(), at);
            motion.wake_age(at).is_some()
        })
        .collect();
    let frames = shaking.iter().filter(|shaking| **shaking).count();
    assert_eq!(
        frames,
        motion::WAKE_DURATION.as_millis().div_ceil(16) as usize
    );
    assert!(!shaking[frames..].contains(&true));

    // Coming back to a cat that is awake is no waking.
    let mut awake = Motion::default();
    run(&mut awake, 0, 100, far);
    assert!(awake.wake_age(ms(1_600)).is_none());
}

#[test]
fn whatever_matters_interrupts_the_shake() {
    type Interrupt = fn(&mut Motion, u64) -> Pose;
    let cases: [(Pose, Interrupt); 5] = [
        (Pose::CoveringEyes, |motion, now| {
            motion.update(&secure(), ms(now))
        }),
        (Pose::AgentFinished, |motion, now| {
            motion.notify(CLAUDE_FINISHED, ms(now));
            motion.update(&CatInput::default(), ms(now))
        }),
        (Pose::Lifted, |motion, now| {
            motion.update(&dragged(0), ms(now));
            motion.update(&dragged(20), ms(now + 16))
        }),
        (Pose::Clicked, |motion, now| {
            motion.update(&pressing(at(0.47, 0.33)), ms(now));
            motion.update(&at(0.47, 0.33), ms(now + 60))
        }),
        (Pose::Petted, |motion, now| {
            (0..60)
                .map(|step| motion.update(&rubbing(step), ms(now + step * 16)))
                .find(|pose| *pose != Pose::Idle)
                .expect("a reaction")
        }),
    ];
    for (pose, interrupt) in cases {
        let (mut motion, now) = asleep(0);
        motion.update(&typing(), ms(now + 16));
        assert!(motion.wake_age(ms(now + 16)).is_some());
        assert_eq!(interrupt(&mut motion, now + 32), pose);
        assert!(motion.wake_age(ms(now + 32)).is_none(), "{pose:?}");
    }
}

#[test]
fn a_cat_woken_by_typing_types_at_once() {
    let mut cat = preset("grey");
    cat.frame(&CatInput::default(), ms(0));
    cat.frame(&CatInput::default(), ms(63_000));
    assert_ne!(cat.pose(), Pose::Idle);
    cat.frame(&typing(), ms(63_016));
    assert!(cat.motion.wake_age(ms(63_016)).is_some());
    cat.frame(&typing(), ms(63_064));
    assert!(cat.rig.taps()[0] > 0.8);
    assert!(cat.motion.wake_age(ms(63_064)).is_some());
}

#[test]
fn batting_comes_in_bouts_with_a_rest_between() {
    let mut motion = Motion::default();
    let mut bouts: Vec<(Pose, u64)> = Vec::new();
    for pose in run(&mut motion, 0, 1_500, near) {
        match bouts.last_mut() {
            Some((last, frames)) if *last == pose => *frames += 1,
            _ => bouts.push((pose, 1)),
        }
    }
    let whole = &bouts[1..bouts.len() - 1];
    assert!(whole.len() >= 4, "{bouts:?}");
    for (pose, frames) in whole {
        let range = match pose {
            Pose::Batting => 880..=1_430,
            _ => 2_150..=5_800,
        };
        assert!(
            range.contains(&(frames * 16)),
            "{pose:?} for {frames} frames"
        );
    }
}

#[test]
fn nobody_bats_at_the_wrong_moment() {
    let unreachable = |step| {
        let mut input = near(step);
        if let Some(pointer) = &mut input.signals.pointer {
            pointer.reachable = false;
        }
        input
    };
    let ignored = |step| CatInput {
        gaze: None,
        ..near(step)
    };
    let typed = |step| CatInput {
        paws: typing().paws,
        ..near(step)
    };
    let slow = |step: u64| at(0.7 + step as f32 * 0.0001, 0.4);
    let on_ear = |step: u64| at(0.57 + 0.03 * (step as f32 * 0.9).sin(), 0.19);
    let cases: [(&str, &dyn Fn(u64) -> CatInput); 7] = [
        ("click-through", &unreachable),
        ("ignoring the pointer", &ignored),
        ("typing", &typed),
        ("button down", &|step| pressing(near(step))),
        ("an idle pointer", &slow),
        ("over the head", &rubbing),
        ("over an ear", &on_ear),
    ];
    for (name, input) in cases {
        let mut motion = Motion::default();
        let poses = run(&mut motion, 0, 400, input);
        assert!(!poses.contains(&Pose::Batting), "{name}");
    }
    // A key cuts a bout short instead of waiting for its end.
    let mut motion = Motion::default();
    let poses = run(&mut motion, 0, 40, near);
    assert_eq!(poses.last(), Some(&Pose::Batting));
    assert_eq!(motion.update(&typed(41), ms(41 * 16)), Pose::Idle);
}

#[test]
fn a_dragged_window_lifts_the_cat_and_is_no_click() {
    let mut motion = Motion::default();
    motion.update(&dragged(0), ms(0));
    assert_eq!(motion.update(&dragged(1), ms(16)), Pose::Idle);
    assert_eq!(motion.update(&dragged(8), ms(32)), Pose::Lifted);
    motion.notify(CODEX_WAITS, ms(48));
    assert_eq!(motion.update(&dragged(30), ms(48)), Pose::Lifted);
    assert!(motion.event(ms(48)).is_some(), "the bubble still shows");
    // Back where it started, quickly: a click by time and distance alone.
    assert_eq!(motion.update(&dragged(0), ms(64)), Pose::Lifted);
    assert_eq!(
        motion.update(&at(0.47, 0.33), ms(80)),
        Pose::AgentNeedsAttention
    );
    assert!(motion.event(ms(80)).is_some(), "and was not acknowledged");
}

#[test]
fn the_paw_stays_on_the_mouse_without_flicker() {
    let mut motion = Motion::default();
    let poses = run(&mut motion, 0, 600, far);
    let start = poses
        .iter()
        .position(|pose| *pose == Pose::HoldingMouse)
        .expect("a busy pointer far away");
    assert!(
        poses[start..]
            .iter()
            .all(|pose| *pose == Pose::HoldingMouse)
    );

    // Around the border the paw keeps whatever it was doing.
    let mut motion = Motion::default();
    let poses = run(&mut motion, 0, 600, |step| {
        at(-0.1 + 0.05 * (step as f32 * 0.7).sin(), 0.6)
    });
    let changes = poses.windows(2).filter(|pair| pair[0] != pair[1]).count();
    assert!(changes <= 1, "{changes} changes");

    let mut motion = Motion::default();
    run(&mut motion, 0, 100, far);
    let both = CatInput {
        paws: typing().paws,
        ..far(101)
    };
    assert_eq!(motion.update(&both, ms(1_616)), Pose::Idle);
    let pause = run(&mut motion, 1_632, 60, |step| far(step + 102));
    assert!(pause.iter().all(|pose| *pose == Pose::Idle));
}

#[test]
fn a_mirrored_cat_keeps_its_writing_readable() {
    let mut cat = preset("grey");
    cat.notify(CLAUDE_FINISHED, ms(0));
    let uv = |snapshot: &RenderSnapshot| {
        let notice = snapshot.notice.as_ref().expect("a notice");
        let side = &notice.sides[usize::from(notice.prefers_left)];
        let label = side
            .drawables
            .iter()
            .rfind(|drawable| drawable.visible)
            .expect("the label is the last visible part");
        [label.vertices[0].uv[0], label.vertices[1].uv[0]]
    };
    cat.frame(&CatInput::default(), ms(0));
    let normal = uv(&cat.frame(&CatInput::default(), ms(400)));
    let mirrored = uv(&cat.frame(
        &CatInput {
            mirror: true,
            ..CatInput::default()
        },
        ms(416),
    ));
    assert_eq!(normal, [mirrored[1], mirrored[0]]);
}

#[test]
fn every_event_brings_its_own_project() {
    let named = |project: &str| AgentEvent {
        project: ProjectName::new(project),
        ..CLAUDE_FINISHED
    };
    let mut cat = preset("grey");
    cat.notify(named("first"), ms(0));
    cat.notify(named("둘째"), ms(100));
    cat.notify(CLAUDE_FINISHED, ms(200));
    let mut texts = Vec::new();
    for step in 0..1_500 {
        let snapshot = cat.frame(&CatInput::default(), ms(step * 16));
        let text = snapshot
            .notice
            .map(|notice| notice.sides[0].labels[0].text.to_string());
        if texts.last() != Some(&text) {
            texts.push(text);
        }
    }
    let name = |text: &str| Some(text.to_owned());
    // Without a project the agent stands for itself.
    let expected = [name("first"), name("둘째"), name("Claude"), None];
    assert_eq!(texts, expected);
}

/// The notice's canvas has room for it at every moment, on either side, and its tail
/// points at the cat.
#[test]
fn a_notice_is_never_cut_off() {
    let kinds = [
        Some(AgentEventKind::Finished),
        Some(AgentEventKind::NeedsAttention),
        None,
    ];
    let cases = DESIGNS.into_iter().flat_map(|design| {
        let sides = [false, true];
        kinds.map(|kind| sides.map(|mirror| (design, kind, mirror)))
    });
    for (notice_design, kind, mirror) in cases.flatten() {
        let mut cat = preset("grey");
        if let Some(kind) = kind {
            cat.notify(
                AgentEvent {
                    kind,
                    project: ProjectName::new("peekapaw"),
                    ..CLAUDE_FINISHED
                },
                ms(0),
            );
        } else {
            cat.set_work(jobs(3));
        }
        let input = CatInput {
            mirror,
            settings: CatSettings {
                notice_scale_percent: 150,
                notice_design,
                ..CatSettings::default()
            },
            ..CatInput::default()
        };
        let tails = [0, 16, 100, 200, 300, 2_050, 2_100, 2_200, 2_300].map(|at| {
            let snapshot = cat.frame(&input, ms(at));
            let notice = snapshot.notice.expect("a notice");
            assert_eq!(notice.scale_percent, 150);
            assert_eq!(notice.prefers_left, mirror);
            assert!(notice.anchors[1][0] < notice.anchors[0][0]);
            for side in &notice.sides {
                let bounds = side.bounds;
                for vertex in side.drawables.iter().flat_map(|part| &part.vertices) {
                    let [x, y] = vertex.position;
                    assert!(bounds.min_x <= x && x <= bounds.max_x, "{x} at {at} ms");
                    assert!(bounds.min_y <= y && y <= bounds.max_y, "{y} at {at} ms");
                }
            }
            (notice.tip, notice.anchors)
        });
        assert!(tails.iter().all(|tail| *tail == tails[0]));
    }
}

const DESIGNS: [NoticeDesign; 4] = [
    NoticeDesign::Bubble,
    NoticeDesign::Pill,
    NoticeDesign::Note,
    NoticeDesign::Paws,
];

/// Every design writes the project and what became of it, in the user's language, on
/// its own ground, and one line does not run into the other.
#[test]
fn every_design_says_which_project_and_what_happened() {
    let grounds = ["notice_round", "notice_pill", "notice_note", "notice_card"];
    let mut words = std::collections::BTreeSet::new();
    for (design, ground) in DESIGNS.into_iter().zip(grounds) {
        for event in [CLAUDE_FINISHED, CODEX_WAITS] {
            for locale in ["ko-KR", "en-US"] {
                let mut cat = preset("grey");
                let project = ProjectName::new("peekapaw");
                cat.notify(
                    AgentEvent {
                        project,
                        ..event.clone()
                    },
                    ms(0),
                );
                let mut input = CatInput::default();
                input.settings.notice_design = design;
                input.settings.locale = locale;
                cat.frame(&input, ms(0));
                let notice = cat.frame(&input, ms(900)).notice.expect("a notice");
                let side = &notice.sides[0];
                let texts: Vec<&str> = side.labels.iter().map(|label| &*label.text).collect();
                assert_eq!(texts[0], "peekapaw");
                assert!(!texts[1].is_empty() && !texts[1].contains("coding_agents"));
                words.insert(texts[1].to_owned());

                let shown = |part: &&DrawableSnapshot| part.visible && part.opacity > 0.9;
                let corners = |part: &DrawableSnapshot| {
                    [0, 2].map(|at| part.vertices[at].position.map(|v| v * rig::CANVAS[0]))
                };
                let [left, top, ..] = cat.parts[ground].atlas;
                let uv = [left / cat.texture_size[0], 1.0 - top / cat.texture_size[1]];
                let mut parts = side.drawables.iter().filter(shown);
                let ground = parts
                    .find(|part| part.vertices[0].uv == uv)
                    .map(corners)
                    .expect("its ground");
                let lines: Vec<_> = (0..side.labels.len())
                    .filter_map(|index| {
                        let id = TextureId::label(index);
                        side.drawables
                            .iter()
                            .filter(shown)
                            .find(|part| part.texture_id == id)
                    })
                    .map(corners)
                    .collect();
                assert_eq!(
                    lines.len(),
                    texts.iter().filter(|text| !text.is_empty()).count()
                );
                for (index, [from, to]) in lines.iter().enumerate() {
                    assert!(from[0] > ground[0][0] && to[0] < ground[1][0], "{design:?}");
                    assert!(from[1] < ground[0][1] && to[1] > ground[1][1], "{design:?}");
                    for [next, end] in &lines[index + 1..] {
                        let apart = to[0] <= next[0] + 1.0 || to[1] >= next[1] - 14.0;
                        assert!(apart, "{design:?}: {to:?} {next:?} {end:?}");
                    }
                }
            }
        }
    }
    assert_eq!(words.len(), 12, "{words:?}");
}

/// How visible the desk mouse is.
fn desk_mouse(cat: &LayeredCat, snapshot: &RenderSnapshot) -> f32 {
    let [left, top, ..] = cat.parts["mouse"].atlas;
    let uv = [left / cat.texture_size[0], 1.0 - top / cat.texture_size[1]];
    let mouse = |part: &&DrawableSnapshot| part.vertices[0].uv == uv;
    let part = snapshot.drawables.iter().find(mouse).expect("mouse");
    if part.visible { part.opacity } else { 0.0 }
}

fn without_desk_mouse(mut input: CatInput) -> CatInput {
    input.settings.desk_mouse = false;
    input
}

#[test]
fn without_a_desk_mouse_no_pose_shows_or_holds_one() {
    let mut cat = preset("grey");
    let mut seen = std::collections::BTreeSet::new();
    for step in 0..14_000_u64 {
        if step == 250 {
            cat.notify(CODEX_WAITS, ms(4_000));
        }
        let mut input = match step {
            0..200 => rubbing(step),
            1_400..1_450 => secure(),
            1_450..1_500 => dragged(step as i32),
            1_600..1_800 => near(step),
            1_900..2_100 => far(step),
            6_800..6_900 => typing(),
            // Clicks until it sulks.
            6_900..7_100 if step % 16 < 8 => pressing(at(0.47, 0.5)),
            6_900..7_100 => at(0.47, 0.5),
            _ => CatInput::default(),
        };
        if (1_950..2_000).contains(&step) {
            input.mouse_left_down = true;
        }
        let snapshot = cat.frame(&without_desk_mouse(input), ms(step * 16));
        assert_eq!(desk_mouse(&cat, &snapshot), 0.0, "{:?}", cat.pose());
        seen.insert(cat.pose());
    }
    assert!(!seen.contains(&Pose::HoldingMouse));
    for pose in [
        Pose::Batting,
        Pose::CoveringEyes,
        Pose::Lifted,
        Pose::Sulking,
    ] {
        assert!(seen.contains(&pose), "{pose:?} is missing from {seen:?}");
    }
    let asleep = [Pose::SleepingUpright, Pose::SleepingLoaf];
    assert!(asleep.iter().any(|pose| seen.contains(pose)), "{seen:?}");
}

#[test]
fn the_desk_mouse_goes_smoothly_even_from_under_the_paw() {
    let mut cat = preset("grey");
    for step in 0..100 {
        cat.frame(&far(step), ms(step * 16));
    }
    assert_eq!(cat.pose(), Pose::HoldingMouse);
    let held = cat.frame(&far(100), ms(1_600));
    assert_eq!(desk_mouse(&cat, &held), 1.0);

    let off = |step| without_desk_mouse(far(step));
    assert!(cat.is_due(&off(102), ms(1_632)));
    let mut before = cat.frame(&off(101), ms(1_616));
    assert_ne!(cat.pose(), Pose::HoldingMouse);
    let mut shown = desk_mouse(&cat, &before);
    assert!(shown > 0.5, "it fades");
    for step in 102..200 {
        let next = cat.frame(&off(step), ms(step * 16));
        let now = desk_mouse(&cat, &next);
        assert!(now <= shown);
        shown = now;
        for (a, b) in before.drawables.iter().zip(&next.drawables) {
            if !a.visible || !b.visible {
                continue;
            }
            for (a, b) in a.vertices.iter().zip(&b.vertices) {
                let moved = (a.position[0] - b.position[0]).hypot(a.position[1] - b.position[1]);
                assert!(moved * rig::CANVAS[0] < 60.0, "a jump of {moved}");
            }
        }
        before = next;
    }
    assert!(shown < 0.01, "{shown}");
    // It comes back as well, and only the mouse differs from a cat without one.
    let mut on = preset("grey");
    let mut none = preset("grey");
    for step in 0..60 {
        let with = on.frame(&typing(), ms(step * 16));
        let without = none.frame(&without_desk_mouse(typing()), ms(step * 16));
        let differing = with.drawables.iter().zip(&without.drawables);
        assert_eq!(differing.filter(|(a, b)| a != b).count(), 1);
    }
    for step in 200..300 {
        cat.frame(&CatInput::default(), ms(step * 16));
    }
    let back = cat.frame(&CatInput::default(), ms(4_800));
    assert!(desk_mouse(&cat, &back) > 0.99);
}

#[test]
fn damaged_layer_lists_are_refused() {
    let list = |version: u32, parts: &str| {
        let shape = r#"{"head":[1,1],"body":1,"eye":1,"pupil":[1,1],"ear":1,"dilate":[1,1],"travel":[1,1],"drop":0,"glint":[1,1,1],"lid":false}"#;
        format!(r#"{{"version":{version},"canvas":[640,620],"shape":{shape},"parts":{parts}}}"#)
    };
    let error = |bytes: &str| {
        parse_layers(bytes.as_bytes(), [2048.0, 1024.0])
            .expect_err("refused")
            .to_string()
    };
    assert!(error("not json").contains("invalid"));
    assert!(error(&list(2, "{}")).contains("another version"));
    assert!(error(&list(1, "{}")).contains("has no"));
    let outside = r#"{"tail":{"rect":[0,0,1,1],"atlas":[0,0,9999,1]}}"#;
    assert!(error(&list(1, outside)).contains("out of bounds"));
}

#[test]
fn washing_is_rare_quiet_and_stops_for_anything() {
    let mut motion = Motion::default();
    let mut washes = Vec::new();
    let mut last = Pose::Idle;
    // An hour in which a key is pressed every forty seconds.
    for step in 0..36_000_u64 {
        let input = if step % 400 == 0 {
            typing()
        } else {
            CatInput::default()
        };
        let pose = motion.update(&input, ms(step * 100));
        if pose == Pose::Grooming && last != Pose::Grooming {
            assert!(step % 400 >= 100, "only after a quiet spell");
            washes.push(step * 100);
        }
        last = pose;
    }
    assert!((7..=20).contains(&washes.len()), "{washes:?}");
    assert!(washes.windows(2).all(|pair| pair[1] - pair[0] >= 180_000));

    let interruptions: [(CatInput, Pose); 3] = [
        (typing(), Pose::Idle),
        (secure(), Pose::CoveringEyes),
        (pressing(at(0.02, 0.02)), Pose::Idle),
    ];
    for (input, expected) in interruptions {
        let (mut motion, now) = washing();
        assert_eq!(motion.update(&input, ms(now + 16)), expected);
        assert_ne!(
            motion.update(&CatInput::default(), ms(now + 1_300)),
            Pose::Grooming
        );
    }
    let (mut motion, now) = washing();
    motion.notify(CLAUDE_FINISHED, ms(now));
    let pose = motion.update(&CatInput::default(), ms(now + 16));
    assert_eq!(pose, Pose::AgentFinished);
}

/// A motion that is washing itself, and the time.
fn washing() -> (Motion, u64) {
    let mut motion = Motion::default();
    let mut now = 0;
    loop {
        let input = if now % 40_000 == 0 {
            typing()
        } else {
            CatInput::default()
        };
        if motion.update(&input, ms(now)) == Pose::Grooming {
            return (motion, now);
        }
        now += 100;
    }
}

#[test]
fn a_yawn_leads_to_sleep_unless_something_happens() {
    let mut motion = Motion::default();
    motion.update(&CatInput::default(), ms(0));
    let now = SLEEP_AFTER.as_millis() as u64;
    assert_eq!(motion.update(&CatInput::default(), ms(now)), Pose::Yawning);
    let pose = motion.update(&typing(), ms(now + 500));
    assert_eq!(pose, Pose::Idle);
    assert!(
        motion.wake_age(ms(now + 500)).is_none(),
        "it was not asleep yet"
    );
}

#[test]
fn only_long_petting_makes_it_knead() {
    let mut motion = Motion::default();
    run(&mut motion, 0, 120, rubbing);
    assert!(!motion.kneading(ms(1_920)));
    run(&mut motion, 1_920, 180, |step| rubbing(step + 120));
    assert!(motion.kneading(ms(4_800)));
    motion.update(&secure(), ms(4_816));
    assert!(!motion.kneading(ms(4_816)));
}

#[test]
fn a_resting_pointer_gets_one_slow_blink() {
    let mut motion = Motion::default();
    motion.update(&at(0.3, 0.3), ms(0));
    let near = at(0.8, 0.3);
    let blinks = (1..2_000)
        .map(|step| {
            motion.update(&near, ms(step * 16));
            motion.slow_blink(ms(step * 16))
        })
        .collect::<Vec<_>>();
    assert!(blinks[..180].iter().all(|shut| *shut == 0.0));
    let starts = blinks
        .windows(2)
        .filter(|pair| pair[0] == 0.0 && pair[1] > 0.0)
        .count();
    assert_eq!(starts, 1);
}

#[test]
fn ears_twitch_now_and_then_and_less_in_sleep() {
    let count = |asleep: bool| {
        let twitching = (0..36_000_u64)
            .map(|step| motion::twitch(ms(step * 100), asleep).is_some())
            .collect::<Vec<_>>();
        twitching
            .windows(2)
            .filter(|pair| !pair[0] && pair[1])
            .count()
    };
    let (awake, asleep) = (count(false), count(true));
    // Four hundred slots in an hour.
    assert!((220..340).contains(&awake), "{awake}");
    assert!((50..150).contains(&asleep), "{asleep}");
}

/// Frames of 16 ms from one second on, and how far down each paw is after each.
fn paws_during(cat: &mut LayeredCat, inputs: &[CatInput]) -> Vec<[f32; 2]> {
    cat.frame(&CatInput::default(), ms(984));
    inputs
        .iter()
        .zip(0_u64..)
        .map(|(input, step)| {
            cat.frame(input, ms(1_000 + step * 16));
            cat.rig.taps()
        })
        .collect()
}

#[test]
fn fast_typing_reads_as_separate_alternating_taps() {
    // Twelve and a half presses a second, each held for 48 ms.
    let inputs: Vec<_> = (0..100_u64)
        .map(|step| {
            let (press, held) = (step / 5, step % 5 < 3);
            let left = press % 2 == 0;
            typed(
                [press / 2 + 1, press.div_ceil(2)],
                [held && left, held && !left],
            )
        })
        .collect();
    let taps = paws_during(&mut preset("grey"), &inputs);
    for (press, frames) in taps.chunks(5).enumerate().skip(2) {
        let paw = press % 2;
        assert!(frames[2][paw] > 0.85, "press {press} lands: {frames:?}");
        assert!(frames[2][1 - paw] < 0.4, "the other is up: {frames:?}");
    }
}

#[test]
fn a_press_shorter_than_a_frame_still_taps() {
    let inputs = [typed([1, 0], [false; 2]); 40];
    let taps = paws_during(&mut preset("grey"), &inputs);
    assert!(taps.iter().any(|paws| paws[0] > 0.8));
    assert!(taps[39][0] < 0.01);
}

#[test]
fn held_paws_stay_down_retap_and_come_up_together() {
    let mut inputs = vec![typed([1, 0], [true, false]); 20];
    inputs.extend([typed([1, 1], [true, true]); 20]);
    inputs.extend([typed([2, 1], [true, true]); 20]);
    inputs.extend([typed([2, 1], [false; 2]); 40]);
    let taps = paws_during(&mut preset("grey"), &inputs);
    assert!(taps[19][0] > 0.95, "a held key keeps its paw down");
    assert!(taps[39].iter().all(|tap| *tap > 0.95));
    assert!(taps[40][0] < 0.8, "a third press lifts and taps again");
    assert!(taps[59].iter().all(|tap| *tap > 0.95));
    assert!(taps[99].iter().all(|tap| *tap < 0.01));
}

#[test]
fn a_cat_that_appears_while_keys_were_typed_does_not_tap() {
    let mut cat = preset("grey");
    for step in 0..10 {
        cat.frame(&typed([500, 499], [false; 2]), ms(step * 16));
        assert_eq!(cat.rig.taps(), [0.0; 2]);
    }
}

#[test]
fn a_reaching_leg_stays_short_and_bent_in_every_direction() {
    for side in [-1.0, 1.0] {
        let from = motion::shoulder(side);
        for step in 0..360 {
            let (sin, cos) = (step as f32).to_radians().sin_cos();
            for distance in [20.0, 80.0, 138.0, 225.0, 600.0] {
                let target = [from[0] + cos * distance, from[1] + sin * distance];
                let leg = rig::foreleg(from, target, side);
                let [x, y] = [leg[3][0] - from[0], leg[3][1] - from[1]];
                assert!(x.hypot(y) <= 138.1);
                // How far the curve's middle is from a straight line.
                let middle = [0, 1].map(|axis| {
                    (leg[0][axis] + 3.0 * leg[1][axis] + 3.0 * leg[2][axis] + leg[3][axis]) / 8.0
                        - from[axis]
                });
                assert!((middle[0] * sin - middle[1] * cos).abs() > 10.0);
            }
        }
    }
}

#[test]
fn a_click_shorter_than_a_frame_counts() {
    let after = |point: CatInput| {
        let mut motion = Motion::default();
        let press = |presses| CatInput {
            mouse_left_presses: presses,
            ..point
        };
        assert_ne!(motion.update(&press(7), ms(0)), Pose::Clicked, "old news");
        motion.update(&press(8), ms(16))
    };
    assert_eq!(after(at(0.47, 0.33)), Pose::Clicked);
    assert_eq!(after(at(0.02, 0.02)), Pose::Idle);
}

#[test]
fn a_resting_cat_needs_few_frames_but_reacts_at_once() {
    let mut cat = preset("grey");
    let drawn = |cat: &mut LayeredCat, from: u64, input: &CatInput| {
        (from..from + 3000)
            .step_by(16)
            .filter(|now| {
                cat.is_due(input, ms(*now)) && {
                    cat.frame(input, ms(*now));
                    true
                }
            })
            .count()
    };
    let idle = CatInput::default();
    drawn(&mut cat, 10_000, &idle);
    let resting = drawn(&mut cat, 13_100, &idle);
    assert!((25..60).contains(&resting), "{resting} of 188 frames");
    cat.frame(&idle, ms(16_200));
    cat.frame(&idle, ms(16_216));
    assert!(!cat.is_due(&idle, ms(16_217)));
    assert!(cat.is_due(&typed([1, 0], [true, false]), ms(16_217)));
    // A pointer move can wait for a moment, a press cannot.
    assert!(!cat.is_due(&at(0.9, 0.9), ms(16_220)));
    assert!(cat.is_due(&at(0.9, 0.9), ms(16_280)));
    cat.notify(CLAUDE_FINISHED, ms(16_217));
    assert!(cat.is_due(&idle, ms(16_217)));
    let cheering = drawn(&mut cat, 16_217, &idle);
    assert!((40..60).contains(&cheering), "{cheering} frames in 3 s");
}

#[test]
fn the_user_decides_about_batting_and_sleep() {
    let run = |settings: CatSettings, seconds: u64| {
        let mut motion = motion::Motion::default();
        let mut poses = std::collections::BTreeSet::new();
        for step in 0..seconds * 20 {
            // The pointer plays near the cat for ten seconds, then rests.
            let mut input = near(step.min(200));
            input.settings = settings;
            let pose = motion.update(&input, Duration::from_millis(step * 50));
            poses.insert(format!("{pose:?}"));
        }
        poses
    };
    let default = run(CatSettings::default(), 80);
    assert!(default.contains("Batting") && default.contains("Yawning"));
    let still = CatSettings {
        batting: false,
        sleep_after: None,
        ..CatSettings::default()
    };
    let still = run(still, 600);
    assert!(!still.contains("Batting") && !still.contains("Yawning"));
    let later = CatSettings {
        batting: true,
        sleep_after: Some(Duration::from_secs(300)),
        ..CatSettings::default()
    };
    assert!(!run(later, 290).contains("Yawning"));
    assert!(run(later, 320).contains("Yawning"));
}

/// Press and release `count` times from `from`, and return the pose and the time after.
fn click(motion: &mut Motion, count: u64, from: u64) -> (Pose, u64) {
    let (mut pose, mut now) = (Pose::Idle, from);
    for _ in 0..count {
        motion.update(&pressing(at(0.47, 0.5)), ms(now));
        pose = motion.update(&at(0.47, 0.5), ms(now + 60));
        now += 200;
    }
    (pose, now)
}

#[test]
fn clicking_on_and_on_makes_it_cross_and_then_sulk() {
    let mut motion = Motion::default();
    assert_eq!(click(&mut motion, 4, 0).0, Pose::Clicked);
    let (pose, now) = click(&mut motion, 1, 800);
    assert_eq!(pose, Pose::Angry);
    assert_eq!(click(&mut motion, 2, now).0, Pose::Angry);
    let (pose, now) = click(&mut motion, 1, now + 400);
    assert_eq!(pose, Pose::Sulking);
    // Calls it off by itself, and starts counting afresh.
    let still = at(0.47, 0.5);
    assert_eq!(motion.update(&still, ms(now + 4_600)), Pose::Sulking);
    assert_eq!(motion.update(&still, ms(now + 5_000)), Pose::Idle);
    assert_eq!(click(&mut motion, 4, now + 6_000).0, Pose::Clicked);

    let mut motion = Motion::default();
    let (_, now) = click(&mut motion, 5, 0);
    assert_eq!(motion.update(&still, ms(now + 2_000)), Pose::Idle);

    // Slow clicks never do, nor does dragging it about.
    let mut motion = Motion::default();
    for step in 0..20 {
        assert_eq!(click(&mut motion, 1, step * 800).0, Pose::Clicked);
    }
    let mut motion = Motion::default();
    for step in 0..12 {
        motion.update(&dragged(0), ms(step * 200));
        motion.update(&dragged(20), ms(step * 200 + 50));
        let pose = motion.update(&at(0.47, 0.33), ms(step * 200 + 100));
        assert_eq!(pose, Pose::Idle);
    }
}

#[test]
fn petting_makes_up_for_it_and_whatever_matters_comes_first() {
    for clicks in [5, 8] {
        let mut motion = Motion::default();
        let (pose, now) = click(&mut motion, clicks, 0);
        assert!(matches!(pose, Pose::Angry | Pose::Sulking));
        let poses = run(&mut motion, now, 60, rubbing);
        assert_eq!(poses.last(), Some(&Pose::Petted));
        assert_eq!(click(&mut motion, 4, now + 1_000).0, Pose::Clicked);

        let mut motion = Motion::default();
        let (_, now) = click(&mut motion, clicks, 0);
        assert_eq!(motion.update(&secure(), ms(now)), Pose::CoveringEyes);
        motion.notify(CODEX_WAITS, ms(now + 16));
        let pose = motion.update(&at(0.47, 0.5), ms(now + 16));
        assert_eq!(pose, Pose::AgentNeedsAttention);
    }
}

#[test]
fn reactions_vary_and_never_come_three_times_in_a_row() {
    let varied = |seen: &[String], kinds: usize| {
        assert!(!seen.windows(3).any(|w| w[0] == w[1] && w[1] == w[2]));
        let kinds_seen: std::collections::BTreeSet<_> = seen.iter().collect();
        assert_eq!(kinds_seen.len(), kinds, "{kinds_seen:?}");
    };
    let mut motion = Motion::default();
    let faces: Vec<_> = (0..60)
        .map(|step| {
            let (pose, _) = click(&mut motion, 1, step * 1_009);
            motion.activity(pose)
        })
        .collect();
    varied(&faces, 3);

    let mut motion = Motion::default();
    let (mut swipes, mut last) = (Vec::new(), Pose::Idle);
    for step in 0..40_000 {
        // In front of the chest, where all of them are possible.
        let input = at(0.62 + 0.04 * (step as f32 * 0.5).sin(), 0.5);
        let pose = motion.update(&input, ms(step * 16));
        if pose == Pose::Batting && last != pose {
            swipes.push(motion.activity(pose));
        }
        last = pose;
    }
    varied(&swipes, 4);
    let count = |name: &str| swipes.iter().filter(|swipe| swipe.ends_with(name)).count();
    let [soft, hard] = [
        count(" Tap") + count("DoubleTap"),
        count("Swat") + count("Catch"),
    ];
    assert!(soft > hard, "{soft} soft, {hard} hard");
}

#[test]
fn a_finger_on_an_ear_folds_that_one() {
    // Where each ear's middle is on the canvas, by the shapes in `build.py`.
    for id in CATS {
        for mirror in [false, true] {
            for side in [-1.0_f32, 1.0] {
                let mut cat = preset(id);
                let [half_width, half_height] = cat.shape.head;
                let point = |x: f32, y: f32| {
                    let x = x / 640.0;
                    CatInput {
                        mirror,
                        ..at(if mirror { 1.0 - x } else { x }, y / 620.0)
                    }
                };
                let ear = point(
                    300.0 + side * half_width * 0.67,
                    208.0 - half_height * 0.75 - cat.shape.ear * 0.35,
                );
                let folds = |cat: &mut LayeredCat, input: CatInput, from: u64| {
                    for step in 0..30 {
                        cat.frame(&input, ms(from + step * 16));
                    }
                    cat.rig.folds()
                };
                let folded = folds(&mut cat, ear, 1_000);
                let index = usize::from(side > 0.0);
                assert!(folded[index] > 0.9, "{id} {side} {mirror}: {folded:?}");
                assert_eq!(folded[1 - index], 0.0, "{id}");
                let brow = point(300.0, 208.0 - half_height * 0.6);
                assert!(folds(&mut cat, brow, 2_000)[index] < 0.05, "springs back");
            }
        }
    }
    // Stroking the head still pets, and a sleeping cat's ears are left alone.
    let mut cat = preset("grey");
    for step in 0..60 {
        cat.frame(&rubbing(step), ms(1_000 + step * 16));
    }
    assert_eq!(cat.pose(), Pose::Petted);
}

/// A cat that has just begun to play, at a moment near `offset`, and the time.
fn playing(id: &str, offset: u64) -> (LayeredCat, u64) {
    let mut cat = preset(id);
    let mut now = offset;
    loop {
        let input = if (now - offset).is_multiple_of(40_000) {
            typing()
        } else {
            CatInput::default()
        };
        // Drawing all the minutes until then would take long.
        if cat.motion.update(&input, ms(now)) == Pose::Playing {
            cat.frame(&input, ms(now));
            return (cat, now);
        }
        now += 100;
    }
}

#[test]
fn play_stays_inside_the_window_and_ends_by_itself() {
    for id in CATS {
        let mut plays = std::collections::BTreeSet::new();
        for offset in 0..24 {
            let (mut cat, start) = playing(id, offset);
            if !plays.insert(cat.activity()) {
                continue;
            }
            let mut now = start;
            // A second longer, for the way back.
            while cat.pose() == Pose::Playing || now < start + 5_000 {
                let snapshot = cat.frame(&CatInput::default(), ms(now));
                for drawable in &snapshot.drawables {
                    let inside = drawable
                        .vertices
                        .iter()
                        .all(|vertex| vertex.position.iter().all(|at| at.abs() <= 1.0));
                    assert!(
                        inside || !drawable.visible,
                        "{id} {} after {} ms",
                        cat.activity(),
                        now - start
                    );
                }
                now += 16;
            }
            assert!(now - start < 15_000);
        }
        assert_eq!(plays.len(), 3, "{plays:?}");
    }
}

#[test]
fn play_is_rare_and_stops_for_anything() {
    let mut motion = Motion::default();
    let (mut starts, mut last) = (Vec::new(), Pose::Idle);
    for step in 0..36_000_u64 {
        let input = if step % 400 == 0 {
            typing()
        } else {
            CatInput::default()
        };
        let pose = motion.update(&input, ms(step * 100));
        if pose == Pose::Playing && last != pose {
            starts.push(step * 100);
        }
        last = pose;
    }
    assert!((5..=24).contains(&starts.len()), "{starts:?}");
    assert!(starts.windows(2).all(|pair| pair[1] - pair[0] >= 150_000));

    let interruptions: [(CatInput, Pose); 4] = [
        (typing(), Pose::Idle),
        (secure(), Pose::CoveringEyes),
        (pressing(at(0.47, 0.8)), Pose::Idle),
        (far(5), Pose::HoldingMouse),
    ];
    for (input, expected) in interruptions {
        let (mut cat, now) = playing("grey", 0);
        // A pointer that merely appears has not moved yet.
        if input == far(5) {
            cat.frame(&far(0), ms(now + 8));
            assert_eq!(cat.pose(), Pose::Playing);
        }
        cat.frame(&input, ms(now + 16));
        assert_eq!(cat.pose(), expected);
        cat.frame(&CatInput::default(), ms(now + 1_300));
        assert_ne!(cat.pose(), Pose::Playing);
    }
    let (mut cat, now) = playing("grey", 0);
    cat.notify(CLAUDE_FINISHED, ms(now));
    cat.frame(&CatInput::default(), ms(now + 16));
    assert_eq!(cat.pose(), Pose::AgentFinished);
}

/// The pointer at a point of the canvas, the way a mirrored cat shows it as well.
fn on_canvas(mirror: bool, [x, y]: [f32; 2]) -> CatInput {
    let x = x / 640.0;
    CatInput {
        mirror,
        ..at(if mirror { 1.0 - x } else { x }, y / 620.0)
    }
}

/// Hold the pointer at one place for `frames`, and return the time after.
fn hold(cat: &mut LayeredCat, input: CatInput, frames: u64, from: u64) -> u64 {
    for step in 0..frames {
        cat.frame(&input, ms(from + step * 16));
    }
    from + frames * 16
}

/// Outside the cat, and too far for a paw.
const ASIDE: [f32; 2] = [600.0, 60.0];

fn whiskers_of(cat: &LayeredCat, side: f32) -> [f32; 2] {
    [300.0 + side * (cat.shape.head[0] * 0.72 + 38.0), 240.0]
}

#[test]
fn whiskers_and_tail_give_way_to_a_finger() {
    for id in CATS {
        for mirror in [false, true] {
            let mut cat = preset(id);
            let start = hold(&mut cat, on_canvas(mirror, ASIDE), 30, 1_000);
            let tail = cat.rig.tail_tip();
            // A little off the thin shapes on purpose.
            let places = [
                whiskers_of(&cat, -1.0),
                whiskers_of(&cat, 1.0),
                [tail[0] + 18.0, tail[1]],
            ];
            for (index, place) in places.into_iter().enumerate() {
                let now = start + index as u64 * 6_000;
                let now = hold(&mut cat, on_canvas(mirror, place), 20, now);
                let given = cat.rig.given_way();
                for (other, out) in given.into_iter().enumerate() {
                    let expected = f32::from(other == index);
                    assert!(
                        (out - expected).abs() < 0.1,
                        "{id} {index}: {given:?} {:?}",
                        cat.pose()
                    );
                }
                assert_ne!(cat.pose(), Pose::Batting, "the touch wins");
                hold(&mut cat, on_canvas(mirror, ASIDE), 160, now);
                assert!(cat.rig.given_way().iter().all(|out| *out < 0.05));
            }
        }
    }
}

/// Touch `part` for a tenth of a second or longer, and let go of it again.
fn poke(motion: &mut Motion, part: motion::Part, frames: u64, from: u64) -> (Pose, u64) {
    let mut now = from;
    let mut pose = Pose::Idle;
    for step in 0..frames + 20 {
        now = from + step * 16;
        motion.touch((step < frames).then_some(part), false, ms(now));
        pose = motion.update(&CatInput::default(), ms(now));
    }
    (pose, now + 16)
}

#[test]
fn touching_on_and_on_annoys_but_a_long_touch_does_not() {
    use motion::Part::{Ear, Tail, Whiskers};
    for part in [Whiskers(1.0), Tail] {
        let mut motion = Motion::default();
        let mut now = 0;
        let mut poses = Vec::new();
        for _ in 0..6 {
            let (pose, next) = poke(&mut motion, part, 10, now);
            poses.push(pose);
            now = next;
        }
        use Pose::{Angry, Idle, Sulking};
        assert_eq!(poses, [Idle, Idle, Idle, Angry, Angry, Sulking]);
        run(&mut motion, now, 400, |_| CatInput::default());
        let pose = motion.update(&CatInput::default(), ms(now + 6_416));
        assert_eq!(pose, Idle, "calms down by itself");
    }
    // One long touch, ears, and touches far apart are all fine.
    let mut motion = Motion::default();
    assert_eq!(poke(&mut motion, Tail, 600, 0).0, Pose::Idle);
    for step in 0..12 {
        let from = 20_000 + step * 500;
        assert_eq!(poke(&mut motion, Ear(1.0), 10, from).0, Pose::Idle);
        let from = 30_000 + step * 2_500;
        assert_eq!(poke(&mut motion, Tail, 10, from).0, Pose::Idle);
    }
    // Nor is a pointer that only crosses, first one side and then the other.
    let mut motion = Motion::default();
    for step in 0..12 {
        let side = if step % 2 == 0 { 1.0 } else { -1.0 };
        let (pose, _) = poke(&mut motion, Whiskers(side), 3, step * 2_000);
        assert_eq!(pose, Pose::Idle);
    }
}

#[test]
fn clicks_and_touches_add_up_to_one_annoyance() {
    use motion::Part::Tail;
    let mut motion = Motion::default();
    let (_, now) = poke(&mut motion, Tail, 10, 0);
    let (pose, now) = poke(&mut motion, Tail, 10, now);
    assert_eq!(pose, Pose::Idle);
    let (pose, now) = click(&mut motion, 2, now);
    assert_eq!(pose, Pose::Clicked);
    let (pose, now) = click(&mut motion, 1, now);
    assert_eq!(
        pose,
        Pose::Angry,
        "half by touches, more than half by clicks"
    );
    // The same petting makes up for either.
    assert_eq!(
        run(&mut motion, now, 60, rubbing).last(),
        Some(&Pose::Petted)
    );
    // While it shows an agent's event nobody counts.
    let mut motion = Motion::default();
    motion.notify(CODEX_WAITS, ms(0));
    let mut now = 0;
    for _ in 0..8 {
        now = poke(&mut motion, Tail, 10, now).1;
    }
    let after = motion.update(&CatInput::default(), ms(13_000));
    assert_eq!(after, Pose::Idle);
}

#[test]
fn a_touched_tail_prolongs_the_sulk_but_not_forever() {
    use motion::Part::Tail;
    let sulk = |touches: u64| {
        let mut motion = Motion::default();
        let (pose, start) = click(&mut motion, 8, 0);
        assert_eq!(pose, Pose::Sulking);
        let mut now = start;
        for _ in 0..touches {
            let (pose, next) = poke(&mut motion, Tail, 10, now);
            if pose != Pose::Sulking {
                break;
            }
            now = next;
        }
        while motion.update(&CatInput::default(), ms(now)) == Pose::Sulking {
            now += 16;
        }
        now - start
    };
    let [left_alone, once, always] = [sulk(0), sulk(1), sulk(100)];
    assert!((4_700..5_100).contains(&left_alone), "{left_alone}");
    assert!((6_200..6_700).contains(&once), "{once}");
    assert!((9_400..10_100).contains(&always), "{always}");
}

#[test]
fn petting_across_the_whiskers_is_petting() {
    for id in CATS {
        let mut cat = preset(id);
        // Strokes from whisker tip to whisker tip, quick and slow.
        for pace in [0.09, 0.2, 0.35] {
            let mut petted = false;
            for step in 0..500_u64 {
                let x = 300.0 + 108.0 * (step as f32 * pace).sin();
                cat.frame(&on_canvas(false, [x, 245.0]), ms(1_000 + step * 16));
                petted |= cat.pose() == Pose::Petted;
                assert!(
                    !matches!(cat.pose(), Pose::Angry | Pose::Sulking),
                    "{id} at {pace}"
                );
            }
            assert!(petted, "{id} at {pace}");
            cat = preset(id);
        }
    }
}

#[test]
fn nobody_is_ticklish_at_the_wrong_moment() {
    let reaches = |cat: &LayeredCat, pose| {
        [whiskers_of(cat, 1.0), cat.rig.tail_tip()]
            .map(|point| cat.rig.touches(&cat.shape, pose, point, None).is_some())
    };
    let mut cat = preset("grey");
    hold(&mut cat, CatInput::default(), 3, 1_000);
    assert_eq!(reaches(&cat, Pose::Idle), [true; 2]);
    assert_eq!(reaches(&cat, Pose::Sulking), [false, true]);
    for pose in [Pose::CoveringEyes, Pose::Lifted, Pose::Batting] {
        assert_eq!(reaches(&cat, pose), [false; 2]);
    }

    // Turned around, the tail is somewhere else and can still be touched there.
    let mut now = 2_000;
    for _ in 0..8 {
        hold(&mut cat, pressing(on_canvas(false, [300.0, 330.0])), 4, now);
        now = hold(&mut cat, on_canvas(false, [300.0, 330.0]), 8, now + 64);
    }
    assert_eq!(cat.pose(), Pose::Sulking);
    now = hold(&mut cat, on_canvas(false, ASIDE), 40, now);
    let tip = cat.rig.tail_tip();
    hold(&mut cat, on_canvas(false, tip), 10, now);
    assert!(cat.rig.given_way()[2] > 0.9);
    assert_eq!(cat.rig.given_way()[..2], [0.0; 2]);
}

fn jobs(count: usize) -> Arc<[Option<ProjectName>]> {
    vec![ProjectName::new("peekapaw"); count].into()
}

/// What is seen of a part, wherever it is drawn.
fn seen<'a>(
    cat: &LayeredCat,
    snapshot: &'a RenderSnapshot,
    part: &str,
) -> Vec<&'a DrawableSnapshot> {
    let [left, top, ..] = cat.parts[part].atlas;
    let uv = [left / cat.texture_size[0], 1.0 - top / cat.texture_size[1]];
    let own = |drawable: &&DrawableSnapshot| {
        drawable.visible && drawable.opacity > 0.05 && drawable.vertices[0].uv == uv
    };
    snapshot.drawables.iter().filter(own).collect()
}

fn working(display: WorkDisplay) -> CatInput {
    let mut input = CatInput::default();
    input.settings.work_display = display;
    input
}

/// Draw every 50 ms for a while, and return the last frame and when it was.
fn watch(cat: &mut LayeredCat, input: &CatInput, from: u64, lasts: u64) -> (RenderSnapshot, u64) {
    let mut last = cat.frame(input, ms(from));
    for step in 1..=lasts / 50 {
        last = cat.frame(input, ms(from + step * 50));
    }
    (last, from + lasts)
}

#[test]
fn every_job_has_a_thing_of_its_own_beside_the_keyboard() {
    let yarns = [
        "yarn",
        "yarn_blue",
        "yarn_gold",
        "yarn_green",
        "yarn_violet",
    ];
    for (display, parts) in [
        (WorkDisplay::Mice, &["mouse_run"][..]),
        (WorkDisplay::Paper, &["paper"]),
        (WorkDisplay::Yarn, &yarns),
        (WorkDisplay::None, &["mouse_run", "paper", "yarn"]),
    ] {
        for mirror in [false, true] {
            let mut cat = preset("calico");
            let input = CatInput {
                mirror,
                ..working(display)
            };
            let mut now = 0;
            for count in [0, 1, 3, 5, 7, 3, 1, 0] {
                cat.set_work(jobs(count));
                let (snapshot, until) = watch(&mut cat, &input, now, 2_000);
                now = until;
                let things: Vec<_> = parts
                    .iter()
                    .flat_map(|part| seen(&cat, &snapshot, part))
                    .collect();
                let expected = if display == WorkDisplay::None {
                    0
                } else {
                    count.min(5)
                };
                assert_eq!(things.len(), expected, "{display:?} {count}");
                let wheel = seen(&cat, &snapshot, "wheel");
                let turns = display == WorkDisplay::Mice && count > 0;
                assert_eq!(wheel.len(), usize::from(turns));
                for part in things.iter().chain(&wheel) {
                    let [a, b, c, _] =
                        [0, 1, 2, 3].map(|at| part.vertices[at].position.map(|v| v * 640.0));
                    // Round things turn, and then only their boxes' corners reach further.
                    let half = (b[0] - a[0]).hypot(b[1] - a[1]) * 0.5;
                    let middle = (a[0] + c[0]) * 0.5;
                    // Between the keyboard and the edge of the window.
                    assert!(
                        middle - half > 166.0,
                        "{display:?} {count}: {middle} {half}"
                    );
                    assert!(
                        middle + half < 320.0,
                        "{display:?} {count}: {middle} {half}"
                    );
                }
            }
        }
    }
}

#[test]
fn work_is_announced_and_then_stands_there_quietly() {
    let mut cat = preset("grey");
    let input = working(WorkDisplay::Mice);
    let text = |snapshot: &RenderSnapshot, line: usize| {
        let notice = snapshot.notice.as_ref();
        notice.map(|notice| notice.sides[0].labels[line].text.to_string())
    };
    assert!(cat.frame(&input, ms(0)).notice.is_none());
    cat.set_work(jobs(1));
    let (snapshot, now) = watch(&mut cat, &input, 100, 4_800);
    assert_eq!(text(&snapshot, 0).as_deref(), Some("peekapaw"));
    let (snapshot, now) = watch(&mut cat, &input, now, 300);
    assert!(snapshot.notice.is_none(), "it goes by itself");
    assert_eq!(seen(&cat, &snapshot, "mouse_run").len(), 1);

    // Another number brings it back, and so does pointing at the wheel.
    cat.set_work(jobs(7));
    let (snapshot, now) = watch(&mut cat, &input, now, 1_000);
    assert_eq!(text(&snapshot, 0).as_deref(), Some("7 jobs running"));
    assert_eq!(text(&snapshot, 3).as_deref(), Some("7"));
    let (snapshot, now) = watch(&mut cat, &input, now, 5_000);
    assert!(snapshot.notice.is_none());
    let mut pointing = on_canvas(false, [563.0, 520.0]);
    pointing.settings = input.settings;
    let (snapshot, now) = watch(&mut cat, &pointing, now, 8_000);
    assert!(snapshot.notice.is_some(), "for as long as it takes");
    let (snapshot, now) = watch(&mut cat, &input, now, 600);
    assert!(snapshot.notice.is_none());

    // An event goes first, and the changed number has its turn after it.
    cat.notify(CLAUDE_FINISHED, ms(now));
    cat.set_work(jobs(3));
    let (snapshot, now) = watch(&mut cat, &input, now, 4_000);
    assert_eq!(cat.pose(), Pose::AgentFinished);
    assert_eq!(text(&snapshot, 0).as_deref(), Some("Claude"));
    let (snapshot, now) = watch(&mut cat, &input, now, 2_000);
    assert_eq!(text(&snapshot, 1).as_deref(), Some("peekapaw and 2 more"));

    cat.set_work(jobs(0));
    assert!(cat.frame(&input, ms(now + 50)).notice.is_none());
}

#[test]
fn many_jobs_wear_the_cat_out_until_they_are_done() {
    let mut cat = preset("siamese");
    let input = working(WorkDisplay::Paper);
    let mut now = 40_000;
    for (count, drops, mouth) in [
        (1, 0, "mouth"),
        (2, 1, "mouth"),
        (3, 1, "mouth"),
        (4, 2, "mouth_angry"),
        (7, 2, "mouth_angry"),
        (3, 1, "mouth"),
        (0, 0, "mouth"),
    ] {
        cat.set_work(jobs(count));
        let (_, until) = watch(&mut cat, &input, now, 1_500);
        // A drop fades out before the next one, so look for a while.
        let most = (0..30).map(|step| {
            let snapshot = cat.frame(&input, ms(until + step * 50));
            assert_eq!(seen(&cat, &snapshot, mouth).len(), 1, "{count}");
            seen(&cat, &snapshot, "drop").len()
        });
        assert_eq!(most.max(), Some(drops), "{count} jobs");
        now = until + 1_500;
    }

    // It is a mood: what the user does still comes first.
    cat.set_work(jobs(5));
    let (_, now) = watch(&mut cat, &input, now, 1_500);
    let hidden = CatInput {
        settings: input.settings,
        ..secure()
    };
    let (snapshot, now) = watch(&mut cat, &hidden, now, 1_000);
    assert_eq!(cat.pose(), Pose::CoveringEyes);
    assert!(seen(&cat, &snapshot, "drop").is_empty());
    let typing = CatInput {
        settings: input.settings,
        ..typed([1, 0], [true, false])
    };
    watch(&mut cat, &typing, now, 1_000);
    assert!(cat.rig.taps()[0] > 0.9);
}

/// It neither rolls about nor plays with yarn where the jobs are, but it may sleep.
#[test]
fn a_cat_with_jobs_does_not_play_but_sleeps() {
    let mut motion = Motion::default();
    let input = CatInput {
        settings: CatSettings {
            sleep_after: Some(Duration::from_secs(1_000)),
            ..CatSettings::default()
        },
        ..CatInput::default()
    };
    for second in 0..1_100 {
        let now = Duration::from_secs(second);
        motion.work(1, false, now);
        let pose = motion.update(&input, now);
        assert_ne!(pose, Pose::Playing);
        if second > 1_010 {
            assert!(matches!(pose, Pose::SleepingUpright | Pose::SleepingLoaf));
        }
    }
}

/// Work may go on for hours, so it must not cost more frames than an idle cat.
#[test]
fn jobs_that_only_go_on_need_few_frames() {
    for display in [WorkDisplay::Mice, WorkDisplay::Paper, WorkDisplay::Yarn] {
        for count in [1, 3, 5] {
            let mut cat = preset("grey");
            let input = working(display);
            cat.set_work(jobs(count));
            let (_, from) = watch(&mut cat, &input, 0, 6_000);
            let frames = (from..from + 20_000)
                .step_by(8)
                .filter(|now| {
                    let due = cat.is_due(&input, ms(*now));
                    if due {
                        cat.frame(&input, ms(*now));
                    }
                    due
                })
                .count();
            assert!(
                (150..=230).contains(&frames),
                "{display:?} {count}: {frames}"
            );
        }
    }
}

#[test]
fn the_preview_shows_one_three_and_five_jobs_and_then_a_finished_one() {
    let mut cat = preset("grey");
    let input = working(WorkDisplay::Mice);
    cat.set_work(jobs(2));
    let (_, now) = watch(&mut cat, &input, 0, 6_000);
    cat.preview(ms(now));
    for (count, lasts) in [(1, 2_000), (3, 2_500), (5, 2_500)] {
        let begins = now + [0, 2_500, 5_000][count / 2];
        let (snapshot, _) = watch(&mut cat, &input, begins, lasts - 100);
        assert_eq!(seen(&cat, &snapshot, "mouse_run").len(), count);
    }
    let (_, until) = watch(&mut cat, &input, now + 8_050, 1_000);
    assert_eq!(cat.pose(), Pose::AgentFinished);
    // What really runs is untouched.
    let (snapshot, _) = watch(&mut cat, &input, until, 1_000);
    assert_eq!(seen(&cat, &snapshot, "mouse_run").len(), 2);

    // Without a display it only tells what is finished.
    let mut cat = preset("grey");
    cat.preview(ms(0));
    cat.frame(&working(WorkDisplay::None), ms(0));
    assert_eq!(cat.pose(), Pose::AgentFinished);
}

/// Whether a part drawn as it was painted shows anything at a point of the canvas.
fn paints(texture: &image::RgbaImage, part: &DrawableSnapshot, [x, y]: [f32; 2]) -> bool {
    let point = [
        x / rig::CANVAS[0] - 0.5,
        (rig::CANVAS[1] * 0.5 - y) / rig::CANVAS[0],
    ];
    let [origin, right, _, down] = [0, 1, 2, 3].map(|at| part.vertices[at]);
    let from = |to: [f32; 2]| [to[0] - origin.position[0], to[1] - origin.position[1]];
    let ([a, b], [c, d], [x, y]) = (from(right.position), from(down.position), from(point));
    let area = a * d - b * c;
    let [u, v] = [(d * x - c * y) / area, (a * y - b * x) / area];
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return false;
    }
    let across = origin.uv[0] + (right.uv[0] - origin.uv[0]) * u;
    let below = 1.0 - origin.uv[1] + (origin.uv[1] - down.uv[1]) * v;
    let [x, y] = [
        across * texture.width() as f32,
        below * texture.height() as f32,
    ];
    texture.get_pixel(x as u32, y as u32)[3] > 40
}

/// The tail of a notice ends beside the head, whichever way the cat holds it.
#[test]
fn a_notice_does_not_touch_the_head() {
    let models = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../resources/models"
    ));
    // The outlines of the tails of all designs, from where they end.
    let outline = [
        [-4.5, 0.0],
        [0.0, 0.0],
        [3.0, -50.0],
        [6.0, -18.0],
        [14.0, -26.0],
        [14.0, -42.0],
        [24.0, -9.0],
    ];
    for id in CATS {
        let texture = image::open(models.join(id).join("texture.png"))
            .expect("texture")
            .to_rgba8();
        for (event, count) in [
            (Some(CLAUDE_FINISHED), 0),
            (Some(CODEX_WAITS), 0),
            (None, 3),
            (None, 5),
        ] {
            for pointer in [
                [900.0, 60.0],
                [-300.0, 60.0],
                [900.0, 600.0],
                [300.0, 400.0],
            ] {
                let mut cat = preset(id);
                cat.set_work(jobs(count));
                if let Some(event) = &event {
                    cat.notify(event.clone(), ms(0));
                }
                for now in (0..4_500).step_by(50) {
                    let snapshot = cat.frame(&on_canvas(false, pointer), ms(now));
                    let anchors = snapshot.notice.as_ref().expect("a notice").anchors;
                    let tips = anchors.map(|[x, y]| [x * rig::CANVAS[0], y * rig::CANVAS[1]]);
                    for part in ["head", "ear_left", "ear_right"] {
                        for drawable in seen(&cat, &snapshot, part) {
                            for ([dx, dy], (tip, side)) in outline.into_iter().flat_map(|at| {
                                tips.into_iter().zip([1.0, -1.0]).map(move |it| (at, it))
                            }) {
                                assert!(
                                    !paints(&texture, drawable, [tip[0] + dx * side, tip[1] + dy]),
                                    "{id} {event:?} {count}: {part} at {dx} {dy} on {side}, {now} ms"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

fn out(outing: Outing) -> CatInput {
    let mut input = CatInput::default();
    input.signals.outing = outing;
    input
}

fn walks(up: f32, facing: f32, shift: f32) -> Outing {
    Outing::Walking {
        up,
        facing,
        strides: 1.3,
        shift,
    }
}

fn peeks(peek: Peek, side: f32, out: f32) -> Outing {
    Outing::Peeking { peek, side, out }
}

const PEEKS: [Peek; 3] = [Peek::Paw, Peek::Sideways, Peek::Bottom];

/// Where on the canvas something is painted, sampled closely enough for a whisker's root.
fn painted(texture: &image::RgbaImage, snapshot: &RenderSnapshot) -> Vec<[f32; 2]> {
    let parts: Vec<_> = snapshot
        .drawables
        .iter()
        .filter(|drawable| drawable.visible && drawable.opacity > 0.05)
        .collect();
    let steps = |length: f32| (0..(length / 5.0) as usize).map(|step| step as f32 * 5.0 + 0.5);
    steps(rig::CANVAS[1])
        .flat_map(|y| steps(rig::CANVAS[0]).map(move |x| [x, y]))
        .filter(|at| parts.iter().any(|part| paints(texture, part, *at)))
        .collect()
}

fn texture_of(id: &str) -> image::RgbaImage {
    let models = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../resources/models"
    ));
    image::open(models.join(id).join("texture.png"))
        .expect("texture")
        .to_rgba8()
}

#[test]
fn a_cat_on_its_way_keeps_its_drawables_and_can_be_drawn() {
    let mut outings = vec![Outing::Startled, Outing::Gone];
    for facing in [-1.0, -0.4, 0.0, 0.4, 1.0] {
        for up in [0.0, 0.3, 0.5, 0.8, 1.0] {
            outings.push(walks(up, facing, 0.2 * facing));
        }
    }
    for peek in PEEKS {
        for side in [-1.0, 1.0] {
            for how_far in [0.0, 0.5, 1.0] {
                outings.push(peeks(peek, side, how_far));
            }
        }
    }
    for id in CATS {
        let mut cat = preset(id);
        let resources = cat.render_resources();
        let shape = |snapshot: &RenderSnapshot| {
            snapshot
                .drawables
                .iter()
                .map(|drawable| (drawable.id, drawable.vertices.len()))
                .collect::<Vec<_>>()
        };
        let at_home = cat.frame(&CatInput::default(), ms(0));
        assert!(at_home.can_walk);
        for (step, outing) in (1..).zip(&outings) {
            for mirror in [false, true] {
                let input = CatInput {
                    mirror,
                    ..out(*outing)
                };
                let snapshot = cat.frame(&input, ms(step * 100 + u64::from(mirror) * 50));
                validate_render_snapshot(&resources, &snapshot).expect("valid snapshot");
                assert_eq!(shape(&snapshot), shape(&at_home), "{id} {outing:?}");
            }
        }
    }
}

#[test]
fn nothing_is_seen_of_a_cat_that_is_outside() {
    for id in CATS {
        let mut cat = preset(id);
        let texture = texture_of(id);
        let mut now = 0;
        let mut seen = |outing| {
            now += 100;
            !painted(&texture, &cat.frame(&out(outing), ms(now))).is_empty()
        };
        assert!(!seen(Outing::Gone), "{id}");
        for side in [-1.0, 1.0] {
            assert!(!seen(walks(1.0, side, side)), "{id} {side}");
            assert!(seen(walks(1.0, side, 0.5 * side)), "{id} {side}");
            for peek in PEEKS {
                assert!(!seen(peeks(peek, side, 0.0)), "{id} {peek:?} {side}");
                assert!(seen(peeks(peek, side, 1.0)), "{id} {peek:?} {side}");
            }
        }
    }
}

/// The overlay speaks of the desktop's sides, whichever way the picture is turned.
#[test]
fn a_mirrored_picture_still_goes_to_the_same_side() {
    let mut cat = preset("grey");
    let texture = texture_of("grey");
    for mirror in [false, true] {
        for side in [-1.0_f32, 1.0] {
            let input = CatInput {
                mirror,
                ..out(peeks(Peek::Paw, side, 1.0))
            };
            let snapshot = cat.frame(&input, ms(100));
            let painted = painted(&texture, &snapshot);
            let middle = painted.iter().map(|[x, _]| x - rig::CANVAS[0] / 2.0);
            let middle = middle.sum::<f32>() / painted.len() as f32;
            // The renderer flips the whole canvas.
            assert_eq!(snapshot.mirror_horizontal, mirror);
            let middle = if mirror { -middle } else { middle };
            assert_eq!(middle.signum(), side, "mirrored: {mirror}");
        }
    }
}

#[test]
fn a_cat_that_is_gone_rests_and_wakes_at_home() {
    let mut cat = preset("grey");
    let gone = out(Outing::Gone);
    cat.frame(&gone, ms(1_000));
    let mut busy = gone;
    busy.paws = typing().paws;
    busy.signals.secure_input = true;
    for later in [1_100, 60_000, 3_600_000] {
        assert!(!cat.is_due(&busy, ms(later)), "{later}");
    }
    let mut motion = Motion::default();
    motion.update(&gone, ms(0));
    motion.update(&gone, ms(3_600_000));
    let back = motion.update(&CatInput::default(), ms(3_600_100));
    assert_eq!(back, Pose::Idle, "it did not fall asleep meanwhile");
    assert!(cat.is_due(&CatInput::default(), ms(3_600_100)));
}

#[test]
fn a_notice_waits_until_the_cat_is_back() {
    let mut cat = preset("grey");
    for outing in [
        Outing::Startled,
        walks(1.0, 1.0, 0.0),
        peeks(Peek::Paw, 1.0, 1.0),
        Outing::Gone,
    ] {
        cat.notify(CODEX_WAITS, ms(0));
        assert!(cat.frame(&out(outing), ms(400)).notice.is_none());
    }
    let back = cat.frame(&CatInput::default(), ms(800));
    assert!(back.notice.is_some(), "it is still current");
}

#[test]
fn a_cat_on_its_way_takes_no_input() {
    let mut motion = Motion::default();
    for step in 0..200 {
        let mut input = pressing(rubbing(step));
        input.paws = typing().paws;
        input.signals.secure_input = true;
        input.signals.outing = walks(1.0, 1.0, 0.0);
        assert_eq!(motion.update(&input, ms(step * 16)), Pose::Idle);
    }
    let startled = out(Outing::Startled);
    assert_eq!(motion.update(&startled, ms(4_000)), Pose::Clicked);
}
