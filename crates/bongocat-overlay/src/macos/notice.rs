//! The notice's own panel, above the cat's and out of reach of the pointer.

use super::*;

pub(crate) struct NoticeWindow {
    overlay: NativeOverlay,
    shown: Arc<RenderSnapshot>,
}

impl ProductOverlaySession {
    /// Show, move, redraw or hide the notice of the last frame.
    pub(crate) fn update_notice(&mut self) -> Result<(), OverlayError> {
        let cat = &self.overlay.panel;
        let snapshot = &self.last_frame.snapshot;
        let Some(notice) = snapshot.notice.as_ref().filter(|_| cat.isVisible()) else {
            if let Some(window) = &self.notice {
                cat.removeChildWindow(&window.overlay.panel);
                window.overlay.set_visible(false)?;
            }
            return Ok(());
        };
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| OverlayError::new("macOS notice update lost the main thread"))?;
        // AppKit measures upwards; the placement does not.
        let bounds = self.window_bounds()?;
        let down = |y: i32, height: u32| -y.saturating_add_unsigned(height);
        let cat_bounds = OverlayWindowBounds {
            y: down(bounds.y, bounds.height),
            ..bounds
        };
        let mut screens = readable_screen_bounds(mtm)?;
        for screen in &mut screens {
            screen.y = down(screen.y, screen.height);
        }
        let (side, mut place) =
            notice_placement(notice, snapshot.canvas, cat_bounds, 1.0, &screens);
        place.y = down(place.y, place.height);
        let picture = &notice.sides[side];
        let frame = RenderFrame {
            snapshot: Arc::clone(picture),
            ..self.last_frame.clone()
        };
        if self.notice.is_none() {
            let options = OverlaySessionOptions {
                click_through: true,
                corner_radius_percent: 0,
                keep_inside_screen: false,
                ..self.options
            };
            self.notice = Some(NoticeWindow {
                overlay: NativeOverlay::create(mtm, &frame, options, Some(place))?,
                shown: Arc::clone(picture),
            });
        }
        let Some(NoticeWindow { overlay, shown }) = &mut self.notice else {
            return Ok(());
        };
        let before = overlay.layer.drawable_size().width;
        overlay.resize(place)?;
        overlay.sync_window_size()?;
        // Its text is drawn for the size it is shown at.
        if shown != picture || overlay.layer.drawable_size().width != before {
            overlay.sync_frame(&frame)?;
            shown.clone_from(picture);
        }
        overlay.apply_presentation(self.overlay.applied_alpha, true);
        if overlay.needs_draw {
            match overlay.draw(false) {
                // The next tick tries again.
                Err(error) if error.is_temporary_presentation_unavailable() => return Ok(()),
                result => result?,
            }
        }
        // A child stays directly above the cat and moves with it while it is dragged.
        let panel = &overlay.panel;
        let parent = panel.parentWindow();
        let attached = parent
            .as_ref()
            .is_some_and(|parent| parent.windowNumber() == cat.windowNumber());
        if !attached || panel.level() != cat.level() {
            if let Some(parent) = parent {
                parent.removeChildWindow(panel);
            }
            panel.setLevel(cat.level());
            // SAFETY: both panels are live on the main thread, and neither is an
            // ancestor of the other.
            unsafe { cat.addChildWindow_ordered(panel, NSWindowOrderingMode::Above) };
        }
        overlay.set_visible(true)
    }
}
