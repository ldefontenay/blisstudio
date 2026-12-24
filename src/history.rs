//! The prompt history: the last 50 things sent to Suno from New song, in a
//! list opened from that window, to put one back in it (log entry 29, Q1).
//! A plain file on this computer, as the drafts are, forgotten on signing out.

// Written for Rust 2021, where an unsafe fn's body is unsafe throughout.
#![allow(unsafe_op_in_unsafe_fn)]

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

use crate::create::Request;
use crate::ui::focus;
use crate::{message, wide};

const IDD_HISTORY: u16 = 138;
const IDC_H_LIST: i32 = 1390;
const IDC_H_DELETE: i32 = 1391;
const IDC_H_CLEAR: i32 = 1392;

/// Copy, in the context menu only.
const IDM_H_COPY: i32 = 1393;

const MOST: usize = 50;
/// The Delete key, as WM_VKEYTOITEM gives it.
const VK_DEL: u16 = 0x2E;
const VK_C: u16 = b'C' as u16;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    /// The day it was sent, such as "2026-12-24".
    day: String,
    request: Request,
}

fn path() -> PathBuf {
    crate::config::roaming_dir().join("history.json")
}

fn load() -> Vec<Entry> {
    std::fs::read(path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save(all: &[Entry]) {
    if all.is_empty() {
        let _ = std::fs::remove_file(path());
    } else if let Ok(bytes) = serde_json::to_vec_pretty(all) {
        let _ = std::fs::create_dir_all(crate::config::roaming_dir());
        let _ = crate::config::write_atomically(&path(), &bytes);
    }
}

/// `request` first in `all`, once only, and no more than fifty kept.
fn put(all: &mut Vec<Entry>, day: String, request: &Request) {
    // The workspace follows the list shown, and what it was made again
    // from is over.
    let request = Request {
        workspace: None,
        again: None,
        ..request.clone()
    };
    all.retain(|e| e.request != request);
    all.insert(0, Entry { day, request });
    all.truncate(MOST);
}

/// New song sent `request`.
pub fn add(request: &Request) {
    let t = unsafe { GetLocalTime() };
    let day = format!("{}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay);
    let mut all = load();
    put(&mut all, day, request);
    save(&all);
}

pub fn any() -> bool {
    !load().is_empty()
}

pub fn forget() {
    save(&[]);
}

/// The entry's line in the list: what tells it from the others comes first.
fn line(e: &Entry) -> String {
    let r = &e.request;
    let first = |text: &str, most: usize| {
        let words: Vec<&str> = text.split_whitespace().collect();
        let more = if words.len() > most { "..." } else { "" };
        format!("{}{more}", words[..words.len().min(most)].join(" "))
    };
    let mut parts = Vec::new();
    if !r.title.trim().is_empty() {
        parts.push(first(&r.title, 12));
    }
    if r.custom {
        if parts.is_empty() && !r.lyrics.trim().is_empty() {
            // The first line sung, not a section tag.
            let sung = r
                .lyrics
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with('['))
                .unwrap_or_default();
            parts.push(first(sung, 12));
        }
        parts.push(first(&r.style, 12));
    } else {
        parts.push(first(&r.description, 20));
    }
    if r.instrumental {
        parts.push("instrumental".into());
    }
    parts.push(if r.custom { "Custom" } else { "Simple" }.into());
    parts.push(crate::suno::date(&e.day));
    parts.retain(|p| !p.is_empty());
    parts.join(", ")
}

/// The prompt as text, for the clipboard: the description, or the title,
/// style and lyrics, each named.
fn text(r: &Request) -> String {
    if !r.custom {
        return r.description.trim().to_string();
    }
    let mut parts = Vec::new();
    for (what, words) in [
        ("Title: ", &r.title),
        ("Style: ", &r.style),
        ("Styles to avoid: ", &r.avoid),
        ("Lyrics:\n", &r.lyrics),
    ] {
        if !words.trim().is_empty() {
            parts.push(format!("{what}{}", words.trim()));
        }
    }
    parts.join("\n").replace("\r\n", "\n").replace('\n', "\r\n")
}

struct Shown {
    all: Vec<Entry>,
    pick: Option<Request>,
}

/// The window, over New song: the request to put back, if one was chosen.
pub fn show(owner: HWND) -> Option<Request> {
    let mut shown = Shown {
        all: load(),
        pick: None,
    };
    if shown.all.is_empty() {
        crate::announce::say(
            owner,
            "The prompt history is empty. What you send with Create is kept here from now on.",
        );
        return None;
    }
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        DialogBoxParamW(
            Some(instance.into()),
            PCWSTR(IDD_HISTORY as usize as *const u16),
            Some(owner),
            Some(proc),
            LPARAM(&mut shown as *mut Shown as isize),
        );
    }
    shown.pick
}

unsafe fn list(hwnd: HWND) -> HWND {
    GetDlgItem(Some(hwnd), IDC_H_LIST).unwrap_or_default()
}

unsafe fn fill(hwnd: HWND, all: &[Entry], at: usize) {
    let lb = list(hwnd);
    SendMessageW(lb, LB_RESETCONTENT, None, None);
    for e in all {
        let w = wide(&line(e));
        SendMessageW(lb, LB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
    }
    SendMessageW(lb, LB_SETCURSEL, Some(WPARAM(at)), None);
}

/// The context menu of the prompt chosen: at it, from the keyboard, or
/// under the mouse, which chooses it first (milestone 18 test).
unsafe fn context_menu(hwnd: HWND, at: LPARAM) {
    let lb = list(hwnd);
    let mut point = POINT {
        x: (at.0 & 0xFFFF) as i16 as i32,
        y: ((at.0 >> 16) & 0xFFFF) as i16 as i32,
    };
    if (point.x, point.y) == (-1, -1) {
        let i = SendMessageW(lb, LB_GETCURSEL, None, None).0.max(0) as usize;
        let mut r = RECT::default();
        SendMessageW(
            lb,
            LB_GETITEMRECT,
            Some(WPARAM(i)),
            Some(LPARAM(&mut r as *mut RECT as isize)),
        );
        point = POINT {
            x: r.left + 8,
            y: r.bottom,
        };
        let _ = ClientToScreen(lb, &mut point);
    } else {
        let mut p = point;
        let _ = ScreenToClient(lb, &mut p);
        let hit = SendMessageW(
            lb,
            LB_ITEMFROMPOINT,
            None,
            Some(LPARAM(((p.y as isize) << 16) | (p.x as isize & 0xFFFF))),
        )
        .0;
        if (hit >> 16) & 0xFFFF == 0 {
            SendMessageW(
                lb,
                LB_SETCURSEL,
                Some(WPARAM((hit & 0xFFFF) as usize)),
                None,
            );
        }
    }
    let Ok(menu) = CreatePopupMenu() else { return };
    for (id, words) in [
        (IDOK.0, "&Use this prompt\tEnter"),
        (IDM_H_COPY, "&Copy to clipboard\tCtrl+C"),
        (IDC_H_DELETE, "&Delete\tDelete"),
    ] {
        let w = wide(words);
        let _ = AppendMenuW(menu, MF_STRING, id as usize, PCWSTR(w.as_ptr()));
    }
    let _ = TrackPopupMenu(menu, TPM_LEFTALIGN, point.x, point.y, None, hwnd, None);
    let _ = DestroyMenu(menu);
}

/// Takes the chosen one out of the history.
unsafe fn delete(hwnd: HWND, shown: &mut Shown) {
    let at = SendMessageW(list(hwnd), LB_GETCURSEL, None, None).0;
    let Some(at) = usize::try_from(at).ok().filter(|&i| i < shown.all.len()) else {
        return;
    };
    shown.all.remove(at);
    save(&shown.all);
    if shown.all.is_empty() {
        let _ = EndDialog(hwnd, 0);
        crate::announce::say(hwnd, "Deleted. The prompt history is empty now.");
        return;
    }
    fill(hwnd, &shown.all, at.min(shown.all.len() - 1));
    focus(hwnd, IDC_H_LIST);
    crate::announce::say(hwnd, "Deleted from the history.");
}

unsafe extern "system" fn proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    match message {
        WM_INITDIALOG => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, lparam.0);
            let shown = &*(lparam.0 as *const Shown);
            fill(hwnd, &shown.all, 0);
            focus(hwnd, IDC_H_LIST);
            0
        }
        WM_CONTEXTMENU if HWND(wparam.0 as _) == list(hwnd) => {
            context_menu(hwnd, lparam);
            1
        }
        WM_VKEYTOITEM => {
            let key = (wparam.0 & 0xFFFF) as u16;
            let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
            let does = match key {
                VK_DEL if !ctrl => Some(IDC_H_DELETE),
                VK_C if ctrl => Some(IDM_H_COPY),
                _ => None,
            };
            if let Some(id) = does {
                let _ = PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(id as usize), LPARAM(0));
                return -2;
            }
            // -1: the list does what it always does with the key.
            -1
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let code = (wparam.0 >> 16) as u32;
            let shown = &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Shown);
            if id == IDCANCEL.0 {
                let _ = EndDialog(hwnd, 0);
                return 1;
            }
            if id == IDC_H_DELETE {
                delete(hwnd, shown);
                return 1;
            }
            if id == IDM_H_COPY {
                let at = SendMessageW(list(hwnd), LB_GETCURSEL, None, None).0;
                if let Some(e) = usize::try_from(at).ok().and_then(|i| shown.all.get(i)) {
                    let words = text(&e.request);
                    crate::announce::say(
                        hwnd,
                        if words.is_empty() {
                            "This prompt has no words to copy: only settings."
                        } else if crate::ui::copy(hwnd, &words) {
                            "Copied."
                        } else {
                            "Windows would not let BlisStudio use the clipboard. Try again."
                        },
                    );
                }
                return 1;
            }
            if id == IDC_H_CLEAR {
                if message::ask(
                    hwnd,
                    "Delete the whole prompt history? Your songs are not touched.",
                    "&Delete it all",
                    "&Keep it",
                    false,
                ) {
                    forget();
                    let _ = EndDialog(hwnd, 0);
                    crate::announce::say(hwnd, "Prompt history deleted.");
                } else {
                    focus(hwnd, IDC_H_LIST);
                }
                return 1;
            }
            if id == IDOK.0 || (id == IDC_H_LIST && code == LBN_DBLCLK) {
                let at = SendMessageW(list(hwnd), LB_GETCURSEL, None, None).0;
                if let Some(e) = usize::try_from(at).ok().and_then(|i| shown.all.get(i)) {
                    shown.pick = Some(e.request.clone());
                    let _ = EndDialog(hwnd, 1);
                }
                return 1;
            }
            0
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn simple(words: &str) -> Request {
        Request {
            description: words.into(),
            ..Default::default()
        }
    }

    #[test]
    fn newest_first_once_each_and_fifty_at_most() {
        let mut all = Vec::new();
        for i in 0..60 {
            put(&mut all, "2026-12-24".into(), &simple(&format!("song {i}")));
        }
        assert_eq!(all.len(), MOST);
        put(&mut all, "2026-12-25".into(), &simple("song 30"));
        assert_eq!(all.len(), MOST);
        assert_eq!(all[0].day, "2026-12-25");
        assert_eq!(all[1].request.description, "song 59");
        // As written to the file and read back.
        let text = serde_json::to_string(&all).unwrap();
        assert_eq!(serde_json::from_str::<Vec<Entry>>(&text).unwrap(), all);
    }

    #[test]
    fn a_line_says_what_tells_it_apart() {
        let e = |request| Entry {
            day: "2026-12-24".into(),
            request,
        };
        assert_eq!(
            line(&e(simple("a gentle folk song"))),
            "a gentle folk song, Simple, 24 December 2026"
        );
        let r = Request {
            custom: true,
            lyrics: "[Verse]\nThe tide is out\nand so am I".into(),
            style: "folk, warm".into(),
            ..Default::default()
        };
        assert_eq!(
            line(&e(r.clone())),
            "The tide is out, folk, warm, Custom, 24 December 2026"
        );
        let r = Request {
            title: "Low tide".into(),
            ..r
        };
        assert_eq!(
            text(&r),
            "Title: Low tide\r\nStyle: folk, warm\r\nLyrics:\r\n[Verse]\r\nThe tide is out\r\nand so am I"
        );
        assert_eq!(
            line(&e(r)),
            "Low tide, folk, warm, Custom, 24 December 2026"
        );
    }
}
