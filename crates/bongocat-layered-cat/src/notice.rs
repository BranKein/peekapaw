//! The notice beside the cat that says what a coding agent did.
//!
//! It has a canvas, and on the desktop a window, of its own: its size is not the cat's,
//! and it may need more room than the cat's window has. Everything here is in the cat's
//! canvas pixels, where the art was drawn; [`ORIGIN`] and [`CANVAS`] say which part of
//! that plane the notice's own canvas shows.

use crate::rig::{Placement, Scene, Transform, centred, pop, smooth};
use bongocat_agent_events::{AgentEvent, AgentEventKind, AgentSource};
use bongocat_render::TextLabel;
use std::time::Duration;

/// What a notice looks like.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum NoticeDesign {
    /// A round speech bubble.
    #[default]
    Bubble,
    /// A dark pill with one line.
    Pill,
    /// A sticky note, in the cat's own words.
    Note,
    /// A card with paw prints.
    Paws,
}

/// Room for every design with its nudges, and not less than the smallest window at half
/// size.
pub(crate) const ORIGIN: [f32; 2] = [366.0, -46.0];
pub(crate) const CANVAS: [f32; 2] = [380.0, 240.0];
/// What a notice writes: the project, and what is said about it in two places.
pub(crate) const TEXTS: usize = 3;

type Color = [f32; 4];

const fn color(rgb: u32) -> Color {
    let [_, red, green, blue] = rgb.to_be_bytes();
    [
        red as f32 / 255.0,
        green as f32 / 255.0,
        blue as f32 / 255.0,
        1.0,
    ]
}

const WHITE: Color = color(0xff_ffff);
const INK: Color = color(0x2b_2430);

/// One place to write in: left, top, width and height, the size and color of the
/// writing, and which side it keeps to.
#[derive(Clone, Copy)]
struct Line {
    rect: [f32; 4],
    size: f32,
    color: Color,
    align: f32,
}

const fn line(rect: [f32; 4], size: f32, color: Color, align: f32) -> Line {
    Line {
        rect,
        size,
        color,
        align,
    }
}

/// Where a design has its parts.
pub(crate) struct Layout {
    /// The point by the cat's head. The notice grows away from it.
    pub(crate) tip: [f32; 2],
    /// Left, top, right and bottom of what must stay on the screen.
    pub(crate) body: [f32; 4],
    lines: [Line; TEXTS],
}

fn layout(design: NoticeDesign, state: Color) -> Layout {
    let (tip, body, lines) = match design {
        NoticeDesign::Bubble => (
            [402.0, 150.0],
            [400.0, 12.0, 694.0, 150.0],
            [
                line([470.0, 30.0, 208.0, 36.0], 28.0, INK, 0.0),
                line([470.0, 69.0, 140.0, 28.0], 21.0, state, 0.0),
                line([612.0, 70.0, 66.0, 26.0], 18.0, color(0xa4_9cab), 1.0),
            ],
        ),
        NoticeDesign::Pill => (
            [388.0, 130.0],
            [384.0, 34.0, 700.0, 134.0],
            [
                line([456.0, 45.0, 148.0, 36.0], 26.0, WHITE, 0.0),
                line([608.0, 49.0, 76.0, 28.0], 19.0, state, 1.0),
                line([608.0, 49.0, 76.0, 28.0], 19.0, state, 1.0),
            ],
        ),
        NoticeDesign::Note => (
            [414.0, 150.0],
            [404.0, 6.0, 648.0, 172.0],
            [
                line([434.0, 48.0, 194.0, 38.0], 29.0, color(0x4a_3b2a), 0.0),
                line([434.0, 92.0, 150.0, 32.0], 23.0, color(0x7a_6750), 0.0),
                line([434.0, 92.0, 150.0, 32.0], 23.0, color(0x7a_6750), 0.0),
            ],
        ),
        NoticeDesign::Paws => (
            [384.0, 142.0],
            [384.0, 12.0, 668.0, 142.0],
            [
                line([420.0, 29.0, 232.0, 38.0], 29.0, INK, 0.0),
                line([578.0, 85.0, 74.0, 28.0], 19.0, state, 1.0),
                line([578.0, 85.0, 74.0, 28.0], 19.0, state, 1.0),
            ],
        ),
    };
    Layout { tip, body, lines }
}

const fn agent_name(source: AgentSource) -> &'static str {
    match source {
        AgentSource::Claude => "Claude",
        AgentSource::Codex => "Codex",
        AgentSource::T3 => "T3 Code",
    }
}

