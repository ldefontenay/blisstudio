//! The Create window: a new song, in simple mode (a description, and Suno
//! writes the rest) or custom mode (your own lyrics and style), with the
//! advanced settings suno.com has. Each Create makes two songs, charged to
//! the user's song credits; nothing is spent until Create is pressed.
//!
//! Every label sits just before its box, so each reads on its own. The
//! settings that do not apply to the mode chosen are hidden, so Tab never
//! reaches them. What cannot be sent is refused with what is wrong and how
//! to put it right, and focus goes to the box (accessible-windows-apps).

// Written for Rust 2021, where an unsafe fn's body is unsafe throughout.
#![allow(unsafe_op_in_unsafe_fn)]

use serde_json::{Value, json};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

use crate::drafts::{self, Field};
use crate::message;
use crate::suno::Group;
use crate::ui::{focus, get_text, set_text};

const IDD_CREATE: u16 = 120;
const IDC_C_SIMPLE: i32 = 1100;
const IDC_C_CUSTOM: i32 = 1101;
const IDC_C_DESC_LABEL: i32 = 1102;
const IDC_C_DESC: i32 = 1103;
const IDC_C_LYRICS_LABEL: i32 = 1104;
const IDC_C_LYRICS: i32 = 1105;
const IDC_C_STYLE_LABEL: i32 = 1106;
const IDC_C_STYLE: i32 = 1107;
const IDC_C_TITLE: i32 = 1109;
const IDC_C_INSTRUMENTAL: i32 = 1110;
const IDC_C_MODEL: i32 = 1112;
const IDC_C_LENGTH: i32 = 1114;
const IDC_C_AVOID_LABEL: i32 = 1115;
const IDC_C_AVOID: i32 = 1116;
const IDC_C_GENDER: i32 = 1118;
const IDC_C_WEIRD: i32 = 1120;
const IDC_C_INFLUENCE_LABEL: i32 = 1121;
const IDC_C_INFLUENCE: i32 = 1122;
const IDC_C_VARIETY_LABEL: i32 = 1123;
const IDC_C_VARIETY: i32 = 1124;
const IDC_C_WORKSPACE: i32 = 1126;
const IDC_C_MAX: i32 = 1127;
const IDC_C_CREDITS: i32 = 1128;
const IDC_C_HISTORY: i32 = 1129;

/// Shown in simple mode only, and in custom mode only.
const SIMPLE_ONLY: [i32; 2] = [IDC_C_DESC_LABEL, IDC_C_DESC];
const CUSTOM_ONLY: [i32; 11] = [
    IDC_C_LYRICS_LABEL,
    IDC_C_LYRICS,
    IDC_C_STYLE_LABEL,
    IDC_C_STYLE,
    IDC_C_AVOID_LABEL,
    IDC_C_AVOID,
    IDC_C_INFLUENCE_LABEL,
    IDC_C_INFLUENCE,
    IDC_C_VARIETY_LABEL,
    IDC_C_VARIETY,
    IDC_C_MAX,
];

/// What a draft of this window holds: all but the workspace, which follows
/// the one shown.
const DRAFTED: [Field; 15] = [
    Field::Words(IDC_C_DESC),
    Field::Words(IDC_C_LYRICS),
    Field::Words(IDC_C_STYLE),
    Field::Words(IDC_C_TITLE),
    Field::Words(IDC_C_AVOID),
    Field::Tick(IDC_C_SIMPLE),
    Field::Tick(IDC_C_CUSTOM),
    Field::Tick(IDC_C_INSTRUMENTAL),
    Field::Tick(IDC_C_MAX),
    Field::Pick(IDC_C_MODEL),
    Field::Pick(IDC_C_GENDER),
    Field::Pick(IDC_C_VARIETY),
    Field::Number(IDC_C_LENGTH),
    Field::Number(IDC_C_WEIRD),
    Field::Number(IDC_C_INFLUENCE),
];

