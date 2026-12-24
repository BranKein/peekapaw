use super::*;
use bongocat_agent_events::{AgentEventKind, AgentSource};
use bongocat_model::{ModelId, ModelPackageLimits, PresetModelCatalog};
use bongocat_render::validate_render_snapshot;

const CLAUDE_FINISHED: AgentEvent = AgentEvent {
    source: AgentSource::Claude,
    kind: AgentEventKind::Finished,
};
const CODEX_WAITS: AgentEvent = AgentEvent {
    source: AgentSource::Codex,
    kind: AgentEventKind::NeedsAttention,
};

fn preset() -> LayeredCat {
    let models = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/models");
    let model = PresetModelCatalog::open(models, ModelPackageLimits::default())
        .expect("preset catalog")
        .load(&ModelId::parse("peekapaw").expect("model id"))
        .expect("peekapaw package");
    LayeredCat::load(&model).expect("layered cat")
}

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

fn at(x: f32, y: f32) -> CatInput {
    CatInput {
        signals: CompanionSignals {
            pointer: Some(WindowPointer {
                window: [x, y],
                screen: [f64::from(x) * 350.0, f64::from(y) * 366.0],
            }),
            secure_input: false,
        },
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
        },
        ..CatInput::default()
    }
}

/// Rub the head from `from` for a second and return the pose at the end.
fn rub(motion: &mut Motion, from: u64) -> Pose {
    (0..60).fold(Pose::Idle, |_, step| {
        let x = 0.45 + 0.15 * (step as f32 * 0.4).sin();
        motion.update(&at(x, 0.4), ms(from + step * 16))
    })
}

#[test]
fn poses_are_ordered_by_priority() {
    let mut motion = Motion::default();
    assert_eq!(rub(&mut motion, 0), Pose::Petted);
    motion.update(&pressing(at(0.45, 0.4)), ms(1000));
    assert_eq!(motion.update(&at(0.45, 0.4), ms(1050)), Pose::Clicked);
    motion.notify(CLAUDE_FINISHED, ms(1100));
    assert_eq!(motion.update(&at(0.45, 0.4), ms(1100)), Pose::AgentFinished);
    motion.notify(CODEX_WAITS, ms(1150));
    assert_eq!(
        motion.update(&at(0.45, 0.4), ms(1150)),
        Pose::AgentNeedsAttention
    );
    assert_eq!(motion.update(&secure(), ms(1200)), Pose::CoveringEyes);
    assert_eq!(
        motion.event(ms(1200)).map(|(event, _)| event),
        Some(CODEX_WAITS),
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
    assert_eq!(motion.update(&secure(), ms(3_600_000)), Pose::Idle);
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
    motion.update(&pressing(at(0.45, 0.4)), ms(100));
    assert_eq!(motion.update(&at(0.45, 0.4), ms(150)), Pose::Clicked);
    assert!(motion.event(ms(150)).is_none());
}

#[test]
fn dragging_holding_and_clicking_elsewhere_are_not_clicks() {
    let released = |down: CatInput, up: CatInput, held: u64| {
        let mut motion = Motion::default();
        motion.update(&down, ms(0));
        motion.update(&up, ms(held))
    };
    let on_cat = at(0.45, 0.4);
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
    // Click-through reports no pointer at all.
    let through = CatInput::default();
    assert_eq!(released(pressing(through), through, 80), Pose::Idle);
}

#[test]
fn petting_needs_strokes_and_stops_with_the_hand() {
    let mut crossing = Motion::default();
    for step in 0..30 {
        let pose = crossing.update(&at(step as f32 / 30.0, 0.4), ms(step * 16));
        assert_eq!(pose, Pose::Idle, "passing over the head is not petting");
    }
    let mut motion = Motion::default();
    assert_eq!(rub(&mut motion, 0), Pose::Petted);
    let still = at(0.45, 0.4);
    motion.update(&still, ms(1_000));
    assert_eq!(motion.update(&still, ms(2_300)), Pose::Idle);
}

#[test]
fn every_frame_is_valid_and_keeps_its_drawables() {
    let mut cat = preset();
    let resources = cat.render_resources();
    let expected = cat
        .frame(&CatInput::default(), Duration::ZERO)
        .drawables
        .len();
    cat.notify(CLAUDE_FINISHED, ms(500));
    cat.notify(CODEX_WAITS, ms(4_000));
    for step in 0..2_000_u64 {
        let input = match step {
            0..200 => rubbing(step),
            1_200..1_400 => secure(),
            _ => CatInput::default(),
        };
        let snapshot = cat.frame(&input, ms(step * 16));
        validate_render_snapshot(&resources, &snapshot).expect("valid snapshot");
        assert_eq!(snapshot.drawables.len(), expected);
    }
}

fn rubbing(step: u64) -> CatInput {
    at(0.45 + 0.15 * (step as f32 * 0.4).sin(), 0.4)
}

#[test]
fn a_tap_moves_the_paw_that_types() {
    let paw_top = |snapshot: &RenderSnapshot, index: usize| {
        // Each resting hand is an arm and three paws, the last six of the ten
        // drawables that follow the keyboard.
        snapshot.drawables[index].vertices[0].position[1]
    };
    let mut cat = preset();
    let resting = cat.frame(&CatInput::default(), ms(0));
    let mut input = CatInput::default();
    input
        .key_presses
        .push(KeyPress::keyboard(0x04, KeySide::Left));
    cat.frame(&input, ms(16));
    let typing = cat.frame(&input, ms(32));
    let (left, right) = (5, 9);
    assert_ne!(paw_top(&resting, left), paw_top(&typing, left));
    assert!((paw_top(&resting, right) - paw_top(&typing, right)).abs() < 0.002);
}

#[test]
fn a_mirrored_cat_keeps_its_writing_readable() {
    let mut cat = preset();
    cat.notify(CLAUDE_FINISHED, ms(0));
    let uv = |snapshot: &RenderSnapshot| {
        let label = snapshot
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
fn damaged_layer_lists_are_refused() {
    let size = [2048.0, 1024.0];
    for bytes in [
        &b"not json"[..],
        br#"{"version":2,"canvas":[660,690],"parts":{}}"#,
        br#"{"version":1,"canvas":[660,690],"parts":{}}"#,
        br#"{"version":1,"canvas":[660,690],"parts":{"tail":{"rect":[0,0,1,1],"atlas":[0,0,9999,1]}}}"#,
    ] {
        assert!(parse_layers(bytes, size).is_err());
    }
}
