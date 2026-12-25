//! Whether something on a display wants all of it to itself.
//!
//! The answer is a single yes or no. Which program it is about is neither kept nor told.

/// A box on the desktop, in the coordinates of the system's window list: points or
/// pixels, downwards from the top of the primary display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesktopArea {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl DesktopArea {
    /// How far below the top of `display` this begins, if it reaches the other edges.
    fn gap_above(self, display: Self) -> Option<f64> {
        let reaches = self.x <= display.x + 1.0
            && self.x + self.width >= display.x + display.width - 1.0
            && self.y + self.height >= display.y + display.height - 1.0;
        reaches.then_some((self.y - display.y).max(0.0))
    }
}

/// Windows: a program covers the whole `display`. macOS: a program does while it plays a
/// video, which it shows by keeping the display awake.
pub fn full_screen_wants(display: DesktopArea) -> bool {
    native::wants(display)
}

#[cfg(target_os = "macos")]
mod native {
    //! Neither of the two lists needs a permission as long as window names are left
    //! alone, and they are.

    use super::DesktopArea;
    use objc2_core_foundation::{
        CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect,
    };
    use objc2_core_graphics::{
        CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
        kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowOwnerPID,
    };
    use std::{
        ffi::{c_int, c_void},
        ptr::NonNull,
    };

    type Entry = CFDictionary<CFString, CFType>;

    /// The main menu's window level.
    const MENU_BAR: i32 = 24;
    /// The level of what the system puts beside the camera housing over a full-screen
    /// window. Single menu bar items share it, but are not as wide as the display.
    const HOUSING_STRIP: i32 = 25;
    /// Beside a camera housing a full-screen window begins below it.
    const HOUSING: f64 = 50.0;
    /// Keeps a display awake for whoever started it, whatever is on it.
    const CAFFEINATE: &str = "/usr/bin/caffeinate";
    /// Safari and other WebKit programs play through a service of the system's.
    const WEBKIT: &str = "/com.apple.WebKit.";

    // The binding of this framework is not a dependency; the one call that is needed has
    // not changed since 10.5.
    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IOPMCopyAssertionsByProcess(assertions: *mut *const c_void) -> c_int;
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(super) struct Window {
        pub(super) owner: i32,
        pub(super) layer: i32,
        pub(super) area: DesktopArea,
    }