const GENDERS: [(&str, Option<&str>); 3] = [
    ("Suno chooses", None),
    ("Male", Some("male")),
    ("Female", Some("female")),
];
/// What the Model and voice boxes offer: the plan's models, the user's own
/// custom models, and their suno.com voices (log entry 24).
#[derive(Debug, Clone, Default)]
pub struct Offer {
    pub models: Vec<String>,
    /// The user's custom models, own and shared, from suno.com.
    pub custom: Vec<Group>,
    /// The user's voices, own and loved, from suno.com.
    pub voices: Vec<Group>,
    /// The workspace shown, where new songs go unless another is chosen.
    pub home: Option<Group>,
}

/// Where a workspace box starts, after None: at `home`, if it is there.
pub(crate) fn home_line(workspaces: &[Group], home: Option<&Group>) -> usize {
    home.and_then(|h| workspaces.iter().position(|w| w.id == h.id))
        .map_or(0, |i| i + 1)
}

impl Offer {
    /// The Model box's lines, and the one to choose for `model` or
    /// `custom`.
    pub fn model_lines(&self, model: Option<&str>, custom: Option<&Group>) -> (Vec<String>, usize) {
        let mut lines = vec!["Your plan's default".to_string()];
        lines.extend(self.models.iter().cloned());
        lines.extend(self.custom.iter().map(|m| format!("Your model {}", m.name)));
        let at = match custom {
            Some(c) => self
                .custom
                .iter()
                .position(|m| m.id == c.id)
                .map_or(0, |i| 1 + self.models.len() + i),
            None => model
                .and_then(|m| self.models.iter().position(|x| x == m))
                .map_or(0, |i| i + 1),
        };
        (lines, at)
    }

    /// The Model box's line `n`: one of the plan's models, or a custom one,
    /// or neither for the plan's default.
    pub fn model_at(&self, n: usize) -> (Option<String>, Option<Group>) {
        match n.checked_sub(1) {
            None => (None, None),
            Some(i) if i < self.models.len() => (Some(self.models[i].clone()), None),
            Some(i) => (None, self.custom.get(i - self.models.len()).cloned()),
        }
    }

    /// A line for each voice.
    pub fn voice_lines(&self) -> Vec<String> {
        self.voices
            .iter()
            .map(|v| format!("Your voice {}", v.name))
            .collect()
    }

    /// Where `voice` is among the voices.
    pub fn voice_index(&self, voice: Option<&Group>) -> Option<usize> {
        voice.and_then(|v| self.voices.iter().position(|x| x.id == v.id))
    }
}

const VARIETIES: [&str; 6] = [
    "The model's default",
    "Off",
    "Normal",
    "High",
    "Extra",
    "Max",
];

/// What the user asked for. Its settings are kept while BlisStudio runs, so
/// the next Create starts from them.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Request {
    pub custom: bool,
    pub description: String,
    pub lyrics: String,
    pub style: String,
    pub title: String,
    pub instrumental: bool,
    /// None for the plan's default.
    pub model: Option<String>,
    /// One of the user's custom models, instead of `model`.
    pub custom_model: Option<Group>,
    /// Seconds; None for Suno to choose.
    pub length: Option<u32>,
    pub avoid: String,
    pub gender: Option<String>,
    /// One of the user's suno.com voices, instead of `gender`.
    pub voice: Option<Group>,
    /// Percent, 0 to 100; None for the default.
    pub weirdness: Option<u32>,
    pub influence: Option<u32>,
    /// 0 Off to 4 Max; None for the default.
    pub variety: Option<u32>,
    pub workspace: Option<Group>,
    pub max_mode: bool,
    /// The song it makes again, by its ID: it has a draft of its own.
    pub again: Option<String>,
}

impl Request {
    /// The name of its draft (drafts.rs).
    pub fn draft_key(&self) -> String {
        match &self.again {
            Some(id) => format!("again:{id}"),
            None => "create".into(),
        }
    }

    /// Its settings, without the words typed: what the next one starts
    /// from, once it is sent (test-milestone-16, step 19).
    pub fn without_words(&self) -> Request {
        Request {
            description: String::new(),
            lyrics: String::new(),
            style: String::new(),
            title: String::new(),
            avoid: String::new(),
            ..self.clone()
        }
    }

