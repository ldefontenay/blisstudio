//! Drafts: what was typed in a window that makes or writes something, kept
//! when it is closed without sending, or when Suno refuses, until it is used
//! or cleared (log entry 27, item 3 and Q4). They live in a plain file,
//! `drafts.json`, in BlisStudio's own folder, and nowhere else.
//!
//! A window calls [`open`] once its boxes are filled, which puts a draft back
//! if there is one; [`keep`] as it closes; and [`clear`] from its Clear
//! button. [`used`] is called once Suno has made what was sent.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::create::{check, checked, chosen, item};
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
    /// Words typed.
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
    /// Everything as it is the first time: no words, and each setting at
    /// its default (test-milestone-16, step 3). The ticks on by default.
    Defaults(&'static [i32]),
    /// The words the window starts with, such as the song's own style, and
    /// each setting at its default. The ticks on by default.
    Own(&'static [i32]),
    /// All that the window starts with, such as the song's own lyrics.
    Back,
}

type Boxes = BTreeMap<i32, String>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Draft {
    /// Which window, and for which song, such as "cover:<id>".
    key: String,
    /// Sent to Suno, which has not made it yet.
    #[serde(default)]
    sent: bool,
    /// Which sending that was, so that one song being made does not take
    /// away the words sent for the next.
    #[serde(default)]
    stamp: u64,
    boxes: Boxes,
}

struct Open {
    hwnd: isize,
    key: String,
    fields: Vec<Field>,
    clear: Clear,
    /// What the boxes held before any draft was put back.
    start: Boxes,
    /// What Clear leaves in them.
    blank: Boxes,
    /// Clear has been used.
    cleared: bool,
}

thread_local! {
    static DRAFTS: RefCell<Option<Vec<Draft>>> = const { RefCell::new(None) };
    /// The windows open now, each over the one before.
    static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) };
    /// The last window to close was left with no words in it.
    static EMPTIED: Cell<bool> = const { Cell::new(false) };
    /// Clear was used in the last window to close.
    static CLEARED: Cell<bool> = const { Cell::new(false) };
    /// How many drafts have been sent.
    static STAMP: Cell<u64> = const { Cell::new(0) };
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
    let stamp = if sent {
        STAMP.with(|s| s.replace(s.get() + 1)) + 1
    } else {
        0
    };
    d.push(Draft {
        key: key.into(),
        sent,
        stamp,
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
    let own = !matches!(o.clear, Clear::Defaults(_));
    if empty || (own && (same || *now == o.blank)) {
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

/// What Clear leaves in the boxes of a window that starts with `start`.
/// `first`: the first choice of a combo box, which is its default.
fn blank(fields: &[Field], start: &Boxes, how: Clear, first: impl Fn(i32) -> String) -> Boxes {
    let (on, own) = match how {
        Clear::Defaults(on) => (on, false),
        Clear::Own(on) => (on, true),
        Clear::Back => return start.clone(),
    };
    fields
        .iter()
        .map(|&f| {
            let v = match f {
                Field::Words(id) if own => start.get(&id).cloned().unwrap_or_default(),
                Field::Words(_) | Field::Number(_) => String::new(),
                Field::Tick(id) => if on.contains(&id) { "yes" } else { "no" }.into(),
                Field::Pick(id) => first(id),
            };
            (f.id(), v)
        })
        .collect()
}

/// The words of a combo box's first line.
fn first_choice(hwnd: HWND, id: i32) -> String {
    unsafe {
        let combo = item(hwnd, id);
        let n = SendMessageW(combo, CB_GETLBTEXTLEN, Some(WPARAM(0)), None).0;
        if n <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; n as usize + 1];
        SendMessageW(
            combo,
            CB_GETLBTEXT,
            Some(WPARAM(0)),
            Some(LPARAM(buf.as_mut_ptr() as isize)),
        );
        String::from_utf16_lossy(&buf[..n as usize])
    }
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
    CLEARED.with(|c| c.set(false));
    let blank = blank(fields, &start, clear, |id| first_choice(hwnd, id));
    OPEN.with(|o| {
        o.borrow_mut().push(Open {
            hwnd: hwnd.0 as isize,
            key: key.into(),
            fields: fields.to_vec(),
            clear,
            start,
            blank,
            cleared: false,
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
/// Suno now, and is kept until Suno has made it.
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
    CLEARED.with(|c| c.set(o.cleared));
    change(|d| {
        let had = d.iter().find(|x| x.key == o.key);
        match closing(&o, &now, had, sent) {
            Closing::Forget => d.retain(|x| x.key != o.key),
            Closing::Leave => {}
            Closing::Store => put(d, &o.key, sent, now),
        }
    });
}

/// The Clear button: asks, then puts the window back as [`Clear`] says, and
/// forgets the draft. `place`: the workspace box, and its default, which is
/// not part of a draft. `after` is done before focus moves, as to show the
/// boxes for the mode now chosen.
pub fn clear(hwnd: HWND, place: Option<(i32, usize)>, after: impl FnOnce()) {
    let Some((key, fields, how, blank)) = OPEN.with(|o| {
        o.borrow()
            .iter()
            .rfind(|o| o.hwnd == hwnd.0 as isize)
            .map(|o| (o.key.clone(), o.fields.clone(), o.clear, o.blank.clone()))
    }) else {
        return;
    };
    let elsewhere = place.is_some_and(|(id, at)| unsafe { chosen(hwnd, id) } != at);
    if read(hwnd, &fields) == blank && !elsewhere {
        crate::announce::say(hwnd, "There is nothing to clear.");
        return;
    }
    let settings = fields.iter().any(|f| !matches!(f, Field::Words(_)));
    let question = match how {
        Clear::Defaults(_) if settings => {
            "Clear this window? The words you typed go, and every setting goes back to its default."
        }
        Clear::Defaults(_) => {
            "Clear the words you typed in this window? They cannot be brought back."
        }
        Clear::Own(_) => {
            "Clear your changes in this window? The words you typed go, and every setting goes back to its default."
        }
        Clear::Back => {
            "Clear your changes in this window, and go back to how it started? They cannot be brought back."
        }
    };
    if !crate::message::ask(hwnd, question, "&Clear them", "&Keep them", false) {
        crate::announce::say(hwnd, "Nothing cleared.");
        return;
    }
    write(hwnd, &fields, &blank);
    if let Some((id, at)) = place {
        unsafe {
            SendMessageW(item(hwnd, id), CB_SETCURSEL, Some(WPARAM(at)), None);
        }
    }
    OPEN.with(|o| {
        if let Some(o) = o
            .borrow_mut()
            .iter_mut()
            .rfind(|o| o.hwnd == hwnd.0 as isize)
        {
            o.cleared = true;
        }
    });
    change(|d| d.retain(|x| x.key != key));
    after();
    // The first box shown to type words in.
    if let Some(id) = fields.iter().find_map(|f| match f {
        Field::Words(id) if unsafe { IsWindowVisible(item(hwnd, *id)) }.as_bool() => Some(*id),
        _ => None,
    }) {
        focus(hwnd, id);
    }
    crate::announce::say(hwnd, "Cleared.");
}

/// What names the draft of `key` just sent, for [`used`].
pub fn ticket(key: &str) -> String {
    let stamp = with(|d| {
        d.iter()
            .find(|x| x.key == key && x.sent)
            .map_or(0, |x| x.stamp)
    });
    format!("{key}\n{stamp}")
}

/// What was sent has been made: its draft is no longer needed. One changed,
/// or sent again, since then stays.
pub fn used(ticket: &str) {
    let (key, stamp) = ticket.split_once('\n').unwrap_or((ticket, "0"));
    let stamp: u64 = stamp.parse().unwrap_or(0);
    change(|d| d.retain(|x| x.key != key || !x.sent || x.stamp != stamp));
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

/// Clear was used in the last window to close, so the settings last used
/// must not come back into it.
pub fn cleared() -> bool {
    CLEARED.with(|c| c.get())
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
            blank: blank(&[Field::Words(1), Field::Number(2)], &start, clear, |_| {
                String::new()
            }),
            start,
            cleared: false,
        }
    }

    fn draft(sent: bool, boxes: Boxes) -> Draft {
        Draft {
            key: "k".into(),
            sent,
            stamp: 0,
            boxes,
        }
    }

    #[test]
    fn clear_leaves_the_defaults_or_the_songs_own_words() {
        let fields = [
            Field::Words(1),
            Field::Number(2),
            Field::Tick(3),
            Field::Tick(4),
            Field::Pick(5),
        ];
        let start = BTreeMap::from(
            [(1, "jazz"), (2, "40"), (3, "no"), (4, "yes"), (5, "v6")].map(|(k, v)| (k, v.into())),
        );
        let left = |how| {
            blank(&fields, &start, how, |_| "Default".into())
                .into_values()
                .collect::<Vec<_>>()
        };
        assert_eq!(
            left(Clear::Defaults(&[3])),
            ["", "", "yes", "no", "Default"]
        );
        assert_eq!(left(Clear::Own(&[3])), ["jazz", "", "yes", "no", "Default"]);
        assert_eq!(left(Clear::Back), ["jazz", "40", "no", "yes", "v6"]);
    }

    #[test]
    fn a_window_cleared_to_its_defaults_has_no_draft() {
        let w = window(Clear::Own(&[]), boxes("jazz", "40"));
        assert_eq!(
            closing(&w, &boxes("jazz", ""), None, false),
            Closing::Forget
        );
        assert_eq!(
            closing(&w, &boxes("jazz", "50"), None, false),
            Closing::Store
        );
    }

    #[test]
    fn a_song_made_takes_away_only_its_own_words() {
        let mut d = Vec::new();
        put(&mut d, "k", true, boxes("one", ""));
        let first = d[0].stamp;
        put(&mut d, "k", true, boxes("two", ""));
        assert_ne!(first, d[0].stamp);
        assert_eq!(d.len(), 1);
    }

    #[test]
    fn what_was_typed_is_stored_when_a_window_closes() {
        let w = window(Clear::Defaults(&[]), boxes("", ""));
        assert_eq!(closing(&w, &boxes("la", ""), None, false), Closing::Store);
        assert_eq!(closing(&w, &boxes("", "60"), None, false), Closing::Forget);
        // Sent, it is kept even if it is the last one made, unchanged.
        let again = window(Clear::Defaults(&[]), boxes("la", ""));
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
        let w = window(Clear::Defaults(&[]), boxes("", ""));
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

/// The real windows, opened and closed by a timer of the test's own: they
/// come up on the screen for a moment, so it is run by hand:
/// `cargo test drafts_in -- --ignored`, with `BLISSTUDIO_DATA` set to a
/// scratch folder's full path. Nothing is sent.
#[cfg(test)]
mod window_tests {
    use super::*;
    use std::cell::RefCell;

    type Step = Box<dyn FnOnce(HWND)>;

    thread_local! {
        static STEPS: RefCell<Vec<Step>> = const { RefCell::new(Vec::new()) };
    }

    unsafe extern "system" fn next(_: HWND, _: u32, id: usize, _: u32) {
        let Some(h) = OPEN.with(|o| o.borrow().last().map(|o| HWND(o.hwnd as *mut _))) else {
            return;
        };
        // Not shown yet, on a slow start: the timer comes again.
        if !unsafe { IsWindowVisible(h) }.as_bool() {
            return;
        }
        unsafe {
            let _ = KillTimer(None, id);
        }
        let step = STEPS.with(|s| s.borrow_mut().pop());
        if let Some(step) = step {
            step(h);
        }
    }

    /// Does `step` to the next window, once it is open.
    fn then(step: impl FnOnce(HWND) + 'static) {
        STEPS.with(|s| s.borrow_mut().push(Box::new(step)));
        unsafe {
            SetTimer(None, 0, 300, Some(next));
        }
    }

    fn press(h: HWND, id: i32) {
        unsafe {
            SendMessageW(h, WM_COMMAND, Some(WPARAM(id as usize)), None);
        }
    }

    #[test]
    #[ignore]
    fn drafts_in_the_new_song_window() {
        assert!(std::env::var_os("BLISSTUDIO_DATA").is_some());
        unsafe {
            let icc = windows::Win32::UI::Controls::INITCOMMONCONTROLSEX {
                dwSize: 8,
                dwICC: windows::Win32::UI::Controls::ICC_STANDARD_CLASSES,
            };
            let _ = windows::Win32::UI::Controls::InitCommonControlsEx(&icc);
        }
        forget_all();
        let (custom, lyrics, length) = (1101, 1105, 1114);
        let ask = |start: &crate::create::Request| {
            crate::create::ask(HWND::default(), start, &Default::default(), &[], None)
        };
        let new = crate::create::Request::default();
        // Lyrics typed, with a length Suno would refuse, then Escape.
        then(move |h| {
            unsafe {
                check(h, 1100, false);
                check(h, custom, true);
            }
            press(h, custom);
            set_text(h, lyrics, "La la\nla");
            set_text(h, length, "soon");
            press(h, IDCANCEL.0);
        });
        assert!(ask(&new).is_none());
        assert!(has("create") && path().is_file());
        // As after closing BlisStudio: read from the file again.
        DRAFTS.with(|d| *d.borrow_mut() = None);
        then(move |h| {
            assert_eq!(get_text(h, lyrics), "La la\nla");
            assert_eq!(get_text(h, length), "soon");
            assert!(unsafe { IsWindowVisible(item(h, lyrics)) }.as_bool());
            set_text(h, length, "60");
            press(h, IDOK.0);
        });
        let sent = ask(&new).unwrap();
        assert!(sent.custom);
        assert_eq!((sent.lyrics.as_str(), sent.length), ("La la\nla", Some(60)));
        // Kept until Suno has made it. Sent twice, only the last counts.
        let first = ticket("create");
        then(move |h| press(h, IDOK.0));
        assert!(ask(&new).is_some());
        used(&first);
        assert!(has("create"));
        used(&ticket("create"));
        assert!(!has("create") && !path().is_file());
        // A song made again has a draft of its own, and only if changed.
        let again = crate::create::Request {
            again: Some("s1".into()),
            ..sent
        };
        then(|h| press(h, IDCANCEL.0));
        assert!(ask(&again).is_none());
        assert!(!any());
        then(move |h| {
            set_text(h, lyrics, "Oh oh");
            press(h, IDCANCEL.0);
        });
        assert!(ask(&again).is_none());
        assert!(has("again:s1") && !has("create"));
        forget_all();
    }

    unsafe extern "system" fn agree(_: HWND, _: u32, id: usize, _: u32) {
        unsafe {
            let _ = KillTimer(None, id);
            // The question is the window in front of this thread's.
            let q = windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow();
            // The button itself: Enter alone would give the safe answer.
            let yes = item(q, IDOK.0);
            SendMessageW(
                q,
                WM_COMMAND,
                Some(WPARAM(IDOK.0 as usize)),
                Some(LPARAM(yes.0 as isize)),
            );
        }
    }

    #[test]
    #[ignore]
    fn drafts_are_cleared_by_the_button() {
        assert!(std::env::var_os("BLISSTUDIO_DATA").is_some());
        forget_all();
        let last = crate::create::Request {
            custom: true,
            lyrics: "La la".into(),
            weirdness: Some(40),
            max_mode: true,
            ..Default::default()
        };
        then(|h| {
            unsafe {
                SetTimer(None, 0, 500, Some(agree));
            }
            press(h, IDC_CLEAR);
            // Everything at its default, in Simple, on the description.
            assert_eq!(get_text(h, 1105) + &get_text(h, 1120), "");
            assert!(unsafe { checked(h, 1100) && !checked(h, 1101) && !checked(h, 1127) });
            assert!(unsafe { IsWindowVisible(item(h, 1103)) }.as_bool());
            let on = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetFocus() };
            assert_eq!(on, unsafe { item(h, 1103) });
            press(h, IDCANCEL.0);
        });
        let asked = crate::create::ask(HWND::default(), &last, &Default::default(), &[], None);
        assert!(asked.is_none() && cleared() && !any());
    }

    #[test]
    #[ignore]
    fn drafts_in_the_other_windows() {
        assert!(std::env::var_os("BLISSTUDIO_DATA").is_some());
        forget_all();
        let none = HWND::default();
        // Edit the song's text: starts from the draft, not the song's own.
        then(|h| {
            set_text(h, 1361, "new words");
            press(h, IDCANCEL.0);
        });
        assert!(crate::songedit::ask(none, "s1", "Rain", "old words").is_none());
        then(|h| {
            assert_eq!(get_text(h, 1361), "new words");
            press(h, IDOK.0);
        });
        let c = crate::songedit::ask(none, "s1", "Rain", "old words").unwrap();
        assert_eq!(c.lyrics.as_deref(), Some("new words"));
        // A comment.
        then(|h| {
            set_text(h, 1351, "Lovely");
            press(h, IDCANCEL.0);
        });
        assert!(crate::comments::show(none, "s1", "t", "None.", true).is_none());
        then(|h| {
            assert_eq!(get_text(h, 1351), "Lovely");
            press(h, IDCANCEL.0);
        });
        assert!(crate::comments::show(none, "s1", "t", "None.", false).is_none());
        // Speech and a sound effect.
        then(|h| {
            set_text(h, 1323, "Hello");
            press(h, IDCANCEL.0);
        });
        let speech = || crate::extras::ask_speech(none, Default::default(), &[], &[], None, None);
        assert!(speech().is_none());
        then(|h| press(h, IDOK.0));
        assert_eq!(speech().unwrap().words, "Hello");
        then(|h| {
            set_text(h, 1301, "Rain");
            press(h, IDCANCEL.0);
        });
        let effect = || crate::extras::ask_effect(none, Default::default(), None);
        assert!(effect().is_none());
        then(|h| press(h, IDOK.0));
        assert_eq!(effect().unwrap().description, "Rain");
        // An extension: a time from the Play window wins over the draft's.
        let extend = |at| {
            let r = crate::remix::Remix {
                kind: crate::remix::Kind::Extend,
                source: crate::remix::Source {
                    id: "s1".into(),
                    name: "Rain".into(),
                    duration: 100.0,
                    ..Default::default()
                },
                at,
                ..Default::default()
            };
            crate::remix::ask(none, r, &[], &Default::default(), &[], None)
        };
        then(|h| {
            set_text(h, 1209, "More words");
            set_text(h, 1206, "0:30");
            press(h, IDCANCEL.0);
        });
        assert!(extend(None).is_none());
        then(|h| {
            assert_eq!(get_text(h, 1206), "0:30");
            press(h, IDCANCEL.0);
        });
        assert!(extend(None).is_none());
        then(|h| press(h, IDOK.0));
        let r = extend(Some(50.0)).unwrap();
        assert_eq!((r.lyrics.as_str(), r.at), ("More words", Some(50.0)));
        forget_all();
    }
}
