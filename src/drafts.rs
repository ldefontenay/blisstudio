//! Drafts: what was typed in a window that makes or writes something, kept
//! when it is closed without sending, or when Suno refuses, until it is used
//! or cleared (log entry 27, item 3 and Q4). They live in a plain file,
//! `drafts.json`, in BlisStudio's own folder, and nowhere else.
//!
//! A window calls [`open`] once its boxes are filled, which puts a draft back
//! if there is one; [`keep`] as it closes; and [`clear`] from its Clear
//! button. [`used`] is called once Suno has taken what was sent.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::create::{check, checked, item};
use crate::ui::{focus, get_text, set_text};

/// The Clear button's ID, in every window that has one.
pub const IDC_CLEAR: i32 = 1099;

/// The most drafts kept; the oldest go first.
const MOST: usize = 50;

/// How long after a window opens its draft is spoken of, in milliseconds:
/// after the screen reader has begun on the window itself.
const TELL_MS: u32 = 700;

/// A box whose content is part of a draft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// Words typed, which Clear empties.
    Words(i32),
    /// A setting typed, such as a length.
    Number(i32),
    /// A check box or radio button.
    Tick(i32),
    /// A combo box, kept by the words of its choice.
    Pick(i32),
}

impl Field {
    fn id(self) -> i32 {
        match self {
            Field::Words(i) | Field::Number(i) | Field::Tick(i) | Field::Pick(i) => i,
        }
    }
}

/// What Clear leaves in the boxes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clear {
    /// No words; the settings stay.
    Empty,
    /// What the window starts with, such as the song's own lyrics.
    Back,
}

type Boxes = BTreeMap<i32, String>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Draft {
    /// Which window, and for which song, such as "cover:<id>".
    key: String,
    /// Sent to Suno, which has not said yet whether it takes it.
    #[serde(default)]
    sent: bool,
    boxes: Boxes,
}

struct Open {
    hwnd: isize,
    key: String,
    fields: Vec<Field>,
    clear: Clear,
    /// What the boxes held before any draft was put back.
    start: Boxes,
}

thread_local! {
    static DRAFTS: RefCell<Option<Vec<Draft>>> = const { RefCell::new(None) };
    /// The windows open now, each over the one before.
    static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) };
    /// The last window to close was left with no words in it.
    static EMPTIED: Cell<bool> = const { Cell::new(false) };
}

fn path() -> std::path::PathBuf {
    crate::config::roaming_dir().join("drafts.json")
}

/// The drafts, read from the file the first time.
fn with<R>(f: impl FnOnce(&mut Vec<Draft>) -> R) -> R {
    DRAFTS.with(|d| {
        let mut d = d.borrow_mut();
        f(d.get_or_insert_with(|| {
            std::fs::read(path())
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default()
        }))
    })
}

/// Changes the drafts, then writes the file if they are different. Writing
/// can fail, as on a full disk: they are then kept until BlisStudio closes.
fn change(f: impl FnOnce(&mut Vec<Draft>)) {
    with(|d| {
        let before = d.clone();
        f(d);
        if *d == before {
            return;
        }
        if d.is_empty() {
            let _ = std::fs::remove_file(path());
        } else if let Ok(bytes) = serde_json::to_vec_pretty(d) {
            let _ = std::fs::create_dir_all(crate::config::roaming_dir());
            let _ = crate::config::write_atomically(&path(), &bytes);
        }
    });
}

/// Puts `boxes` in the drafts as the newest for `key`.
fn put(d: &mut Vec<Draft>, key: &str, sent: bool, boxes: Boxes) {
    d.retain(|x| x.key != key);
    d.push(Draft {
        key: key.into(),
        sent,
        boxes,
    });
    if d.len() > MOST {
        d.remove(0);
    }
}

/// What to do with a window's boxes as it closes.
#[derive(Debug, PartialEq)]
enum Closing {
    /// Nothing worth keeping: any draft goes.
    Forget,
    /// Any draft stays as it is.
    Leave,
    Store,
}

fn closing(o: &Open, now: &Boxes, had: Option<&Draft>, sent: bool) -> Closing {
    let empty = no_words(&o.fields, now);
    let same = *now == o.start;
    if empty || (o.clear == Clear::Back && same) {
        return Closing::Forget;
    }
    match had {
        // On its way to Suno already, and not changed since.
        Some(d) if d.boxes == *now && !sent => Closing::Leave,
        // Nothing was typed: what is there came from the last one made.
        None if same && !sent => Closing::Leave,
        _ => Closing::Store,
    }
}