    /// What is wrong with it, said plainly, and the box to go back to.
    pub fn problem(&self) -> Option<(String, i32)> {
        let too_long = |what: &str, text: &str, most: usize, id: i32| {
            let n = text.chars().count();
            (n > most).then(|| {
                (
                    format!("The {what} is {n} characters; Suno takes up to {most}. Make it shorter, then press Create."),
                    id,
                )
            })
        };
        if self.voice.is_some() && self.instrumental {
            return Some((
                "A voice always sings, so a song in your own voice cannot be instrumental. Untick Instrumental, or choose Suno chooses in Vocal gender. Then press Create.".into(),
                IDC_C_INSTRUMENTAL,
            ));
        }
        if !self.custom {
            if self.description.trim().is_empty() && !self.instrumental {
                return Some((
                    "Describe the song you want, such as \"a gentle folk song about the sea\", or tick Instrumental. Then press Create.".into(),
                    IDC_C_DESC,
                ));
            }
            if let Some(p) = too_long("description", &self.description, 3000, IDC_C_DESC) {
                return Some(p);
            }
        } else {
            if self.lyrics.trim().is_empty() && !self.instrumental {
                return Some((
                    "Type the lyrics, or tick Instrumental for a song with no singing. Then press Create.".into(),
                    IDC_C_LYRICS,
                ));
            }
            if self.lyrics.trim().is_empty() && self.style.trim().is_empty() {
                return Some((
                    "An instrumental in custom mode needs a style, such as \"ambient piano\". Type one, then press Create.".into(),
                    IDC_C_STYLE,
                ));
            }
            if let Some(p) = [
                too_long("lyrics", &self.lyrics, 5000, IDC_C_LYRICS),
                too_long("style", &self.style, 1000, IDC_C_STYLE),
                too_long("list of styles to avoid", &self.avoid, 1000, IDC_C_AVOID),
            ]
            .into_iter()
            .flatten()
            .next()
            {
                return Some(p);
            }
        }
        too_long("title", &self.title, 256, IDC_C_TITLE)
    }

    /// The arguments for `audio-create`.
    pub fn args(&self) -> Value {
        let mut a = json!({});
        let put = |a: &mut Value, k: &str, v: Value| {
            a[k] = v;
        };
        if self.custom {
            if !self.lyrics.trim().is_empty() {
                put(&mut a, "lyrics", json!(self.lyrics.trim()));
            }
            if !self.style.trim().is_empty() {
                put(&mut a, "style", json!(self.style.trim()));
            }
            if !self.avoid.trim().is_empty() {
                put(&mut a, "negative_style", json!(self.avoid.trim()));
            }
            if self.max_mode {
                put(&mut a, "max_mode", json!(true));
            }
        } else if !self.description.trim().is_empty() {
            put(&mut a, "description", json!(self.description.trim()));
        }
        if self.instrumental {
            put(&mut a, "instrumental", json!(true));
        }
        if !self.title.trim().is_empty() {
            put(&mut a, "title", json!(self.title.trim()));
        }
        if let Some(c) = &self.custom_model {
            put(&mut a, "custom_model_id", json!(c.id));
        } else if let Some(m) = &self.model {
            put(&mut a, "model", json!(m));
        }
        if let Some(s) = self.length {
            put(&mut a, "duration", json!(s));
        }
        if let Some(v) = &self.voice {
            put(&mut a, "voice_id", json!(v.id));
        } else if let Some(g) = &self.gender {
            put(&mut a, "vocal_gender", json!(g));
        }
        if let Some(w) = &self.workspace {
            put(&mut a, "workspace_id", json!(w.id));
        }
        let mut controls = json!({});
        if let Some(w) = self.weirdness {
            controls["weirdness"] = json!(w as f64 / 100.0);
        }
        if self.custom {
            if let Some(i) = self.influence {
                controls["style_influence"] = json!(i as f64 / 100.0);
            }
            if let Some(v) = self.variety {
                controls["variety"] = json!(v);
            }
        }
        if controls.as_object().is_some_and(|c| !c.is_empty()) {
            a["controls"] = controls;
        }
        a
    }

