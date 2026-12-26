//! Create, Your voices: the user's suno.com voices, and those they loved, in
//! a list (log entry 25). Suno lets apps list voices but not hear, rename,
//! publish or delete them, so a voice's own suno.com page opens for those.

// Written for Rust 2021, where an unsafe fn's body is unsafe throughout.
#![allow(unsafe_op_in_unsafe_fn)]

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

use crate::wide;

const IDD_VOICES: u16 = 136;
const IDC_V_LIST: i32 = 1370;
const IDC_V_NEW: i32 = 1371;
const IDM_V_COPY: i32 = 1372;

/// A voice, as `voices-list` gives it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Voice {
    pub id: String,
    pub name: String,
    pub description: String,
    /// The user's own, rather than one they loved.
    pub owned: bool,
    pub public: bool,
}

/// What the user chose in the window.
#[derive(Debug, PartialEq)]
pub enum Pick {
    /// Open this voice's page on suno.com.
    Open(Voice),
    /// Make a new voice, on suno.com.
    New,
}

/// The voice's line in the list.
pub fn line(v: &Voice) -> String {
    let whose = if v.owned { "yours" } else { "loved" };
    let seen = if v.public { "public" } else { "private" };
    let about = v.description.trim();
    if about.is_empty() {
        format!("{}, {whose}, {seen}.", v.name)
    } else {
        format!("{}, {whose}, {seen}. {about}", v.name)
    }
}

/// The address of the voice's own page. Only an ID goes into it.
pub fn page(v: &Voice) -> Option<String> {
    (!v.id.is_empty() && v.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .then(|| format!("https://suno.com/voice/{}", v.id))
}

struct Shown<'a> {
    voices: &'a [Voice],
    pick: Option<Pick>,
}

/// The window; what the user chose, or None if they closed it.
pub fn show(owner: HWND, voices: &[Voice]) -> Option<Pick> {
    let mut shown = Shown { voices, pick: None };
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        DialogBoxParamW(
            Some(instance.into()),
            PCWSTR(IDD_VOICES as usize as *const u16),
            Some(owner),
            Some(proc),
            LPARAM(&mut shown as *mut Shown as isize),
        );
    }
    shown.pick
}

unsafe extern "system" fn proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    match message {
        WM_INITDIALOG => {
            let shown = &*(lparam.0 as *const Shown);
            let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, lparam.0);
            let Ok(list) = GetDlgItem(Some(hwnd), IDC_V_LIST) else {
                return 1;
            };
            let lines: Vec<String> = if shown.voices.is_empty() {
                vec!["No voices yet. Make a new voice, below, to add yours.".into()]
            } else {
                shown.voices.iter().map(line).collect()
            };
            for l in &lines {
                let w = wide(l);
                SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
            }
            SendMessageW(list, LB_SETCURSEL, Some(WPARAM(0)), None);
            1 // focus on the list, the first control
        }
        // Ctrl+C in the list, as in the menu.
        WM_VKEYTOITEM => {
            use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL};
            if (wparam.0 & 0xFFFF) as u8 == b'C' && GetKeyState(VK_CONTROL.0 as i32) < 0 {
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_COMMAND,
                    WPARAM(IDM_V_COPY as usize),
                    LPARAM(0),
                );
                return -2;
            }
            -1
        }
        WM_CONTEXTMENU => {
            let Ok(list) = GetDlgItem(Some(hwnd), IDC_V_LIST) else {
                return 0;
            };
            if HWND(wparam.0 as _) != list {
                return 0;
            }
            let shown = &*(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Shown);
            let point = crate::ui::list_point(list, lparam);
            let new = (IDC_V_NEW, "&Make a new voice, on suno.com...\tAlt+M", false);
            let items = [
                (IDOK.0, "&Open its page on suno.com\tEnter", false),
                (IDM_V_COPY, "&Copy its link\tCtrl+C", false),
                (0, "", false),
                new,
            ];
            let items = if shown.voices.is_empty() {
                &items[3..]
            } else {
                &items[..]
            };
            let id = crate::ui::popup(hwnd, point, items);
            if id != 0 {
                let _ = PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(id as usize), LPARAM(0));
            }
            1
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let code = (wparam.0 >> 16) as u32;
            let shown = &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Shown);
            if id == IDCANCEL.0 {
                let _ = EndDialog(hwnd, 0);
                return 1;
            }
            if id == IDM_V_COPY {
                let at = GetDlgItem(Some(hwnd), IDC_V_LIST)
                    .map(|l| SendMessageW(l, LB_GETCURSEL, None, None).0)
                    .unwrap_or(-1);
                let voice = usize::try_from(at).ok().and_then(|i| shown.voices.get(i));
                let said = match voice.and_then(page) {
                    Some(url) if crate::ui::copy(hwnd, &url) => "Copied.",
                    Some(_) => "Windows would not let BlisStudio use the clipboard. Try again.",
                    None => "There is no voice here to copy a link to.",
                };
                crate::announce::say(hwnd, said);
                return 1;
            }
            if id == IDC_V_NEW {
                shown.pick = Some(Pick::New);
                let _ = EndDialog(hwnd, 1);
                return 1;
            }
            if id == IDOK.0 || (id == IDC_V_LIST && code == LBN_DBLCLK) {
                let at = GetDlgItem(Some(hwnd), IDC_V_LIST)
                    .map(|l| SendMessageW(l, LB_GETCURSEL, None, None).0)
                    .unwrap_or(-1);
                match usize::try_from(at).ok().and_then(|i| shown.voices.get(i)) {
                    Some(v) => {
                        shown.pick = Some(Pick::Open(v.clone()));
                        let _ = EndDialog(hwnd, 1);
                    }
                    None => {
                        if let Ok(list) = GetDlgItem(Some(hwnd), IDC_V_LIST) {
                            crate::announce::say(
                                list,
                                "There is no voice to open yet. Press Alt+M to make a new voice.",
                            );
                        }
                    }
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

    #[test]
    fn reads_a_voice() {
        let v = Voice {
            id: "a1b2c3d4-0000".into(),
            name: "My voice".into(),
            description: "Just testing.".into(),
            owned: true,
            public: false,
        };
        assert_eq!(line(&v), "My voice, yours, private. Just testing.");
        assert_eq!(page(&v).unwrap(), "https://suno.com/voice/a1b2c3d4-0000");
        let odd = Voice {
            id: "x/../y".into(),
            ..v
        };
        assert!(page(&odd).is_none());
    }
}
