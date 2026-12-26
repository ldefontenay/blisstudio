//! Keys for writing lyrics, in every lyrics box (log entry 24, from entry
//! 23, idea 2): Ctrl+T offers the section tags Suno reads, such as [Verse]
//! and [Chorus], and puts the one chosen on a line of its own; Ctrl+Shift+T
//! says which section the cursor is in, and which line of it.

// Written for Rust 2021, where an unsafe fn's body is unsafe throughout.
#![allow(unsafe_op_in_unsafe_fn)]

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

// Edit control messages, which the windows crate keeps under Controls.
const EM_SETSEL: u32 = 0x00B1;
const EM_REPLACESEL: u32 = 0x00C2;
const EM_GETSEL: u32 = 0x00B0;

/// The tags offered, as Suno writes them, with each one's menu words.
const TAGS: [(&str, &str); 9] = [
    ("[Intro]", "&Intro"),
    ("[Verse]", "&Verse"),
    ("[Pre-Chorus]", "&Pre-chorus"),
    ("[Chorus]", "&Chorus"),
    ("[Bridge]", "&Bridge"),
    ("[Hook]", "&Hook"),
    ("[Instrumental]", "Ins&trumental break"),
    ("[Outro]", "&Outro"),
    ("[End]", "&End"),
];

/// The box's own menu, as Windows gives any text box, with the lyrics' keys
/// after it (milestone 19 test: context menus teach the keys).
const M_UNDO: i32 = 1;
const M_CUT: i32 = 2;
const M_COPY: i32 = 3;
const M_PASTE: i32 = 4;
const M_ALL: i32 = 5;
const M_TAG: i32 = 6;
const M_WHERE: i32 = 7;