    /// A few words for what is being made: its title, or the start of its
    /// description or style.
    pub fn summary(&self) -> String {
        let pick = if !self.title.trim().is_empty() {
            self.title.trim()
        } else if self.custom {
            self.style.trim()
        } else {
            self.description.trim()
        };
        let words: Vec<&str> = pick.split_whitespace().take(8).collect();
        let s = words.join(" ");
        if s.is_empty() {
            "an instrumental".into()
        } else if pick.split_whitespace().count() > 8 {
            format!("{s}...")
        } else {
            s
        }
    }
}

/// A whole number from `lo` to `hi`, or None if blank; Err if neither.
pub(crate) fn number(text: &str, lo: u32, hi: u32) -> Result<Option<u32>, ()> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    match t.parse::<u32>() {
        Ok(n) if (lo..=hi).contains(&n) => Ok(Some(n)),
        _ => Err(()),
    }
}

struct Asked<'a> {
    request: Request,
    offer: &'a Offer,
    workspaces: &'a [Group],
    credits: Option<i64>,
}

/// The Create window, starting from `last`. The request, or None if the
/// user cancelled.
pub fn ask(
    owner: HWND,
    last: &Request,
    offer: &Offer,
    workspaces: &[Group],
    credits: Option<i64>,
) -> Option<Request> {
    let mut asked = Asked {
        request: last.clone(),
        offer,
        workspaces,
        credits,
    };
    let ok = unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        DialogBoxParamW(
            Some(instance.into()),
            PCWSTR(IDD_CREATE as usize as *const u16),
            Some(owner),
            Some(proc),
            LPARAM(&mut asked as *mut Asked as isize),
        ) == IDOK.0 as isize
    };
    ok.then_some(asked.request)
}

pub(crate) unsafe fn item(hwnd: HWND, id: i32) -> HWND {
    GetDlgItem(Some(hwnd), id).unwrap_or_default()
}

pub(crate) unsafe fn checked(hwnd: HWND, id: i32) -> bool {
    SendMessageW(item(hwnd, id), BM_GETCHECK, None, None).0 == 1
}

pub(crate) unsafe fn check(hwnd: HWND, id: i32, on: bool) {
    SendMessageW(item(hwnd, id), BM_SETCHECK, Some(WPARAM(on as usize)), None);
}

pub(crate) unsafe fn fill(hwnd: HWND, id: i32, words: &[String], at: usize) {
    let combo = item(hwnd, id);
    SendMessageW(combo, CB_RESETCONTENT, None, None);
    for w in words {
        let t = crate::wide(w);
        SendMessageW(combo, CB_ADDSTRING, None, Some(LPARAM(t.as_ptr() as isize)));
    }
    SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(at)), None);
}

pub(crate) unsafe fn chosen(hwnd: HWND, id: i32) -> usize {
    SendMessageW(item(hwnd, id), CB_GETCURSEL, None, None)
        .0
        .max(0) as usize
}

/// Shows the boxes for the mode chosen, and hides the others.
unsafe fn show_mode(hwnd: HWND, custom: bool) {
    for id in SIMPLE_ONLY {
        let _ = ShowWindow(item(hwnd, id), if custom { SW_HIDE } else { SW_SHOW });
    }
    for id in CUSTOM_ONLY {
        let _ = ShowWindow(item(hwnd, id), if custom { SW_SHOW } else { SW_HIDE });
    }
}