fn no_words(fields: &[Field], boxes: &Boxes) -> bool {
    fields.iter().all(|f| {
        !matches!(f, Field::Words(_)) || boxes.get(&f.id()).is_none_or(|t| t.trim().is_empty())
    })
}

fn read(hwnd: HWND, fields: &[Field]) -> Boxes {
    fields
        .iter()
        .map(|&f| {
            let v = match f {
                Field::Words(id) | Field::Number(id) | Field::Pick(id) => get_text(hwnd, id),
                Field::Tick(id) => if unsafe { checked(hwnd, id) } {
                    "yes"
                } else {
                    "no"
                }
                .into(),
            };
            (f.id(), v)
        })
        .collect()
}

fn write(hwnd: HWND, fields: &[Field], boxes: &Boxes) {
    for &f in fields {
        let Some(v) = boxes.get(&f.id()) else {
            continue;
        };
        match f {
            Field::Words(id) | Field::Number(id) => set_text(hwnd, id, v),
            Field::Tick(id) => unsafe { check(hwnd, id, v == "yes") },
            // One no longer offered leaves the box as it is.
            Field::Pick(id) => unsafe {
                let t = crate::wide(v);
                let combo = item(hwnd, id);
                let at = SendMessageW(
                    combo,
                    CB_FINDSTRINGEXACT,
                    Some(WPARAM(usize::MAX)),
                    Some(LPARAM(t.as_ptr() as isize)),
                )
                .0;
                if at >= 0 {
                    SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(at as usize)), None);
                }
            },
        }
    }
}

/// The window's boxes are filled: a draft for `key`, if there is one, is put
/// back in them, and this said.
pub fn open(hwnd: HWND, key: &str, fields: &[Field], clear: Clear) {
    let start = read(hwnd, fields);
    let draft = with(|d| d.iter().find(|x| x.key == key).cloned());
    if let Some(d) = &draft
        && d.boxes != start
    {
        write(hwnd, fields, &d.boxes);
        unsafe {
            SetTimer(None, 0, TELL_MS, Some(tell));
        }
    }
    EMPTIED.with(|e| e.set(false));
    OPEN.with(|o| {
        o.borrow_mut().push(Open {
            hwnd: hwnd.0 as isize,
            key: key.into(),
            fields: fields.to_vec(),
            clear,
            start,
        })
    });
}

unsafe extern "system" fn tell(_: HWND, _: u32, id: usize, _: u32) {
    unsafe {
        let _ = KillTimer(None, id);
    }
    if let Some(h) = OPEN.with(|o| o.borrow().last().map(|o| o.hwnd)) {
        crate::announce::say(
            HWND(h as *mut _),
            "What you typed last time is back. Alt+E clears it.",
        );
    }
}

/// The window is closing: what is in its boxes is kept. `sent`: it goes to
/// Suno now, and is kept until Suno takes it.
pub fn keep(hwnd: HWND, sent: bool) {
    let Some(o) = OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let at = o.iter().rposition(|o| o.hwnd == hwnd.0 as isize)?;
        Some(o.remove(at))
    }) else {
        return;
    };
    let now = read(hwnd, &o.fields);
    EMPTIED.with(|e| e.set(no_words(&o.fields, &now)));
    change(|d| {
        let had = d.iter().find(|x| x.key == o.key);
        match closing(&o, &now, had, sent) {
            Closing::Forget => d.retain(|x| x.key != o.key),
            Closing::Leave => {}
            Closing::Store => put(d, &o.key, sent, now),
        }
    });
}

/// The Clear button: asks, then empties the boxes, or puts back what the
/// window starts with, and forgets the draft.
pub fn clear(hwnd: HWND) {
    let Some((key, fields, how, start)) = OPEN.with(|o| {
        o.borrow()
            .iter()
            .rfind(|o| o.hwnd == hwnd.0 as isize)
            .map(|o| (o.key.clone(), o.fields.clone(), o.clear, o.start.clone()))
    }) else {
        return;
    };
    let now = read(hwnd, &fields);
    let nothing = match how {
        Clear::Empty => no_words(&fields, &now),
        Clear::Back => now == start,
    };
    if nothing {
        crate::announce::say(hwnd, "There is nothing to clear.");
        return;
    }
    let (question, yes) = match how {
        Clear::Empty => (
            "Clear the words you typed in this window? They cannot be brought back.",
            "&Clear them",
        ),
        Clear::Back => (
            "Clear your changes in this window, and go back to how it started? They cannot be brought back.",
            "&Clear them",
        ),
    };
    if !crate::message::ask(hwnd, question, yes, "&Keep them", false) {
        crate::announce::say(hwnd, "Nothing cleared.");
        return;
    }
    match how {
        Clear::Empty => {
            for f in &fields {
                if let Field::Words(id) = f {
                    set_text(hwnd, *id, "");
                }
            }
        }
        Clear::Back => write(hwnd, &fields, &start),
    }
    change(|d| d.retain(|x| x.key != key));
    // The first box shown to type words in.
    if let Some(id) = fields.iter().find_map(|f| match f {
        Field::Words(id) if unsafe { IsWindowVisible(item(hwnd, *id)) }.as_bool() => Some(*id),
        _ => None,
    }) {
        focus(hwnd, id);
    }
    crate::announce::say(hwnd, "Cleared.");
}