    /// A process that keeps the display awake, and the one it says it does so for.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(super) struct Holder {
        pub(super) process: i32,
        pub(super) on_behalf_of: Option<i32>,
    }

    pub(super) fn wants(display: DesktopArea) -> bool {
        // Most of the time nobody does, and then there is nothing else to ask.
        let holders = holders();
        !holders.is_empty() && plays_on(display, &windows(), &holders, belongs)
    }

    pub(super) fn plays_on(
        display: DesktopArea,
        windows: &[Window],
        holders: &[Holder],
        belongs: impl Fn(Holder, i32) -> bool,
    ) -> bool {
        // A window that is only zoomed has the same place as a full-screen one beside a
        // camera housing. Only there the menu bar is missing or, since macOS 27, stays
        // listed under a strip as wide as the display.
        let on_top = |layer, width| {
            windows.iter().any(|window| {
                window.layer == layer
                    && (window.area.y - display.y).abs() < 1.0
                    && window.area.x < display.x + display.width
                    && window.area.x + window.area.width > display.x
                    && window.area.width >= width
            })
        };
        let zoomed = on_top(MENU_BAR, 0.0) && !on_top(HOUSING_STRIP, display.width - 1.0);
        let allowed = if zoomed { 1.0 } else { HOUSING };
        windows
            .iter()
            .filter(|window| window.layer == 0)
            .filter(|window| {
                let gap = window.area.gap_above(display);
                gap.is_some_and(|gap| gap <= allowed)
            })
            .any(|window| holders.iter().any(|holder| belongs(*holder, window.owner)))
    }

    /// Whether `holder` is the program that owns a window, or works for it.
    fn belongs(holder: Holder, owner: i32) -> bool {
        if holder.process == owner {
            return true;
        }
        let Some(path) = path_of(holder.process) else {
            return false;
        };
        if path == CAFFEINATE {
            return false;
        }
        holder.on_behalf_of == Some(owner)
            || path_of(owner).is_some_and(|owner| is_inside_bundle(&path, &owner))
            || path.contains(WEBKIT) && responsible_for(holder.process) == Some(owner)
    }

    /// Whether `helper` lies in the bundle of the application `owner`.
    pub(super) fn is_inside_bundle(helper: &str, owner: &str) -> bool {
        owner
            .find(".app/")
            .is_some_and(|end| helper.starts_with(&owner[..end + ".app/".len()]))
    }

    fn path_of(process: i32) -> Option<String> {
        let mut path = [0_u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: the call writes at most the given number of bytes into live storage.
        let length =
            unsafe { libc::proc_pidpath(process, path.as_mut_ptr().cast(), path.len() as u32) };
        let path = path.get(..usize::try_from(length).ok()?)?;
        (!path.is_empty()).then(|| String::from_utf8_lossy(path).into_owned())
    }

    /// The application the system blames for a service. The call is not documented, so
    /// it is looked up; without it a video in Safari may go unnoticed.
    fn responsible_for(process: i32) -> Option<i32> {
        const NAME: &std::ffi::CStr = c"responsibility_get_pid_responsible_for_pid";
        // SAFETY: the name is a C string, and a missing symbol is reported as null.
        let call = NonNull::new(unsafe { libc::dlsym(libc::RTLD_DEFAULT, NAME.as_ptr()) })?;
        // SAFETY: the symbol takes a process and returns one, both as `pid_t`.
        let call = unsafe {
            std::mem::transmute::<*mut c_void, unsafe extern "C" fn(i32) -> i32>(call.as_ptr())
        };
        // SAFETY: any process number may be asked about.
        Some(unsafe { call(process) }).filter(|process| *process > 0)
    }

    fn number(entry: &Entry, key: &CFString) -> Option<f64> {
        entry.get(key)?.downcast::<CFNumber>().ok()?.as_f64()
    }

    fn holders() -> Vec<Holder> {
        let mut list: *const c_void = std::ptr::null();
        // SAFETY: the call stores a dictionary the caller owns, or fails.
        let result = unsafe { IOPMCopyAssertionsByProcess(&mut list) };
        let Some(list) = NonNull::new(list.cast_mut()).filter(|_| result == 0) else {
            return Vec::new();
        };
        // SAFETY: documented as a dictionary from process numbers to arrays of
        // dictionaries, owned by the caller.
        let list =
            unsafe { CFRetained::from_raw(list.cast::<CFDictionary<CFNumber, CFArray<Entry>>>()) };
        let (kind_key, behalf_key) = (
            CFString::from_static_str("AssertType"),
            CFString::from_static_str("AssertionOnBehalfOfPID"),
        );
        let (processes, assertions) = list.to_vecs();
        let mut holders = Vec::new();
        for (process, assertions) in processes.iter().zip(&assertions) {
            let Some(process) = process.as_i32() else {
                continue;
            };
            for entry in assertions.iter() {
                let kind = entry
                    .get(&kind_key)
                    .and_then(|kind| kind.downcast::<CFString>().ok());
                if kind.is_some_and(|kind| {
                    let kind = kind.to_string();
                    kind == "PreventUserIdleDisplaySleep" || kind == "NoDisplaySleepAssertion"
                }) {
                    holders.push(Holder {
                        process,
                        on_behalf_of: number(&entry, &behalf_key).map(|pid| pid as i32),
                    });
                }
            }
        }
        holders
    }

    fn windows() -> Vec<Window> {
        let options =
            CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
        let Some(list) = CGWindowListCopyWindowInfo(options, 0) else {
            return Vec::new();
        };
        // SAFETY: documented as an array of dictionaries with string keys.
        let list = unsafe { CFRetained::cast_unchecked::<CFArray<Entry>>(list) };
        // SAFETY: these are constants of the framework.
        let (layer, owner, alpha, bounds) = unsafe {
            (
                kCGWindowLayer,
                kCGWindowOwnerPID,
                kCGWindowAlpha,
                kCGWindowBounds,
            )
        };
        list.iter()
            .filter(|entry| number(entry, alpha).is_none_or(|alpha| alpha > 0.0))
            .filter_map(|entry| {
                let area = entry.get(bounds)?.downcast::<CFDictionary>().ok()?;
                let mut rect = CGRect::default();
                // SAFETY: the value is the dictionary form of a rectangle, and the result
                // is written into live storage.
                let read =
                    unsafe { CGRectMakeWithDictionaryRepresentation(Some(&area), &mut rect) };
                read.then_some(Window {
                    owner: number(&entry, owner)? as i32,
                    layer: number(&entry, layer)? as i32,
                    area: DesktopArea {
                        x: rect.origin.x,
                        y: rect.origin.y,
                        width: rect.size.width,
                        height: rect.size.height,
                    },
                })
            })
            .collect()
    }
}