/// Every box as the request has it.
unsafe fn put(hwnd: HWND, a: &Asked) {
    let r = &a.request;
    check(hwnd, IDC_C_SIMPLE, !r.custom);
    check(hwnd, IDC_C_CUSTOM, r.custom);
    set_text(hwnd, IDC_C_DESC, &r.description);
    set_text(hwnd, IDC_C_LYRICS, &r.lyrics);
    set_text(hwnd, IDC_C_STYLE, &r.style);
    set_text(hwnd, IDC_C_TITLE, &r.title);
    check(hwnd, IDC_C_INSTRUMENTAL, r.instrumental);
    let (models, at) = a
        .offer
        .model_lines(r.model.as_deref(), r.custom_model.as_ref());
    fill(hwnd, IDC_C_MODEL, &models, at);
    let text = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
    set_text(hwnd, IDC_C_LENGTH, &text(r.length));
    set_text(hwnd, IDC_C_AVOID, &r.avoid);
    let mut genders: Vec<String> = GENDERS.iter().map(|g| g.0.to_string()).collect();
    genders.extend(a.offer.voice_lines());
    let at = match a.offer.voice_index(r.voice.as_ref()) {
        Some(i) => GENDERS.len() + i,
        None => GENDERS
            .iter()
            .position(|g| g.1 == r.gender.as_deref())
            .unwrap_or(0),
    };
    fill(hwnd, IDC_C_GENDER, &genders, at);
    set_text(hwnd, IDC_C_WEIRD, &text(r.weirdness));
    set_text(hwnd, IDC_C_INFLUENCE, &text(r.influence));
    let varieties: Vec<String> = VARIETIES.iter().map(|v| v.to_string()).collect();
    fill(
        hwnd,
        IDC_C_VARIETY,
        &varieties,
        r.variety.map_or(0, |v| v as usize + 1),
    );
    let mut spaces = vec!["None".to_string()];
    spaces.extend(a.workspaces.iter().map(|w| w.name.clone()));
    let at = r
        .workspace
        .as_ref()
        .and_then(|w| a.workspaces.iter().position(|x| x.id == w.id))
        .map_or(0, |i| i + 1);
    fill(hwnd, IDC_C_WORKSPACE, &spaces, at);
    check(hwnd, IDC_C_MAX, r.max_mode);
}

/// Prompt history: the one chosen there, in place of what is typed, after
/// asking if that would lose something.
unsafe fn from_history(hwnd: HWND, a: &mut Asked) {
    let typed = [IDC_C_DESC, IDC_C_LYRICS].iter().any(|&id| {
        IsWindowVisible(item(hwnd, id)).as_bool() && !get_text(hwnd, id).trim().is_empty()
    });
    let Some(r) = crate::history::show(hwnd) else {
        return focus(hwnd, IDC_C_HISTORY);
    };
    if typed
        && !message::ask(
            hwnd,
            "Put this prompt in place of what you have typed?",
            "&Replace it",
            "&Keep what I typed",
            false,
        )
    {
        return focus(hwnd, IDC_C_HISTORY);
    }
    a.request = Request {
        // The workspace stays as chosen here, and the draft is this one's.
        workspace: chosen(hwnd, IDC_C_WORKSPACE)
            .checked_sub(1)
            .and_then(|i| a.workspaces.get(i).cloned()),
        again: a.request.again.clone(),
        ..r
    };
    put(hwnd, a);
    show_mode(hwnd, a.request.custom);
    focus(
        hwnd,
        if a.request.custom {
            IDC_C_LYRICS
        } else {
            IDC_C_DESC
        },
    );
}

unsafe fn init(hwnd: HWND, a: &Asked) {
    let r = &a.request;
    put(hwnd, a);
    crate::lyricskeys::attach(item(hwnd, IDC_C_LYRICS));
    let max = match crate::costs::last("audio-create+max") {
        Some(n) => format!("With Max Mode, {n}."),
        None => "More with Max Mode.".to_string(),
    };
    let credits = format!(
        "Two songs each time, {} {max}",
        crate::costs::words(crate::costs::last("audio-create"), a.credits)
    );
    set_text(hwnd, IDC_C_CREDITS, &credits);
    let clear = if r.again.is_some() {
        drafts::Clear::Back
    } else {
        drafts::Clear::Defaults(&[IDC_C_SIMPLE])
    };
    drafts::open(hwnd, &r.draft_key(), &DRAFTED, clear);
    // As the draft has it, if there is one.
    let custom = checked(hwnd, IDC_C_CUSTOM);
    show_mode(hwnd, custom);
    focus(hwnd, if custom { IDC_C_LYRICS } else { IDC_C_DESC });
}