unsafe fn context_menu(edit: HWND, at: LPARAM) {
    let mut point = crate::ui::menu_point(at);
    if at.0 as i32 == -1 {
        let mut p = POINT::default();
        let _ = GetCaretPos(&mut p);
        let _ = ClientToScreen(edit, &mut p);
        p.y += 16;
        point = p;
    }
    let id = crate::ui::popup(
        edit,
        point,
        &[
            (M_TAG, "&Add a section tag, such as Verse...\tCtrl+T", false),
            (M_WHERE, "&Which section am I in?\tCtrl+Shift+T", false),
            (0, "", false),
            (M_UNDO, "&Undo\tCtrl+Z", false),
            (M_CUT, "Cu&t\tCtrl+X", false),
            (M_COPY, "&Copy\tCtrl+C", false),
            (M_PASTE, "&Paste\tCtrl+V", false),
            (M_ALL, "&Select all\tCtrl+A", false),
        ],
    );
    let send = |message: u32| {
        SendMessageW(edit, message, None, None);
    };
    match id {
        M_TAG => offer_tags(edit),
        M_WHERE => say_where(edit),
        M_UNDO => send(WM_UNDO),
        M_CUT => send(WM_CUT),
        M_COPY => send(WM_COPY),
        M_PASTE => send(WM_PASTE),
        M_ALL => {
            SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
        _ => {}
    }
}

/// Gives the lyrics box `edit` the keys.
pub fn attach(edit: HWND) {
    unsafe {
        let _ = SetWindowSubclass(edit, Some(keys), 7, 0);
    }
}

unsafe fn down(k: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY) -> bool {
    GetKeyState(k.0 as i32) < 0
}

unsafe extern "system" fn keys(
    edit: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    let ctrl_t = wparam.0 as u8 == b'T' && down(VK_CONTROL) && !down(VK_MENU);
    if message == WM_KEYDOWN && ctrl_t {
        if down(VK_SHIFT) {
            say_where(edit);
        } else {
            offer_tags(edit);
        }
        return LRESULT(0);
    }
    if message == WM_CONTEXTMENU {
        context_menu(edit, lparam);
        return LRESULT(0);
    }
    // Ctrl+T's own character, which the box would beep at.
    if message == WM_CHAR && wparam.0 == 0x14 {
        return LRESULT(0);
    }
    DefSubclassProc(edit, message, wparam, lparam)
}

unsafe fn text_of(edit: HWND) -> String {
    let len = GetWindowTextLengthW(edit).max(0) as usize;
    let mut buf = vec![0u16; len + 1];
    let n = GetWindowTextW(edit, &mut buf).max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// Where the caret is, in the box's own characters.
unsafe fn caret(edit: HWND) -> usize {
    let mut from = 0u32;
    SendMessageW(
        edit,
        EM_GETSEL,
        Some(WPARAM(&mut from as *mut u32 as usize)),
        None,
    );
    from as usize
}

/// The line a caret at `at` is on.
#[derive(Debug, PartialEq)]
struct Line {
    /// Counted from 0.
    number: usize,
    start: usize,
    len: usize,
    last: bool,
}

/// The line at `at` in `text`, as typed: a long one the box shows on several
/// lines is still one, which the box's own messages would not say (log entry
/// 27, item 19).
fn line_at(text: &str, at: usize) -> Line {
    let units: Vec<u16> = text.encode_utf16().collect();
    let at = at.min(units.len());
    let end = |c: &u16| *c == u16::from(b'\n');
    let start = units[..at].iter().rposition(end).map_or(0, |i| i + 1);
    let next = units[at..].iter().position(end).map(|i| at + i);
    let mut stop = next.unwrap_or(units.len());
    if next.is_some() && stop > start && units[stop - 1] == u16::from(b'\r') {
        stop -= 1;
    }
    Line {
        number: units[..at].iter().filter(|c| end(c)).count(),
        start,
        len: stop - start,
        last: next.is_none(),
    }
}

unsafe fn say_where(edit: HWND) {
    let text = text_of(edit);
    let said = whereabouts(&text, line_at(&text, caret(edit)).number);
    crate::announce::say(edit, &said);
}

/// A menu of the tags at the caret; the one chosen goes on a line of its
/// own (see `placing`).
unsafe fn offer_tags(edit: HWND) {
    let Ok(menu) = CreatePopupMenu() else { return };
    for (i, (_, words)) in TAGS.iter().enumerate() {
        let w = crate::wide(words);
        let _ = AppendMenuW(menu, MF_STRING, i + 1, PCWSTR(w.as_ptr()));
    }
    let mut at = POINT::default();
    let _ = GetCaretPos(&mut at);
    let _ = ClientToScreen(edit, &mut at);
    let chosen = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_LEFTALIGN,
        at.x,
        at.y + 16,
        None,
        edit,
        None,
    )
    .0;
    let _ = DestroyMenu(menu);
    let Some((tag, _)) = (chosen as usize).checked_sub(1).and_then(|i| TAGS.get(i)) else {
        crate::announce::say(edit, "No tag added.");
        return;
    };
    // The tag has a line of its own: at the end of a line with words, on a
    // new line after it, with the caret on a fresh line below; anywhere
    // else in such a line, on a line before it; on an empty line, there.
    let from = caret(edit);
    let line = line_at(&text_of(edit), from);
    let start = line.start;
    let (at, insert) = placing(tag, line.len, from - start, line.last);
    let at = start + at;
    SendMessageW(edit, EM_SETSEL, Some(WPARAM(at)), Some(LPARAM(at as isize)));
    let w = crate::wide(&insert);
    SendMessageW(
        edit,
        EM_REPLACESEL,
        Some(WPARAM(1)),
        Some(LPARAM(w.as_ptr() as isize)),
    );
    crate::announce::say(edit, &format!("{} added.", tag.trim_matches(['[', ']'])));
}

/// Where on the caret's line `tag` goes, from the line's start, and what is
/// put there: the line is `len` long, the caret `caret` into it, and `last`
/// says whether it is the last line.
fn placing(tag: &str, len: usize, caret: usize, last: bool) -> (usize, String) {
    if len == 0 {
        (
            0,
            if last {
                format!("{tag}\r\n")
            } else {
                tag.to_string()
            },
        )
    } else if caret >= len {
        (len, format!("\r\n{tag}\r\n"))
    } else {
        (0, format!("{tag}\r\n"))
    }
}

/// Where line `line` (from 0) is: its section and its line within it, such
/// as "Chorus 2, line 3", from the tags above it.
pub fn whereabouts(text: &str, line: usize) -> String {
    let lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let line = line.min(lines.len().saturating_sub(1));
    let tag = |l: &str| {
        let l = l.trim();
        (l.starts_with('[') && l.ends_with(']') && l.len() > 2)
            .then(|| l[1..l.len() - 1].trim().to_string())
    };
    if let Some(t) = lines.get(line).and_then(|l| tag(l)) {
        let n = lines[..line]
            .iter()
            .filter(|l| tag(l).is_some_and(|x| x.eq_ignore_ascii_case(&t)))
            .count()
            + 1;
        return format!("On the tag {}.", numbered(&t, n));
    }
    let Some(top) = (0..line).rev().find(|&i| tag(lines[i]).is_some()) else {
        let words = lines[..=line]
            .iter()
            .filter(|l| !l.trim().is_empty())
            .count();
        return if lines.get(line).is_none_or(|l| l.trim().is_empty()) {
            "A blank line, before any section tag.".into()
        } else {
            format!("Line {words}, before any section tag.")
        };
    };
    let t = tag(lines[top]).unwrap_or_default();
    let n = lines[..top]
        .iter()
        .filter(|l| tag(l).is_some_and(|x| x.eq_ignore_ascii_case(&t)))
        .count()
        + 1;
    let at = lines[top + 1..=line]
        .iter()
        .filter(|l| !l.trim().is_empty())
        .count();
    if lines[line].trim().is_empty() {
        format!("A blank line, in {}.", numbered(&t, n))
    } else {
        format!("{}, line {at}.", numbered(&t, n))
    }
}

/// "Chorus", or "Chorus 2" for the second one.
fn numbered(tag: &str, n: usize) -> String {
    if n > 1 {
        format!("{tag} {n}")
    } else {
        tag.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_the_tag_on_a_line_of_its_own() {
        assert_eq!(placing("[Verse]", 0, 0, true), (0, "[Verse]\r\n".into()));
        assert_eq!(placing("[Verse]", 0, 0, false), (0, "[Verse]".into()));
        assert_eq!(
            placing("[Verse]", 5, 5, false),
            (5, "\r\n[Verse]\r\n".into())
        );
        assert_eq!(placing("[Verse]", 5, 0, false), (0, "[Verse]\r\n".into()));
        assert_eq!(placing("[Verse]", 5, 2, true), (0, "[Verse]\r\n".into()));
    }

    #[test]
    fn finds_the_line_as_typed() {
        let text = "\u{e9}t\u{e9}\r\n[Verse]\r\nA long line";
        let line = |number, start, len, last| Line {
            number,
            start,
            len,
            last,
        };
        assert_eq!(line_at(text, 0), line(0, 0, 3, false));
        assert_eq!(line_at(text, 3), line(0, 0, 3, false));
        assert_eq!(line_at(text, 5), line(1, 5, 7, false));
        assert_eq!(line_at(text, 25), line(2, 14, 11, true));
        assert_eq!(line_at("", 0), line(0, 0, 0, true));
        assert_eq!(line_at("la\r\n", 4), line(1, 4, 0, true));
    }

    #[test]
    fn says_the_section_and_line() {
        let text = "Hello\r\n[Verse]\r\nRain falls\r\nOn the roof\r\n\r\n[Chorus]\r\nLa la\r\n[Verse]\r\nSun";
        assert_eq!(whereabouts(text, 0), "Line 1, before any section tag.");
        assert_eq!(whereabouts(text, 1), "On the tag Verse.");
        assert_eq!(whereabouts(text, 3), "Verse, line 2.");
        assert_eq!(whereabouts(text, 4), "A blank line, in Verse.");
        assert_eq!(whereabouts(text, 6), "Chorus, line 1.");
        assert_eq!(whereabouts(text, 8), "Verse 2, line 1.");
        assert_eq!(whereabouts("", 0), "A blank line, before any section tag.");
    }
}