#[cfg(target_os = "windows")]
mod native {
    use super::DesktopArea;
    use windows::Win32::{
        Foundation::RECT,
        Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
        System::Threading::GetCurrentProcessId,
        UI::WindowsAndMessaging::{
            GWL_STYLE, GetClassNameW, GetForegroundWindow, GetShellWindow, GetWindowLongPtrW,
            GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, WS_CAPTION,
            WS_MAXIMIZE,
        },
    };

    pub(super) fn wants(display: DesktopArea) -> bool {
        // SAFETY: every call only reads a window that may be gone by then, which it
        // reports, and writes into live storage of the size it is told.
        unsafe {
            let window = GetForegroundWindow();
            if window.is_invalid()
                || window == GetShellWindow()
                || !IsWindowVisible(window).as_bool()
                || IsIconic(window).as_bool()
            {
                return false;
            }
            let mut process = 0;
            GetWindowThreadProcessId(window, Some(&mut process));
            if process == GetCurrentProcessId() {
                return false;
            }
            let mut cloaked = 0_u32;
            let read = DwmGetWindowAttribute(
                window,
                DWMWA_CLOAKED,
                std::ptr::from_mut(&mut cloaked).cast(),
                size_of::<u32>() as u32,
            );
            if read.is_ok() && cloaked != 0 {
                return false;
            }
            let mut class = [0_u16; 64];
            let length = usize::try_from(GetClassNameW(window, &mut class)).unwrap_or_default();
            if super::is_shell(&String::from_utf16_lossy(&class[..length])) {
                return false;
            }
            // A maximized window with a title covers the display too where the taskbar hides.
            let style = GetWindowLongPtrW(window, GWL_STYLE) as u32;
            let titled = style & WS_CAPTION.0 == WS_CAPTION.0;
            if titled && style & WS_MAXIMIZE.0 != 0 {
                return false;
            }
            let mut rect = RECT::default();
            let area = GetWindowRect(window, &mut rect).ok().map(|()| DesktopArea {
                x: f64::from(rect.left),
                y: f64::from(rect.top),
                width: f64::from(rect.right) - f64::from(rect.left),
                height: f64::from(rect.bottom) - f64::from(rect.top),
            });
            area.and_then(|area| area.gap_above(display))
                .is_some_and(|gap| gap <= 1.0)
        }
    }
}