/// The boxes read into a request, or what is wrong and where.
unsafe fn read(hwnd: HWND, a: &Asked) -> Result<Request, (String, i32)> {
    let custom = checked(hwnd, IDC_C_CUSTOM);
    let num = |id: i32, lo: u32, hi: u32, what: &str| {
        number(&get_text(hwnd, id), lo, hi).map_err(|_| {
            (
                format!("{what} must be a whole number from {lo} to {hi}, or left blank. Change it, then press Create."),
                id,
            )
        })
    };
    let (model, custom_model) = a.offer.model_at(chosen(hwnd, IDC_C_MODEL));
    let gender_line = chosen(hwnd, IDC_C_GENDER);
    let r = Request {
        custom,
        description: get_text(hwnd, IDC_C_DESC),
        lyrics: get_text(hwnd, IDC_C_LYRICS),
        style: get_text(hwnd, IDC_C_STYLE),
        title: get_text(hwnd, IDC_C_TITLE),
        instrumental: checked(hwnd, IDC_C_INSTRUMENTAL),
        model,
        custom_model,
        length: num(IDC_C_LENGTH, 15, 360, "The length in seconds")?,
        avoid: get_text(hwnd, IDC_C_AVOID),
        gender: GENDERS
            .get(gender_line)
            .and_then(|g| g.1.map(str::to_string)),
        voice: gender_line
            .checked_sub(GENDERS.len())
            .and_then(|i| a.offer.voices.get(i).cloned()),
        weirdness: num(IDC_C_WEIRD, 0, 100, "Weirdness")?,
        influence: if custom {
            num(IDC_C_INFLUENCE, 0, 100, "Style influence")?
        } else {
            a.request.influence
        },
        variety: chosen(hwnd, IDC_C_VARIETY).checked_sub(1).map(|v| v as u32),
        workspace: chosen(hwnd, IDC_C_WORKSPACE)
            .checked_sub(1)
            .and_then(|i| a.workspaces.get(i).cloned()),
        max_mode: checked(hwnd, IDC_C_MAX),
        again: a.request.again.clone(),
    };
    match r.problem() {
        Some(p) => Err(p),
        None => Ok(r),
    }
}