/// What a design says: the texts of its lines, empty where it has none.
fn texts(event: &AgentEvent, design: NoticeDesign, locale: &str) -> [String; TEXTS] {
    let waits = event.kind == AgentEventKind::NeedsAttention;
    let key = match (design, waits) {
        (NoticeDesign::Bubble, false) => "coding_agents.notice.finished",
        (NoticeDesign::Bubble, true) => "coding_agents.notice.attention",
        (NoticeDesign::Note, false) => "coding_agents.notice.finished_note",
        (NoticeDesign::Note, true) => "coding_agents.notice.attention_note",
        (_, false) => "coding_agents.notice.finished_short",
        (_, true) => "coding_agents.notice.attention_short",
    };
    let agent = agent_name(event.source);
    let title = event.project.as_ref().map(|project| project.text());
    // Named twice, an agent without a project would only take up room.
    let side = if design == NoticeDesign::Bubble && title.is_some() {
        agent
    } else {
        ""
    };
    [
        title.as_deref().unwrap_or(agent).to_owned(),
        bongocat_i18n::text(locale, key).to_owned(),
        side.to_owned(),
    ]
}

/// A notice as the cat would show it now.
pub(crate) struct Picture {
    pub(crate) placements: Vec<Placement>,
    pub(crate) labels: Vec<TextLabel>,
    pub(crate) layout: Layout,
}

/// Every design's parts are there whichever is shown, for a renderer counts them.
pub(crate) fn picture(
    event: &AgentEvent,
    age: Duration,
    design: NoticeDesign,
    locale: &str,
) -> Picture {
    let age = age.as_secs_f32();
    let waits = event.kind == AgentEventKind::NeedsAttention;
    let state = color(if waits { 0xf0_913a } else { 0x3f_b27f });
    let layout = layout(design, state);
    let shown = |visible: bool| f32::from(visible) * smooth(age / 0.1);

    let size = pop(age / 0.28).max(0.01);
    // A nudge every two seconds, for as long as an answer is awaited.
    let nudge = if waits && (age % 2.0) < 0.45 {
        (age * 34.0).sin() * 3.0
    } else {
        0.0
    };
    let mut whole = Transform::about(layout.tip, nudge, [size, size]);
    if design == NoticeDesign::Note {
        whole = Transform::about([420.0, 30.0], 4.0, [1.0, 1.0]).then(whole);
    }

    let mut scene = Scene::default();
    for (part, own) in [
        ("notice_round", NoticeDesign::Bubble),
        ("notice_pill", NoticeDesign::Pill),
        ("notice_note", NoticeDesign::Note),
        ("note_tape", NoticeDesign::Note),
        ("notice_card", NoticeDesign::Paws),
    ] {
        scene.add(part, whole, shown(design == own));
        if part == "notice_note" {
            scene.tint(color(if waits { 0xff_dcc0 } else { 0xd7_f2df }));
        }
    }
    let (at, scale) = match design {
        NoticeDesign::Pill => ([427.0, 63.0], 0.81),
        _ => ([438.0, 63.0], 1.0),
    };
    let badged = matches!(design, NoticeDesign::Bubble | NoticeDesign::Pill);
    for (part, own) in [("badge_finished", false), ("badge_attention", true)] {
        let place = centred(at, [scale; 2]).then(whole);
        scene.add_text(part, place, shown(badged && waits == own));
    }
    for index in 0..5 {
        // A row on the card, one print in the note's corner.
        let step = index as f32;
        let (at, turn, scale) = if design == NoticeDesign::Note {
            ([604.0, 112.0], 0.0, 0.95)
        } else {
            let y = 99.0 + if index % 2 == 0 { 4.0 } else { -4.0 };
            ([434.0 + step * 32.0, y], 75.0, 0.92)
        };
        let place = Transform::about([300.0, 300.0], turn, [scale; 2])
            .then(centred(at, [1.0, 1.0]))
            .then(whole);
        // They are put down one after the other.
        let there = smooth((age - 0.2 - step * 0.09) / 0.1);
        let shows = design == NoticeDesign::Paws || design == NoticeDesign::Note && index == 0;
        scene.add("print", place, f32::from(shows) * there);
        scene.tint(state);
    }

    let mut labels = Vec::with_capacity(TEXTS);
    for (index, (line, text)) in layout
        .lines
        .iter()
        .zip(texts(event, design, locale))
        .enumerate()
    {
        scene.add_line(index, line.rect, whole, shown(!text.is_empty()));
        scene.tint(line.color);
        let [_, _, width, height] = line.rect;
        labels.push(TextLabel {
            text: text.into(),
            width,
            height,
            font_size: line.size,
            align: line.align,
        });
    }
    Picture {
        placements: scene.0,
        labels,
        layout,
    }
}
