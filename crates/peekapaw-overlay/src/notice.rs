//! Where the notice's window stands beside the cat's.
//!
//! The notice has a window of its own, which no click ever reaches. That gives it room
//! the cat's window does not have, whatever the two sizes are, and leaves the cat's
//! window, its saved place and everything measured from it alone.

use super::*;
use peekapaw_render::{CanvasInfo, Notice};

/// Which of the notice's two sides to show, and its window's box.
///
/// All boxes have their origin at the top left. `pixels` is how many of their units the
/// screen has to a logical pixel. The tail points at the cat's head; where the bubble
/// would leave the cat's screen it changes sides, and moves only if neither has room.
pub(crate) fn notice_placement(
    notice: &Notice,
    canvas: CanvasInfo,
    cat: OverlayWindowBounds,
    pixels: f64,
    screens: &[OverlayScreenBounds],
) -> (usize, OverlayWindowBounds) {
    let own = notice.sides[0].canvas;
    let scale = pixels * f64::from(DEFAULT_OVERLAY_WINDOW_WIDTH) / f64::from(canvas.width)
        * f64::from(notice.scale_percent)
        / 100.0;
    let [width, height] = [own.width, own.height].map(|side| (f64::from(side) * scale).round());
    let share = |value: f32, mirrored: bool| f64::from(if mirrored { 1.0 - value } else { value });
    let [left, top, right, bottom] = notice.body;
    let screen = placement::nearest_screen(screens, cat);
    // How far something from `low` to `high` must move to be inside a screen's side.
    let excess = |low: f64, high: f64, start: i32, length: u32| {
        let (start, end) = (f64::from(start), f64::from(start) + f64::from(length));
        (end - high).min(0.0).max(start - low)
    };
    let sideways = |on_left: bool| {
        let anchor = notice.anchors[usize::from(on_left)][0];
        let x = f64::from(cat.x) + f64::from(anchor) * f64::from(cat.width)
            - share(notice.tip[0], on_left) * width;
        let edges = [share(left, on_left), share(right, on_left)].map(|edge| x + edge * width);
        let (low, high) = (edges[0].min(edges[1]), edges[0].max(edges[1]));
        let shift = screen.map_or(0.0, |screen| excess(low, high, screen.x, screen.width));
        (x, shift)
    };
    let mut on_left = notice.prefers_left;
    if sideways(on_left).1 != 0.0 && sideways(!on_left).1 == 0.0 {
        on_left = !on_left;
    }
    let (x, shift_x) = sideways(on_left);
    let anchor = notice.anchors[usize::from(on_left)][1];
    let y = f64::from(cat.y) + f64::from(anchor) * f64::from(cat.height)
        - f64::from(notice.tip[1]) * height;
    let shift_y = screen.map_or(0.0, |screen| {
        let edge = |value: f32| y + f64::from(value) * height;
        excess(edge(top), edge(bottom), screen.y, screen.height)
    });
    let bounds = OverlayWindowBounds::new(
        (x + shift_x).round() as i32,
        (y + shift_y).round() as i32,
        width as u32,
        height as u32,
    );
    (usize::from(on_left), bounds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use peekapaw_render::{ModelBounds, RenderSnapshot};

    const CAT: CanvasInfo = canvas(640.0, 620.0);
    const SCREEN: OverlayScreenBounds = OverlayScreenBounds {
        x: 0,
        y: 0,
        width: 1512,
        height: 982,
    };

    const fn canvas(width: f32, height: f32) -> CanvasInfo {
        CanvasInfo {
            width,
            height,
            origin_x: width * 0.5,
            origin_y: height * 0.5,
            pixels_per_unit: 640.0,
        }
    }

    fn notice(scale_percent: u16, mirror: bool) -> Notice {
        let canvas = canvas(320.0, 240.0);
        let side = Arc::new(RenderSnapshot {
            canvas,
            bounds: ModelBounds::from_canvas(canvas),
            active_keys: Vec::new(),
            model_opacity: 1.0,
            mirror_horizontal: false,
            labels: Vec::new(),
            drawables: Vec::new(),
            can_walk: false,
            notice: None,
        });
        Notice {
            scale_percent,
            anchors: [[0.625, 0.2], [0.3, 0.2]],
            tip: [0.1, 0.75],
            body: [0.05, 0.3, 0.85, 0.8],
            prefers_left: mirror,
            sides: [Arc::clone(&side), side],
        }
    }

    fn cat(x: i32, y: i32, percent: u32) -> OverlayWindowBounds {
        OverlayWindowBounds::new(x, y, 350 * percent / 100, 340 * percent / 100)
    }

    /// The side, the tail's end and the bubble's edges on the desktop.
    fn drawn(notice: &Notice, cat: OverlayWindowBounds) -> (usize, [f64; 2], [f64; 4]) {
        let (side, bounds) = notice_placement(notice, CAT, cat, 1.0, &[SCREEN]);
        let at = |[x, y]: [f32; 2]| {
            let x = if side == 1 { 1.0 - x } else { x };
            [
                f64::from(bounds.x) + f64::from(x) * f64::from(bounds.width),
                f64::from(bounds.y) + f64::from(y) * f64::from(bounds.height),
            ]
        };
        let [left, top, right, bottom] = notice.body;
        let (a, b) = (at([left, top]), at([right, bottom]));
        let edges = [a[0].min(b[0]), a[1], a[0].max(b[0]), b[1]];
        (side, at(notice.tip), edges)
    }

    #[test]
    fn the_size_does_not_depend_on_the_cat_and_the_tail_stays_at_its_head() {
        for cat_percent in [60, 100, 200] {
            for percent in [50, 100, 200] {
                for mirror in [false, true] {
                    let notice = notice(percent, mirror);
                    let cat = cat(400, 250, cat_percent);
                    let (_, bounds) = notice_placement(&notice, CAT, cat, 1.0, &[SCREEN]);
                    // 320 of the 640 canvas pixels that make 350 points at 100%.
                    let expected = 175.0 * f64::from(percent) / 100.0;
                    assert!((f64::from(bounds.width) - expected).abs() <= 0.5);
                    let (side, tip, _) = drawn(&notice, cat);
                    assert_eq!(side, usize::from(mirror));
                    let anchor = [
                        f64::from(cat.x)
                            + f64::from(notice.anchors[side][0]) * f64::from(cat.width),
                        f64::from(cat.y) + 0.2 * f64::from(cat.height),
                    ];
                    let off = (tip[0] - anchor[0]).hypot(tip[1] - anchor[1]);
                    assert!(off < 1.0, "{off} at {cat_percent}/{percent}/{mirror}");
                }
            }
        }
    }

    #[test]
    fn it_changes_sides_at_an_edge_and_stays_on_the_screen() {
        let at = |x, y| drawn(&notice(100, false), cat(x, y, 100));
        assert_eq!(at(500, 250).0, 0);
        let (side, tip, edges) = at(1162, 250);
        assert_eq!(side, 1, "no room on the right");
        assert!((tip[0] - (1162.0 + 0.3 * 350.0)).abs() < 1.0, "{tip:?}");
        assert!(edges[2] < tip[0] + 10.0);
        for x in (-100..=1300).step_by(100) {
            for y in (-100..=800).step_by(100) {
                for percent in [50, 100, 200] {
                    for mirror in [false, true] {
                        for cat_percent in [60, 100, 200] {
                            let (.., [left, top, right, bottom]) =
                                drawn(&notice(percent, mirror), cat(x, y, cat_percent));
                            let inside =
                                left >= -1.0 && top >= -1.0 && right <= 1513.0 && bottom <= 983.0;
                            assert!(inside, "{x} {y} {percent} {mirror} {cat_percent}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn it_follows_the_screens_density_and_the_smallest_is_a_valid_window() {
        let place = |percent, pixels| {
            notice_placement(
                &notice(percent, false),
                CAT,
                cat(500, 250, 100),
                pixels,
                &[],
            )
            .1
        };
        let large = place(200, 1.5);
        assert_eq!((large.width, large.height), (525, 394));
        let small = place(50, 1.0);
        assert_eq!(small.validate().expect("valid"), small);
    }
}