/// Suno has taken what was sent: its draft is no longer needed. One changed
/// since it was sent stays.
pub fn used(key: &str) {
    change(|d| d.retain(|x| x.key != key || !x.sent));
}

/// Whether there is a draft for `key`.
pub fn has(key: &str) -> bool {
    with(|d| d.iter().any(|x| x.key == key))
}

/// Whether there are any at all.
pub fn any() -> bool {
    with(|d| !d.is_empty())
}

/// The last window to close was left with no words in it, so what was last
/// made must not come back into it either.
pub fn emptied() -> bool {
    EMPTIED.with(|e| e.get())
}

/// Signing out: the next account starts with none.
pub fn forget_all() {
    change(Vec::clear);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxes(words: &str, length: &str) -> Boxes {
        BTreeMap::from([(1, words.into()), (2, length.into())])
    }

    fn window(clear: Clear, start: Boxes) -> Open {
        Open {
            hwnd: 0,
            key: "k".into(),
            fields: vec![Field::Words(1), Field::Number(2)],
            clear,
            start,
        }
    }

    fn draft(sent: bool, boxes: Boxes) -> Draft {
        Draft {
            key: "k".into(),
            sent,
            boxes,
        }
    }

    #[test]
    fn what_was_typed_is_stored_when_a_window_closes() {
        let w = window(Clear::Empty, boxes("", ""));
        assert_eq!(closing(&w, &boxes("la", ""), None, false), Closing::Store);
        assert_eq!(closing(&w, &boxes("", "60"), None, false), Closing::Forget);
        // Sent, it is kept even if it is the last one made, unchanged.
        let again = window(Clear::Empty, boxes("la", ""));
        assert_eq!(
            closing(&again, &boxes("la", ""), None, true),
            Closing::Store
        );
        assert_eq!(
            closing(&again, &boxes("la", ""), None, false),
            Closing::Leave
        );
    }

    #[test]
    fn a_window_that_starts_with_the_songs_words_keeps_only_changes() {
        let w = window(Clear::Back, boxes("own words", ""));
        assert_eq!(
            closing(&w, &boxes("own words", ""), None, false),
            Closing::Forget
        );
        assert_eq!(
            closing(&w, &boxes("new words", ""), None, false),
            Closing::Store
        );
    }

    #[test]
    fn a_draft_on_its_way_to_suno_stays_marked_as_sent() {
        let w = window(Clear::Empty, boxes("", ""));
        let d = draft(true, boxes("la", ""));
        assert_eq!(
            closing(&w, &boxes("la", ""), Some(&d), false),
            Closing::Leave
        );
        assert_eq!(
            closing(&w, &boxes("la la", ""), Some(&d), false),
            Closing::Store
        );
    }

    #[test]
    fn the_oldest_drafts_go_first() {
        let mut d = Vec::new();
        for i in 0..MOST + 5 {
            put(&mut d, &format!("k{i}"), false, boxes("la", ""));
        }
        put(&mut d, "k10", true, boxes("oh", ""));
        assert_eq!(d.len(), MOST);
        assert_eq!(d[0].key, "k5");
        assert_eq!(d.last().unwrap().boxes, boxes("oh", ""));
        assert_eq!(d.iter().filter(|x| x.key == "k10").count(), 1);
    }

    #[test]
    fn drafts_read_back_from_their_file() {
        let d = vec![draft(false, boxes("la\nla \"x\"", "60"))];
        let bytes = serde_json::to_vec(&d).unwrap();
        assert_eq!(serde_json::from_slice::<Vec<Draft>>(&bytes).unwrap(), d);
    }
}
