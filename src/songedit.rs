//! Song, Edit the song's text: its title, lyrics and the description on its
//! suno.com page, through Suno's `audio-edit` (log entry 23). Free.

// Written for Rust 2021, where an unsafe fn's body is unsafe throughout.
#![allow(unsafe_op_in_unsafe_fn)]

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

use crate::drafts::{self, Field};
use crate::wide;

const IDD_EDIT_SONG: u16 = 135;
const IDC_E_TITLE: i32 = 1360;
const IDC_E_LYRICS: i32 = 1361;
const IDC_E_CAPTION: i32 = 1362;

/// What changed; None where nothing did.
#[derive(Debug, Default, PartialEq)]
pub struct Changes {
    pub title: Option<String>,
    pub lyrics: Option<String>,
    pub caption: Option<String>,
}

impl Changes {
    pub fn none(&self) -> bool {
        self.title.is_none() && self.lyrics.is_none() && self.caption.is_none()
    }
}

/// The name of the draft for the song `id`.
pub fn draft_key(id: &str) -> String {
    format!("edit:{id}")
}

struct Shown {
    key: String,
    title: String,
    lyrics: String,
    changes: Option<Changes>,
}

/// Asks for the new title, lyrics and description, starting from the
/// song's own, or from a draft of them. None if the window was closed.
pub fn ask(owner: HWND, id: &str, title: &str, lyrics: &str) -> Option<Changes> {
    let mut shown = Shown {
        key: draft_key(id),
        title: title.to_string(),
        lyrics: lyrics.to_string(),
        changes: None,
    };
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        DialogBoxParamW(
            Some(instance.into()),
            PCWSTR(IDD_EDIT_SONG as usize as *const u16),
            Some(owner),
            Some(proc),
            LPARAM(&mut shown as *mut Shown as isize),
        );
    }
    shown.changes
}

/// Lyrics as an edit control wants them, with CRLF.
fn crlf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// What is changed, given what was there and what is now in the boxes.
pub fn changes(
    was_title: &str,
    was_lyrics: &str,
    title: &str,
    lyrics: &str,
    caption: &str,
) -> Changes {
    let title = title.trim();
    let lyrics = lyrics.replace("\r\n", "\n");
    let caption = caption.trim();
    Changes {
        title: (title != was_title.trim()).then(|| title.to_string()),
        lyrics: (lyrics.trim() != was_lyrics.replace("\r\n", "\n").trim())
            .then(|| lyrics.trim().to_string()),
        caption: (!caption.is_empty()).then(|| caption.to_string()),
    }
}

unsafe fn text_of(hwnd: HWND, id: i32) -> String {
    let Ok(edit) = GetDlgItem(Some(hwnd), id) else {
        return String::new();
    };
    let len = GetWindowTextLengthW(edit).max(0) as usize;
    let mut buf = vec![0u16; len + 1];
    let n = GetWindowTextW(edit, &mut buf).max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// Says what is wrong, and puts focus where it is.
unsafe fn refuse(hwnd: HWND, id: i32, said: &str) {
    if let Ok(edit) = GetDlgItem(Some(hwnd), id) {
        let _ = SetFocus(Some(edit));
        crate::announce::say(edit, said);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    match message {
        WM_INITDIALOG => {
            let shown = &*(lparam.0 as *const Shown);
            let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, lparam.0);
            let title = wide(&shown.title);
            let lyrics = wide(&crlf(&shown.lyrics));
            let _ = SetDlgItemTextW(hwnd, IDC_E_TITLE, PCWSTR(title.as_ptr()));
            let _ = SetDlgItemTextW(hwnd, IDC_E_LYRICS, PCWSTR(lyrics.as_ptr()));
            if let Ok(edit) = GetDlgItem(Some(hwnd), IDC_E_LYRICS) {
                crate::lyricskeys::attach(edit);
            }
            if let Ok(caption) = GetDlgItem(Some(hwnd), IDC_E_CAPTION) {
                SendMessageW(caption, EM_LIMITTEXT, Some(WPARAM(500)), None);
            }
            drafts::open(
                hwnd,
                &shown.key,
                &[
                    Field::Words(IDC_E_TITLE),
                    Field::Words(IDC_E_LYRICS),
                    Field::Words(IDC_E_CAPTION),
                ],
                drafts::Clear::Back,
            );
            1 // the dialog puts focus on the title, with it all selected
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
                let title = text_of(hwnd, IDC_E_TITLE);
                if title.trim().is_empty() {
                    refuse(
                        hwnd,
                        IDC_E_TITLE,
                        "Type a title for the song, then press Enter.",
                    );
                    return 1;
                }
                let c = changes(
                    &shown.title,
                    &shown.lyrics,
                    &title,
                    &text_of(hwnd, IDC_E_LYRICS),
                    &text_of(hwnd, IDC_E_CAPTION),
                );
                shown.changes = Some(c);
                drafts::keep(hwnd, true);
                let _ = EndDialog(hwnd, 1);
                return 1;
            }
            0
        }
        _ => 0,
    }
}

const EM_LIMITTEXT: u32 = 0x00C5;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_changed_is_sent() {
        let c = changes("Rain", "a\nb", " Rain ", "a\r\nb", "");
        assert!(c.none());
        let c = changes("Rain", "a\nb", "Snow", "a\r\nb\r\nc", "Made in a storm");
        assert_eq!(c.title.as_deref(), Some("Snow"));
        assert_eq!(c.lyrics.as_deref(), Some("a\nb\nc"));
        assert_eq!(c.caption.as_deref(), Some("Made in a storm"));
    }
}