unsafe extern "system" fn proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    match message {
        WM_INITDIALOG => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, lparam.0);
            init(hwnd, &*(lparam.0 as *const Asked));
            // Focus was set here, not by the dialog.
            0
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let a = &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Asked);
            match id {
                drafts::IDC_CLEAR => {
                    let home = home_line(a.workspaces, a.offer.home.as_ref());
                    drafts::clear(hwnd, Some((IDC_C_WORKSPACE, home)), || {
                        show_mode(hwnd, checked(hwnd, IDC_C_CUSTOM))
                    });
                    1
                }
                IDC_C_HISTORY => {
                    from_history(hwnd, a);
                    1
                }
                IDC_C_SIMPLE | IDC_C_CUSTOM => {
                    show_mode(hwnd, id == IDC_C_CUSTOM);
                    0
                }
                x if x == IDOK.0 => {
                    match read(hwnd, a) {
                        Ok(r) => {
                            a.request = r;
                            drafts::keep(hwnd, true);
                            let _ = EndDialog(hwnd, IDOK.0 as isize);
                        }
                        Err((why, at)) => {
                            message::problem(hwnd, &why);
                            focus(hwnd, at);
                        }
                    }
                    1
                }
                x if x == IDCANCEL.0 => {
                    // Kept for next time, even unsent: typing lyrics again
                    // would be a loss.
                    drafts::keep(hwnd, false);
                    let _ = EndDialog(hwnd, IDCANCEL.0 as isize);
                    1
                }
                _ => 0,
            }
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_custom_models_and_voices() {
        let g = |id: &str, name: &str| Group {
            id: id.into(),
            name: name.into(),
            ..Group::default()
        };
        let offer = Offer {
            home: None,
            models: vec!["v6".into(), "v6-mini".into()],
            custom: vec![g("m1", "Mine")],
            voices: vec![g("v1", "Me")],
        };
        let (lines, at) = offer.model_lines(None, Some(&g("m1", "")));
        assert_eq!(lines.last().unwrap(), "Your model Mine");
        assert_eq!(at, 3);
        assert_eq!(offer.model_lines(Some("v6-mini"), None).1, 2);
        assert_eq!(offer.model_at(0), (None, None));
        assert_eq!(offer.model_at(1), (Some("v6".into()), None));
        assert_eq!(offer.model_at(3), (None, Some(g("m1", "Mine"))));
        let r = Request {
            custom: true,
            lyrics: "La".into(),
            model: Some("v6".into()),
            custom_model: Some(g("m1", "Mine")),
            gender: Some("male".into()),
            voice: Some(g("v1", "Me")),
            ..Request::default()
        };
        let a = r.args();
        assert_eq!(a["custom_model_id"], "m1");
        assert_eq!(a["voice_id"], "v1");
        assert!(a.get("model").is_none() && a.get("vocal_gender").is_none());
        let sung = Request {
            instrumental: true,
            ..r
        };
        assert_eq!(sung.problem().unwrap().1, IDC_C_INSTRUMENTAL);
    }

    #[test]
    fn simple_mode_sends_a_description_only() {
        let r = Request {
            description: "a gentle folk song about the sea".into(),
            lyrics: "left over from custom".into(),
            style: "jazz".into(),
            influence: Some(40),
            weirdness: Some(25),
            ..Default::default()
        };
        assert_eq!(
            r.args(),
            json!({ "description": "a gentle folk song about the sea", "controls": { "weirdness": 0.25 } })
        );
        assert_eq!(r.problem(), None);
    }

    #[test]
    fn custom_mode_sends_lyrics_style_and_controls() {
        let r = Request {
            custom: true,
            lyrics: "La la\nla".into(),
            style: " jazz, warm ".into(),
            title: "Night".into(),
            avoid: "polka".into(),
            model: Some("v6".into()),
            length: Some(120),
            gender: Some("female".into()),
            influence: Some(70),
            variety: Some(0),
            max_mode: true,
            workspace: Some(Group {
                id: "w1".into(),
                name: "Drafts".into(),
                ..Group::default()
            }),
            ..Default::default()
        };
        assert_eq!(
            r.args(),
            json!({
                "lyrics": "La la\nla", "style": "jazz, warm", "negative_style": "polka",
                "max_mode": true, "title": "Night", "model": "v6", "duration": 120,
                "vocal_gender": "female", "workspace_id": "w1",
                "controls": { "style_influence": 0.7, "variety": 0 }
            })
        );
    }

    #[test]
    fn what_cannot_be_sent_is_refused_with_its_box() {
        let empty = Request::default();
        assert_eq!(empty.problem().unwrap().1, IDC_C_DESC);
        let instrumental = Request {
            instrumental: true,
            ..Default::default()
        };
        assert_eq!(instrumental.problem(), None);
        let custom = Request {
            custom: true,
            ..Default::default()
        };
        assert_eq!(custom.problem().unwrap().1, IDC_C_LYRICS);
        let custom_instrumental = Request {
            custom: true,
            instrumental: true,
            ..Default::default()
        };
        assert_eq!(custom_instrumental.problem().unwrap().1, IDC_C_STYLE);
        let long = Request {
            description: "x".repeat(3001),
            ..Default::default()
        };
        assert!(long.problem().unwrap().0.contains("3001 characters"));
    }

    #[test]
    fn numbers_are_whole_and_in_range() {
        assert_eq!(number("", 15, 360), Ok(None));
        assert_eq!(number(" 120 ", 15, 360), Ok(Some(120)));
        assert_eq!(number("10", 15, 360), Err(()));
        assert_eq!(number("1.5", 0, 100), Err(()));
    }

    #[test]
    fn summaries_are_short() {
        let r = Request {
            description: "one two three four five six seven eight nine ten".into(),
            ..Default::default()
        };
        assert_eq!(r.summary(), "one two three four five six seven eight...");
        let t = Request {
            title: "Night".into(),
            ..Default::default()
        };
        assert_eq!(t.summary(), "Night");
    }
}
