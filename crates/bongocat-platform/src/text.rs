//! One line of text, drawn by the operating system.
//!
//! The system picks a font that has the characters, whatever script they are in,
//! which is why none is bundled.

/// Draw `text` in white on nothing, as straight-alpha RGBA rows from the top. What
/// does not fit ends in an ellipsis; `align` shares out the room that is left, from
/// `0` for text on the left to `1` for text on the right.
///
/// `None` means that the system could not draw it. The text belongs to the user, so
/// nothing here reports it.
pub fn draw_text_line(
    text: &str,
    width: u32,
    height: u32,
    font_size: f32,
    align: f32,
) -> Option<Vec<u8>> {
    if text.is_empty() || width == 0 || height == 0 || width > 4096 || height > 4096 {
        return None;
    }
    let coverage = platform::coverage(text, width as usize, height as usize, font_size, align)?;
    Some(
        coverage
            .into_iter()
            .flat_map(|alpha| [255, 255, 255, alpha])
            .collect(),
    )
}

#[cfg(target_os = "macos")]
mod platform {
    use objc2_core_foundation::{CFAttributedString, CFDictionary, CFString, CFType};
    use objc2_core_graphics::{CGBitmapContextCreate, CGContext, CGImageAlphaInfo};
    use objc2_core_text::{
        CTFont, CTFontUIFontType, CTLine, CTLineTruncationType, kCTFontAttributeName,
    };
    use std::ptr;

    /// The font of the agents' names, which are part of the cat's picture.
    const FONT: &str = "Arial Rounded MT Bold";