/// The desktop and the taskbars, which cover a display without being in the way.
#[cfg(any(target_os = "windows", test))]
fn is_shell(class: &str) -> bool {
    matches!(
        class,
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISPLAY: DesktopArea = area(1512.0, 0.0, 1512.0, 982.0);

    const fn area(x: f64, y: f64, width: f64, height: f64) -> DesktopArea {
        DesktopArea {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn only_what_reaches_every_edge_covers_a_display() {
        assert_eq!(DISPLAY.gap_above(DISPLAY), Some(0.0));
        let beyond = area(1504.0, -8.0, 1528.0, 998.0);
        assert_eq!(beyond.gap_above(DISPLAY), Some(0.0));
        let below_the_housing = area(1512.0, 33.0, 1512.0, 949.0);
        assert_eq!(below_the_housing.gap_above(DISPLAY), Some(33.0));
        for smaller in [
            area(1512.0, 0.0, 1512.0, 940.0),
            area(1560.0, 0.0, 1464.0, 982.0),
            area(1512.0, 0.0, 1400.0, 982.0),
            area(0.0, 0.0, 1512.0, 982.0),
        ] {
            assert_eq!(smaller.gap_above(DISPLAY), None, "{smaller:?}");
        }
        assert!(is_shell("Progman") && !is_shell("Chrome_WidgetWin_1"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_video_is_in_the_way_only_when_its_own_program_fills_the_display() {
        use native::{Holder, Window, plays_on};
        let window = |owner, layer, area| Window { owner, layer, area };
        let holder = |process| Holder {
            process,
            on_behalf_of: None,
        };
        let own = |holder: Holder, owner| holder.process == owner;
        let plays =
            |windows: &[Window], holders: &[Holder]| plays_on(DISPLAY, windows, holders, own);
        let below = area(1512.0, 33.0, 1512.0, 949.0);
        let menu_bar = window(1, 24, area(1512.0, 0.0, 1512.0, 33.0));

        assert!(plays(&[window(7, 0, DISPLAY)], &[holder(7)]));
        // Full screen beside a camera housing, and only zoomed in the same place.
        assert!(plays(&[window(7, 0, below)], &[holder(7)]));
        assert!(!plays(&[menu_bar, window(7, 0, below)], &[holder(7)]));
        // As listed by macOS 27 for a full-screen video in a browser.
        let strip = window(1, 25, area(1512.0, 0.0, 1512.0, 33.0));
        let item = window(1, 25, area(2900.0, 0.0, 40.0, 33.0));
        assert!(plays(&[strip, menu_bar, window(7, 0, below)], &[holder(7)]));
        assert!(!plays(&[item, menu_bar, window(7, 0, below)], &[holder(7)]));
        // The menu bar may be on another display.
        let elsewhere = window(1, 24, area(0.0, 0.0, 1512.0, 33.0));
        assert!(plays(&[elsewhere, window(7, 0, below)], &[holder(7)]));
        // Somebody else keeps the display awake, nobody does, or it is an overlay.
        assert!(!plays(&[window(7, 0, DISPLAY)], &[holder(8)]));
        assert!(!plays(&[window(7, 0, DISPLAY)], &[]));
        assert!(!plays(&[window(7, 25, DISPLAY)], &[holder(7)]));
        // On the display beside it.
        let other = area(0.0, 0.0, 1512.0, 982.0);
        assert!(!plays(&[window(7, 0, other)], &[holder(7)]));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn helpers_belong_to_the_application_around_them() {
        use native::is_inside_bundle;
        let browser = "/Applications/Browser.app/Contents/MacOS/Browser";
        let helper =
            "/Applications/Browser.app/Contents/Frameworks/Helper.app/Contents/MacOS/Helper";
        assert!(is_inside_bundle(helper, browser));
        assert!(!is_inside_bundle("/usr/bin/caffeinate", browser));
        assert!(!is_inside_bundle(browser, "/usr/local/bin/player"));
    }

    /// The real lists can be read, whatever is in them.
    #[test]
    fn asking_about_no_display_finds_nothing() {
        assert!(!full_screen_wants(area(-90_000.0, -90_000.0, 10.0, 10.0)));
    }
}
