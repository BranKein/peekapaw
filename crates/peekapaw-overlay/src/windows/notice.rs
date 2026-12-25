//! The notice's own window, above the cat's and out of reach of the pointer.

use super::*;
use windows::Win32::UI::WindowsAndMessaging::GWLP_HWNDPARENT;

pub(crate) struct NoticeWindow {
    overlay: NativeOverlay,
    shown: Arc<RenderSnapshot>,
}

impl ProductOverlaySession {
    /// Show, move, redraw or hide the notice of the last frame.
    pub(crate) fn update_notice(&mut self) -> Result<(), OverlayError> {
        let cat = &self.overlay.window;
        // SAFETY: only reads the state of the live HWND on its owner thread.
        let shows = cat.is_visible() && !unsafe { IsIconic(cat.hwnd) }.as_bool();
        let snapshot = &self.last_frame.snapshot;
        let Some(notice) = snapshot.notice.as_ref().filter(|_| shows) else {
            if let Some(window) = &self.notice {
                window.overlay.set_visible(false)?;
            }
            return Ok(());
        };
        // SAFETY: the HWND is live and read on its owner thread.
        let dpi = unsafe { GetDpiForWindow(cat.hwnd) }.max(96);
        let (side, place) = notice_placement(
            notice,
            snapshot.canvas,
            cat.bounds()?,
            f64::from(dpi) / 96.0,
            &screen_bounds_all(),
        );
        let picture = &notice.sides[side];
        let frame = RenderFrame {
            snapshot: Arc::clone(picture),
            ..self.last_frame.clone()
        };
        if self.notice.is_none() {
            let options = OverlaySessionOptions {
                window_mode: false,
                click_through: true,
                corner_radius_percent: 0,
                keep_inside_screen: false,
                taskbar_icon_visible: false,
                ..self.options
            };
            let overlay = NativeOverlay::create(&frame, options, Some(place), None, None)?;
            // An owned window stays above its owner.
            // SAFETY: both HWNDs are live and belong to this thread.
            unsafe {
                SetWindowLongPtrW(overlay.window.hwnd, GWLP_HWNDPARENT, cat.hwnd.0 as isize);
            }
            self.notice = Some(NoticeWindow {
                overlay,
                shown: Arc::clone(picture),
            });
        }
        let Some(NoticeWindow { overlay, shown }) = &mut self.notice else {
            return Ok(());
        };
        let place = overlay.window._state.sizing.normalize(place);
        let before = overlay.window.bounds()?;
        if before != place {
            overlay.resize(place)?;
            overlay.window.set_origin(place)?;
        }
        let changed =
            shown != picture || (before.width, before.height) != (place.width, place.height);
        if changed {
            overlay.renderer.sync_frame(&frame)?;
            shown.clone_from(picture);
        }
        if overlay.window.is_always_on_top() != self.options.always_on_top {
            overlay.set_always_on_top(self.options.always_on_top)?;
        }
        overlay.apply_presentation(self.overlay.applied_alpha, true)?;
        if changed || !overlay.window.is_visible() {
            match overlay.draw(false) {
                // The next tick tries again.
                Err(error) if error.is_temporary_presentation_unavailable() => return Ok(()),
                result => result?,
            }
        }
        overlay.set_visible(true)
    }
}
