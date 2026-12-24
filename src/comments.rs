//! The comments window: a song's comments to read with the arrows, and a
//! box to write one's own, posted with Enter or the Post button (log entry
//! 22, from entry 21, Q2: "both reading and writing in the same window
//! would be best").

// Written for Rust 2021, where an unsafe fn's body is unsafe throughout.
#![allow(unsafe_op_in_unsafe_fn)]

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

use crate::drafts::{self, Field};
use crate::wide;

const IDD_COMMENTS: u16 = 134;
const IDC_C_TEXT: i32 = 1350;
const IDC_C_WRITE: i32 = 1351;

/// The longest comment taken. suno.com's own box says how long it allows
/// when posting, and BlisStudio says so if it is shorter.
pub const LONGEST: usize = 500;

/// The name of the draft of a comment on the song `id`.
pub fn draft_key(id: &str) -> String {
    format!("comment:{id}")
}

struct Shown {
    key: String,
    title: Vec<u16>,
    body: Vec<u16>,
    write: bool,
    posted: Option<String>,
}

/// Shows the comments on the song `id`, with any draft in the box to write in. Focus starts on
/// the comments, or in the box when `write` is true. Gives the words to
/// post, if the user chose Post; None if the window was closed.
pub fn show(owner: HWND, id: &str, title: &str, text: &str, write: bool) -> Option<String> {
    let mut shown = Shown {
        key: draft_key(id),
        title: wide(title),
        // Edit controls want CRLF; a bare newline is read as a stray character.
        body: wide(&text.replace("\r\n", "\n").replace('\n', "\r\n")),
        write,
        posted: None,
    };
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        DialogBoxParamW(
            Some(instance.into()),
            PCWSTR(IDD_COMMENTS as usize as *const u16),
            Some(owner),
            Some(proc),
            LPARAM(&mut shown as *mut Shown as isize),
        );
    }
    shown.posted
}

unsafe fn item(hwnd: HWND, id: i32) -> Option<HWND> {
    GetDlgItem(Some(hwnd), id).ok()
}

unsafe fn text_of(edit: HWND) -> String {
    let len = GetWindowTextLengthW(edit).max(0) as usize;
    let mut buf = vec![0u16; len + 1];
    let n = GetWindowTextW(edit, &mut buf).max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// Focus on the comments, at their start, or in the box, at its end.
unsafe fn focus_first(hwnd: HWND, write: bool) {
    let first = if write { IDC_C_WRITE } else { IDC_C_TEXT };
    if let Some(edit) = item(hwnd, first) {
        let _ = SetFocus(Some(edit));
        // Reading starts at the top; writing at the end of any draft.
        let at = if write { usize::MAX } else { 0 };
        SendMessageW(edit, EM_SETSEL, Some(WPARAM(at)), Some(LPARAM(at as isize)));
        SendMessageW(edit, EM_SCROLLCARET, None, None);
    }
}

/// Focus again, once the window is shown (test-milestone-12, step 1: focus
/// was found in the box to write in).
const WM_REFOCUS: u32 = WM_APP + 1;

unsafe extern "system" fn proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    match message {
        WM_INITDIALOG => {
            let shown = &mut *(lparam.0 as *mut Shown);
            let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, lparam.0);
            let _ = SetWindowTextW(hwnd, PCWSTR(shown.title.as_ptr()));
            let _ = SetDlgItemTextW(hwnd, IDC_C_TEXT, PCWSTR(shown.body.as_ptr()));
            if let Some(box_) = item(hwnd, IDC_C_WRITE) {
                SendMessageW(box_, EM_LIMITTEXT, Some(WPARAM(LONGEST)), None);
            }
            drafts::open(
                hwnd,
                &shown.key,
                &[Field::Words(IDC_C_WRITE)],
                drafts::Clear::Defaults(&[]),
            );
            focus_first(hwnd, shown.write);
            let _ = PostMessageW(Some(hwnd), WM_REFOCUS, WPARAM(0), LPARAM(0));
            0 // focus set
        }
        WM_REFOCUS => {
            let shown = &*(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Shown);
            focus_first(hwnd, shown.write);
            1
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let shown = &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Shown);
            if id == drafts::IDC_CLEAR {
                drafts::clear(hwnd, None, || {});
                return 1;
            }
            if id == IDCANCEL.0 {
                drafts::keep(hwnd, false);
                let _ = EndDialog(hwnd, 0);
                return 1;
            }
            if id == IDOK.0 {
                let (Some(box_), Some(read)) = (item(hwnd, IDC_C_WRITE), item(hwnd, IDC_C_TEXT))
                else {
                    return 1;
                };
                // Enter while reading the comments does nothing: only the
                // box, or the Post button itself, posts.
                if GetFocus() == read {
                    return 1;
                }
                let words = text_of(box_).trim().to_string();
                if words.is_empty() {
                    let _ = SetFocus(Some(box_));
                    crate::announce::say(box_, "Type your comment here first, then press Enter.");
                    return 1;
                }
                shown.posted = Some(words);
                drafts::keep(hwnd, true);
                let _ = EndDialog(hwnd, 1);
                return 1;
            }
            0
        }
        _ => 0,
    }
}

const EM_SETSEL: u32 = 0x00B1;
const EM_SCROLLCARET: u32 = 0x00B7;
const EM_LIMITTEXT: u32 = 0x00C5;