    pub(super) fn coverage(
        text: &str,
        width: usize,
        height: usize,
        font_size: f32,
        align: f32,
    ) -> Option<Vec<u8>> {
        let size = f64::from(font_size);
        let rounded = || {
            // SAFETY: a null matrix means the identity.
            unsafe { CTFont::with_name(&CFString::from_str(FONT), size, ptr::null()) }
        };
        let font = if text.is_ascii() {
            rounded()
        } else {
            // For other scripts the system finds a bold companion only to its own font.
            // SAFETY: no language means the user's.
            unsafe {
                CTFont::new_ui_font_for_language(CTFontUIFontType::EmphasizedSystem, size, None)
            }
            .unwrap_or_else(rounded)
        };
        // SAFETY: a constant string of the framework.
        let font_key = unsafe { kCTFontAttributeName };
        let attributes =
            CFDictionary::<CFString, CFType>::from_slices(&[font_key], &[font.as_ref()]);
        let line = |text: &str| {
            // SAFETY: the dictionary maps the font attribute to a font.
            let text = unsafe {
                CFAttributedString::new(
                    None,
                    Some(&CFString::from_str(text)),
                    Some(attributes.as_opaque()),
                )
            }?;
            // SAFETY: the attributes are the ones described above.
            Some(unsafe { CTLine::with_attributed_string(&text) })
        };
        // SAFETY: both lines are alive.
        let line = unsafe {
            line(text)?.truncated_line(
                width as f64,
                CTLineTruncationType::End,
                Some(&*line("\u{2026}")?),
            )
        }?;

        let mut pixels = vec![0_u8; width * height];
        // SAFETY: the buffer holds `height` rows of `width` one-byte pixels, which is
        // what is described, and outlives the context that is dropped below.
        let context = unsafe {
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                width,
                height,
                8,
                width,
                None,
                CGImageAlphaInfo::Only.0,
            )
        }?;
        // SAFETY: null pointers are allowed and mean that the value is not wanted.
        let (advance, ascent, descent) = unsafe {
            let advance =
                line.typographic_bounds(ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
            (advance, font.ascent(), font.descent())
        };
        CGContext::set_text_position(
            Some(&context),
            ((width as f64 - advance) * f64::from(align)).max(0.0),
            (height as f64 - ascent - descent) / 2.0 + descent,
        );
        // SAFETY: the line and the context are alive.
        unsafe { line.draw(&context) };
        CGContext::flush(Some(&context));
        drop(context);
        Some(pixels)
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use std::{ptr, slice};
    use windows::{
        Win32::{
            Foundation::{COLORREF, RECT, SIZE},
            Graphics::Gdi::{
                ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS,
                CreateCompatibleDC, CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS,
                DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, FW_BOLD,
                GdiFlush, GetTextExtentExPointW, GetTextExtentPoint32W, HDC, HGDIOBJ,
                OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
            },
        },
        core::{PCWSTR, w},
    };

    /// A memory device context and what is selected into it.
    struct Canvas {
        context: HDC,
        objects: Vec<HGDIOBJ>,
    }

    impl Canvas {
        fn select(&mut self, object: HGDIOBJ) {
            self.objects.push(object);
            // SAFETY: both handles are owned by this canvas.
            unsafe { SelectObject(self.context, object) };
        }
    }

    impl Drop for Canvas {
        fn drop(&mut self) {
            // SAFETY: the context goes first, so nothing is selected any more when the
            // objects go, and nothing uses either after this.
            unsafe {
                let _ = DeleteDC(self.context);
                for object in &self.objects {
                    let _ = DeleteObject(*object);
                }
            }
        }
    }

    pub(super) fn coverage(
        text: &str,
        width: usize,
        height: usize,
        font_size: f32,
        align: f32,
    ) -> Option<Vec<u8>> {
        let (columns, rows) = (i32::try_from(width).ok()?, i32::try_from(height).ok()?);
        // SAFETY: no arguments but an absent context.
        let context = unsafe { CreateCompatibleDC(None) };
        if context.is_invalid() {
            return None;
        }
        let mut canvas = Canvas {
            context,
            objects: Vec::new(),
        };
        // SAFETY: only constants and numbers are passed. GDI links the font to others
        // for the characters it lacks.
        let font = unsafe {
            CreateFontW(
                -(font_size.round() as i32),
                0,
                0,
                0,
                FW_BOLD.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                0,
                w!("Segoe UI"),
            )
        };
        if font.is_invalid() {
            return None;
        }
        canvas.select(font.into());

        let description = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: columns,
                // Negative: rows from the top.
                biHeight: -rows,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = ptr::null_mut();
        // SAFETY: the description and the pointer are valid for the call.
        let bitmap = unsafe {
            CreateDIBSection(
                None,
                &raw const description,
                DIB_RGB_COLORS,
                &raw mut bits,
                None,
                0,
            )
        }
        .ok()?;
        canvas.select(bitmap.into());
        if bits.is_null() {
            return None;
        }

        let mut line = fitting(context, text, columns);
        let room = (columns - measure(context, &line)).max(0);
        let mut area = RECT {
            left: (room as f32 * align) as i32,
            top: 0,
            right: columns,
            bottom: rows,
        };
        // SAFETY: the context is alive with the bitmap selected, and flushing ends the
        // drawing before the pixels are read. The bitmap has `width * height` pixels
        // of four bytes, zeroed by the system, and outlives the slice.
        unsafe {
            SetBkMode(context, TRANSPARENT);
            SetTextColor(context, COLORREF(0x00ff_ffff));
            DrawTextW(
                context,
                &mut line,
                &raw mut area,
                DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
            );
            let _ = GdiFlush();
            let pixels = slice::from_raw_parts(bits.cast::<[u8; 4]>(), width * height);
            // White on black: every channel holds the coverage.
            Some(pixels.iter().map(|pixel| pixel[1]).collect())
        }
    }

    fn measure(context: HDC, text: &[u16]) -> i32 {
        let mut size = SIZE::default();
        // SAFETY: the callers' context is alive and the size writable.
        let _ = unsafe { GetTextExtentPoint32W(context, text, &raw mut size) };
        size.cx
    }

    /// `DT_END_ELLIPSIS` would write three dots.
    fn fitting(context: HDC, text: &str, width: i32) -> Vec<u16> {
        let mut line: Vec<u16> = text.encode_utf16().collect();
        if measure(context, &line) <= width {
            return line;
        }
        let ellipsis = 0x2026;
        let mut size = SIZE::default();
        let mut fits = 0;
        // SAFETY: the text is as long as stated and the outputs are writable.
        let _ = unsafe {
            GetTextExtentExPointW(
                context,
                PCWSTR(line.as_ptr()),
                line.len() as i32,
                width - measure(context, &[ellipsis]),
                Some(&raw mut fits),
                None,
                &raw mut size,
            )
        };
        line.truncate(usize::try_from(fits).unwrap_or(0));
        // Not in the middle of a character outside the basic plane.
        if line
            .last()
            .is_some_and(|unit| (0xd800..0xdc00).contains(unit))
        {
            line.pop();
        }
        line.push(ellipsis);
        line
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: u32 = 332;
    const HEIGHT: u32 = 56;

    /// The first and last column with ink.
    fn ink(text: &str, align: f32) -> (u32, u32) {
        let pixels = draw_text_line(text, WIDTH, HEIGHT, 42.0, align).expect("drawn");
        assert_eq!(pixels.len(), (WIDTH * HEIGHT * 4) as usize);
        let columns: Vec<u32> = (0..WIDTH)
            .filter(|x| (0..HEIGHT).any(|y| pixels[((y * WIDTH + x) * 4 + 3) as usize] > 40))
            .collect();
        (columns[0], columns[columns.len() - 1])
    }

    #[test]
    fn text_in_any_script_is_placed_and_fits() {
        for text in [
            "app",
            "고양이",
            "子猫",
            "ねこ",
            "a very long project name",
            "아주아주 긴 프로젝트 이름",
        ] {
            let (left, right) = ink(text, 0.5);
            assert!(
                left.abs_diff(WIDTH - 1 - right) < 24,
                "{text}: {left}..{right}"
            );
        }
        let (left, right) = ink("app", 0.0);
        assert!(left < 12 && right < WIDTH / 2);
        let (left, right) = ink("app", 1.0);
        assert!(left > WIDTH / 2 && right > WIDTH - 12);
    }

    #[test]
    fn different_text_looks_different_and_nothing_is_refused() {
        let draw = |text| draw_text_line(text, WIDTH, HEIGHT, 42.0, 0.5);
        assert_ne!(
            draw("고"),
            draw("양"),
            "both would be the same box without a font"
        );
        assert_eq!(draw(""), None);
        assert_eq!(draw_text_line("a", 0, HEIGHT, 42.0, 0.5), None);
    }
}
