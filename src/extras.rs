//! The Sound effect and Speech windows, in the Create menu: short sounds,
//! one-shots or loops, made from a description (`sounds-create`, 1 credit
//! each, two at a time), and spoken words in a voice (`speech-create`, 5
//! credits a take, two takes; both measured 3 December 2026, log entry 16).
//!
//! Built as the Remix window is: each label just before its box, what cannot
//! be sent refused with what is wrong and how to put it right, and focus put
//! back in the box (accessible-windows-apps).

// Written for Rust 2021, where an unsafe fn's body is unsafe throughout.
#![allow(unsafe_op_in_unsafe_fn)]

use serde_json::{Map, Value, json};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

use crate::create::{check, checked, chosen, fill, home_line, number};
use crate::drafts::{self, Field};
use crate::message;
use crate::suno::Group;
use crate::ui::{focus, get_text, set_text};

const IDD_SOUND: u16 = 131;
const IDC_S_ABOUT: i32 = 1300;
const IDC_S_DESC: i32 = 1301;
const IDC_S_LOOP: i32 = 1302;
const IDC_S_TEMPO: i32 = 1303;
const IDC_S_KEY: i32 = 1304;
const IDC_S_TITLE: i32 = 1305;

/// What a draft of the Sound effect window holds, and its name.
const EFFECT_DRAFTED: [Field; 5] = [
    Field::Words(IDC_S_DESC),
    Field::Words(IDC_S_TITLE),
    Field::Tick(IDC_S_LOOP),
    Field::Number(IDC_S_TEMPO),
    Field::Pick(IDC_S_KEY),
];
pub const EFFECT_DRAFT: &str = "sound";

/// What a draft of the Speech window holds, and its name.
const SPEECH_DRAFTED: [Field; 9] = [
    Field::Words(IDC_P_WORDS),
    Field::Words(IDC_P_STYLE),
    Field::Words(IDC_P_AVOID),
    Field::Words(IDC_P_TITLE),
    Field::Tick(IDC_P_EXACT),
    Field::Tick(IDC_P_WRITE),
    Field::Tick(IDC_P_MUSIC),
    Field::Pick(IDC_P_VOICE),
    Field::Number(IDC_P_LENGTH),
];
pub const SPEECH_DRAFT: &str = "speech";

const IDD_STEMS: u16 = 133;
const IDC_T_ABOUT: i32 = 1340;
const IDC_T_TWO: i32 = 1341;
const IDC_T_TWELVE: i32 = 1342;
const IDC_T_WAV: i32 = 1343;
const IDC_T_MP3: i32 = 1344;
const IDC_T_LEAVE: i32 = 1345;

const IDD_SPEECH: u16 = 132;
const IDC_P_ABOUT: i32 = 1320;
const IDC_P_EXACT: i32 = 1321;
const IDC_P_WRITE: i32 = 1322;
const IDC_P_WORDS: i32 = 1323;
const IDC_P_STYLE: i32 = 1324;
const IDC_P_AVOID: i32 = 1325;
const IDC_P_VOICE: i32 = 1326;
const IDC_P_MUSIC: i32 = 1327;
const IDC_P_LENGTH: i32 = 1328;
const IDC_P_WORKSPACE: i32 = 1329;
const IDC_P_TITLE: i32 = 1330;

/// The keys Suno takes, as it names them; read aloud by `key_name`.
const KEYS: [&str; 24] = [
    "C", "Cm", "C#", "C#m", "D", "Dm", "D#", "D#m", "E", "Em", "F", "Fm", "F#", "F#m", "G", "Gm",
    "G#", "G#m", "A", "Am", "A#", "A#m", "B", "Bm",
];

/// "C#m" as a screen reader should say it: "C sharp minor". A "#" is read
/// as "number" or "pound".
fn key_name(key: &str) -> String {
    let (root, minor) = match key.strip_suffix('m') {
        Some(r) => (r, true),
        None => (key, false),
    };
    let root = match root.strip_suffix('#') {
        Some(r) => format!("{r} sharp"),
        None => root.to_string(),
    };
    format!("{root} {}", if minor { "minor" } else { "major" })
}

/// A sound effect, as asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effect {
    pub description: String,
    pub looped: bool,
    pub tempo: Option<u32>,
    pub key: Option<String>,
    pub title: String,
}

impl Effect {
    pub fn args(&self) -> Value {
        let mut a = Map::new();
        a.insert("description".into(), json!(self.description.trim()));
        if self.looped {
            a.insert("loop".into(), json!(true));
        }
        if let Some(t) = self.tempo {
            a.insert("tempo".into(), json!(t));
        }
        if let Some(k) = &self.key {
            a.insert("key".into(), json!(k));
        }
        if !self.title.trim().is_empty() {
            a.insert("title".into(), json!(self.title.trim()));
        }
        Value::Object(a)
    }

    fn problem(&self) -> Option<(String, i32)> {
        let d = self.description.trim();
        if d.is_empty() {
            return Some((
                "Describe the sound first, such as rain on a tin roof, or boom bap drums. Then press Create.".into(),
                IDC_S_DESC,
            ));
        }
        if d.chars().count() > 500 {
            return Some((
                format!(
                    "Suno takes a description of up to 500 letters, and this one has {}. Shorten it, then press Create.",
                    d.chars().count()
                ),
                IDC_S_DESC,
            ));
        }
        None
    }

    /// What is being made, for "Making ..." and "Ready: ...".
    pub fn summary(&self) -> String {
        let kind = if self.looped { "loops" } else { "sounds" };
        format!("two {kind}, {}", self.description.trim())
    }
}

/// The voice to speak in.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Voice {
    #[default]
    Any,
    Male,
    Female,
    /// One of the user's suno.com voices.
    Own(Group),
}

/// Spoken words, as asked for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Speech {
    /// Suno writes the words from `words`, rather than speaking them.
    pub write: bool,
    pub words: String,
    /// How it is spoken, such as calm narrator: only with words given.
    pub style: String,
    pub avoid: String,
    pub voice: Voice,
    pub music: bool,
    pub length: Option<u32>,
    pub workspace: Option<Group>,
    pub title: String,
}

impl Speech {
    pub fn args(&self) -> Value {
        let mut a = Map::new();
        let words = self.words.trim();
        if self.write {
            a.insert("prompt".into(), json!(words));
        } else {
            a.insert("script".into(), json!(words));
            if !self.style.trim().is_empty() {
                a.insert("style".into(), json!(self.style.trim()));
                if !self.avoid.trim().is_empty() {
                    a.insert("negative_style".into(), json!(self.avoid.trim()));
                }
            }
        }
        match &self.voice {
            Voice::Any => {}
            Voice::Male => {
                a.insert("vocal_gender".into(), json!("male"));
            }
            Voice::Female => {
                a.insert("vocal_gender".into(), json!("female"));
            }
            Voice::Own(v) => {
                a.insert("voice_id".into(), json!(v.id));
            }
        }
        if self.music {
            a.insert("backing_music".into(), json!(true));
        }
        if let Some(n) = self.length.or_else(|| self.fitted_length()) {
            a.insert("duration".into(), json!(n));
        }
        if let Some(w) = &self.workspace {
            a.insert("workspace_id".into(), json!(w.id));
        }
        if !self.title.trim().is_empty() {
            a.insert("title".into(), json!(self.title.trim()));
        }
        Value::Object(a)
    }

    fn problem(&self) -> Option<(String, i32)> {
        let words = self.words.trim();
        if words.is_empty() {
            let what = if self.write {
                "Describe what Suno should talk about"
            } else {
                "Type the words to speak"
            };
            return Some((format!("{what} first. Then press Create."), IDC_P_WORDS));
        }
        let most = match (self.write, self.music) {
            (false, _) => 5000,
            (true, false) => 2947,
            (true, true) => 2887,
        };
        let n = words.chars().count();
        if n > most {
            return Some((
                format!(
                    "Suno takes up to {most} letters here, and this has {n}. Shorten it, then press Create."
                ),
                IDC_P_WORDS,
            ));
        }
        // Suno refuses both with words it writes itself (speech-create).
        if self.write && !self.style.trim().is_empty() {
            return Some((
                "A delivery style can only be given with words you type to be spoken exactly. Clear Delivery, or choose \"Speak these words exactly\", then press Create.".into(),
                IDC_P_STYLE,
            ));
        }
        if !self.avoid.trim().is_empty() && (self.write || self.style.trim().is_empty()) {
            return Some((
                "Styles to avoid can only be given with a delivery style, for words you type. Clear Styles to avoid, or type a delivery style, then press Create.".into(),
                IDC_P_AVOID,
            ));
        }
        None
    }

    /// For words typed, with no length given: long enough to say them at
    /// an unhurried two words a second, with room to breathe. Without a
    /// length, Suno made minutes of speech from one sentence, growing more
    /// erratic (milestone 6 test); with 15 seconds, it said just the
    /// sentence (log entry 17).
    fn fitted_length(&self) -> Option<u32> {
        if self.write {
            return None;
        }
        let words = self.words.split_whitespace().count() as u32;
        Some((words.div_ceil(2) + 6).clamp(15, 360))
    }

    pub fn summary(&self) -> String {
        let words: String = self.words.trim().chars().take(60).collect();
        let more = if self.words.trim().chars().count() > 60 {
            "..."
        } else {
            ""
        };
        if self.write {
            format!("two takes of speech about {words}{more}")
        } else {
            format!("two takes of speech, saying {words}{more}")
        }
    }

    /// What is kept for next time: not the words, as with a remix.
    pub fn carried(&self) -> Speech {
        Speech {
            write: self.write,
            style: self.style.clone(),
            avoid: self.avoid.clone(),
            voice: self.voice.clone(),
            music: self.music,
            length: self.length,
            workspace: self.workspace.clone(),
            ..Speech::default()
        }
    }
}

fn credits_line(credits: Option<i64>) -> String {
    match credits {
        Some(n) => format!(" You have {n} song credits."),
        None => String::new(),
    }
}

struct AskedEffect {
    effect: Effect,
    credits: Option<i64>,
}

/// The Sound effect window: the sound, or None if cancelled.
pub fn ask_effect(owner: HWND, start: Effect, credits: Option<i64>) -> Option<Effect> {
    let mut asked = AskedEffect {
        effect: start,
        credits,
    };
    let ok = unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        DialogBoxParamW(
            Some(instance.into()),
            PCWSTR(IDD_SOUND as usize as *const u16),
            Some(owner),
            Some(effect_proc),
            LPARAM(&mut asked as *mut AskedEffect as isize),
        ) == IDOK.0 as isize
    };
    ok.then_some(asked.effect)
}

unsafe fn effect_init(hwnd: HWND, a: &AskedEffect) {
    let e = &a.effect;
    set_text(
        hwnd,
        IDC_S_ABOUT,
        &format!(
            "A sound effect, a one-shot or a loop, not a song. Suno makes two, for 1 song credit each.{}",
            credits_line(a.credits)
        ),
    );
    set_text(hwnd, IDC_S_DESC, &e.description);
    check(hwnd, IDC_S_LOOP, e.looped);
    set_text(
        hwnd,
        IDC_S_TEMPO,
        &e.tempo.map(|t| t.to_string()).unwrap_or_default(),
    );
    let mut keys = vec!["Suno chooses".to_string()];
    keys.extend(KEYS.iter().map(|k| key_name(k)));
    let at = e
        .key
        .as_ref()
        .and_then(|k| KEYS.iter().position(|x| x == k))
        .map_or(0, |i| i + 1);
    fill(hwnd, IDC_S_KEY, &keys, at);
    set_text(hwnd, IDC_S_TITLE, &e.title);
    drafts::open(
        hwnd,
        EFFECT_DRAFT,
        &EFFECT_DRAFTED,
        drafts::Clear::Defaults(&[]),
    );
    focus(hwnd, IDC_S_DESC);
}

unsafe fn effect_read(hwnd: HWND) -> Result<Effect, (String, i32)> {
    let tempo = number(&get_text(hwnd, IDC_S_TEMPO), 1, 300).map_err(|_| {
        (
            "The tempo must be a whole number of beats per minute, from 1 to 300, or left blank. Change it, then press Create.".to_string(),
            IDC_S_TEMPO,
        )
    })?;
    let e = Effect {
        description: get_text(hwnd, IDC_S_DESC),
        looped: checked(hwnd, IDC_S_LOOP),
        tempo,
        key: chosen(hwnd, IDC_S_KEY)
            .checked_sub(1)
            .and_then(|i| KEYS.get(i))
            .map(|k| k.to_string()),
        title: get_text(hwnd, IDC_S_TITLE),
    };
    match e.problem() {
        Some(p) => Err(p),
        None => Ok(e),
    }
}

unsafe extern "system" fn effect_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    match message {
        WM_INITDIALOG => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, lparam.0);
            effect_init(hwnd, &*(lparam.0 as *const AskedEffect));
            0
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let a = &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AskedEffect);
            match id {
                x if x == IDOK.0 => {
                    match effect_read(hwnd) {
                        Ok(e) => {
                            a.effect = e;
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
                drafts::IDC_CLEAR => {
                    drafts::clear(hwnd, None, || {});
                    1
                }
                x if x == IDCANCEL.0 => {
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

struct AskedSpeech<'a> {
    speech: Speech,
    voices: &'a [Group],
    workspaces: &'a [Group],
    home: Option<Group>,
    credits: Option<i64>,
}

/// The Speech window: what to say, or None if cancelled. `voices`: the
/// user's own suno.com voices. `home`: the workspace shown.
pub fn ask_speech(
    owner: HWND,
    start: Speech,
    voices: &[Group],
    workspaces: &[Group],
    home: Option<Group>,
    credits: Option<i64>,
) -> Option<Speech> {
    let mut asked = AskedSpeech {
        speech: start,
        voices,
        workspaces,
        home,
        credits,
    };
    let ok = unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        DialogBoxParamW(
            Some(instance.into()),
            PCWSTR(IDD_SPEECH as usize as *const u16),
            Some(owner),
            Some(speech_proc),
            LPARAM(&mut asked as *mut AskedSpeech as isize),
        ) == IDOK.0 as isize
    };
    ok.then_some(asked.speech)
}

/// The Voice box's lines: three of BlisStudio's, then the user's voices.
fn voice_names(voices: &[Group]) -> Vec<String> {
    let mut names = vec![
        "Suno chooses".to_string(),
        "A man's voice".to_string(),
        "A woman's voice".to_string(),
    ];
    names.extend(voices.iter().map(|v| format!("Your voice {}", v.name)));
    names
}

unsafe fn speech_init(hwnd: HWND, a: &AskedSpeech) {
    let s = &a.speech;
    set_text(
        hwnd,
        IDC_P_ABOUT,
        &format!(
            "Spoken words, in a voice, with or without music under them. Suno makes two takes, for 5 song credits each.{}",
            credits_line(a.credits)
        ),
    );
    check(hwnd, IDC_P_EXACT, !s.write);
    check(hwnd, IDC_P_WRITE, s.write);
    set_text(hwnd, IDC_P_WORDS, &s.words);
    set_text(hwnd, IDC_P_STYLE, &s.style);
    set_text(hwnd, IDC_P_AVOID, &s.avoid);
    let at = match &s.voice {
        Voice::Any => 0,
        Voice::Male => 1,
        Voice::Female => 2,
        Voice::Own(v) => a
            .voices
            .iter()
            .position(|x| x.id == v.id)
            .map_or(0, |i| i + 3),
    };
    fill(hwnd, IDC_P_VOICE, &voice_names(a.voices), at);
    check(hwnd, IDC_P_MUSIC, s.music);
    set_text(
        hwnd,
        IDC_P_LENGTH,
        &s.length.map(|n| n.to_string()).unwrap_or_default(),
    );
    let mut spaces = vec!["None".to_string()];
    spaces.extend(a.workspaces.iter().map(|w| w.name.clone()));
    let at = s
        .workspace
        .as_ref()
        .and_then(|w| a.workspaces.iter().position(|x| x.id == w.id))
        .map_or(0, |i| i + 1);
    fill(hwnd, IDC_P_WORKSPACE, &spaces, at);
    set_text(hwnd, IDC_P_TITLE, &s.title);
    drafts::open(
        hwnd,
        SPEECH_DRAFT,
        &SPEECH_DRAFTED,
        drafts::Clear::Defaults(&[IDC_P_EXACT]),
    );
    let write = checked(hwnd, IDC_P_WRITE);
    focus(hwnd, if write { IDC_P_WRITE } else { IDC_P_EXACT });
}

unsafe fn speech_read(hwnd: HWND, a: &AskedSpeech) -> Result<Speech, (String, i32)> {
    let length = number(&get_text(hwnd, IDC_P_LENGTH), 15, 360).map_err(|_| {
        (
            "The length in seconds must be a whole number from 15 to 360, or left blank. Change it, then press Create.".to_string(),
            IDC_P_LENGTH,
        )
    })?;
    let voice = match chosen(hwnd, IDC_P_VOICE) {
        0 => Voice::Any,
        1 => Voice::Male,
        2 => Voice::Female,
        n => a.voices.get(n - 3).cloned().map_or(Voice::Any, Voice::Own),
    };
    let s = Speech {
        write: checked(hwnd, IDC_P_WRITE),
        words: get_text(hwnd, IDC_P_WORDS),
        style: get_text(hwnd, IDC_P_STYLE),
        avoid: get_text(hwnd, IDC_P_AVOID),
        voice,
        music: checked(hwnd, IDC_P_MUSIC),
        length,
        workspace: chosen(hwnd, IDC_P_WORKSPACE)
            .checked_sub(1)
            .and_then(|i| a.workspaces.get(i).cloned()),
        title: get_text(hwnd, IDC_P_TITLE),
    };
    match s.problem() {
        Some(p) => Err(p),
        None => Ok(s),
    }
}

unsafe extern "system" fn speech_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    match message {
        WM_INITDIALOG => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, lparam.0);
            speech_init(hwnd, &*(lparam.0 as *const AskedSpeech));
            0
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let a = &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AskedSpeech);
            match id {
                x if x == IDOK.0 => {
                    match speech_read(hwnd, a) {
                        Ok(s) => {
                            a.speech = s;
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
                drafts::IDC_CLEAR => {
                    let home = home_line(a.workspaces, a.home.as_ref());
                    drafts::clear(hwnd, Some((IDC_P_WORKSPACE, home)), || {});
                    1
                }
                x if x == IDCANCEL.0 => {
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

struct AskedStems {
    about: String,
    twelve: bool,
    /// Downloaded when ready: as WAV (true) or MP3; None to leave them.
    fetch: Option<bool>,
    /// Download the stems already made: the parts and Leave are hidden.
    files_only: bool,
}

/// The Stems window for `name`: true for twelve parts, false for vocals and
/// instrumental, None if cancelled.
pub fn ask_stems(
    owner: HWND,
    name: &str,
    twelve: bool,
    fetch: Option<bool>,
    credits: Option<i64>,
) -> Option<(bool, Option<bool>)> {
    let mut asked = AskedStems {
        about: format!(
            "Separate {name} into stems: its parts, each a song in your suno.com library, which BlisStudio leaves out of My songs. Suno makes two takes of each part.{}",
            credits_line(credits)
        ),
        twelve,
        fetch,
        files_only: false,
    };
    show_stems(owner, &mut asked).then_some((asked.twelve, asked.fetch))
}

/// Song, Download the stems into a folder: true for WAV, false for MP3.
pub fn ask_stem_files(owner: HWND, name: &str, count: usize, wav: bool) -> Option<bool> {
    let mut asked = AskedStems {
        about: format!(
            "Download the {count} stems of {name} into the folder \"{name} stems\", in your download folder."
        ),
        twelve: false,
        fetch: Some(wav),
        files_only: true,
    };
    show_stems(owner, &mut asked).then(|| asked.fetch.unwrap_or(true))
}

fn show_stems(owner: HWND, asked: &mut AskedStems) -> bool {
    unsafe {
        let Ok(instance) = GetModuleHandleW(None) else {
            return false;
        };
        DialogBoxParamW(
            Some(instance.into()),
            PCWSTR(IDD_STEMS as usize as *const u16),
            Some(owner),
            Some(stems_proc),
            LPARAM(asked as *mut AskedStems as isize),
        ) == IDOK.0 as isize
    }
}

unsafe extern "system" fn stems_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    match message {
        WM_INITDIALOG => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, lparam.0);
            let a = &*(lparam.0 as *const AskedStems);
            set_text(hwnd, IDC_T_ABOUT, &a.about);
            check(hwnd, IDC_T_TWO, !a.twelve);
            check(hwnd, IDC_T_TWELVE, a.twelve);
            let fetch = match a.fetch {
                Some(true) => IDC_T_WAV,
                Some(false) => IDC_T_MP3,
                None => IDC_T_LEAVE,
            };
            for id in [IDC_T_WAV, IDC_T_MP3, IDC_T_LEAVE] {
                check(hwnd, id, id == fetch);
            }
            if a.files_only {
                for id in [IDC_T_TWO, IDC_T_TWELVE, IDC_T_LEAVE] {
                    if let Ok(c) = GetDlgItem(Some(hwnd), id) {
                        let _ = ShowWindow(c, SW_HIDE);
                    }
                }
                set_text(hwnd, IDC_T_WAV, "&WAV files, best for a music program");
                set_text(hwnd, IDC_T_MP3, "&MP3 files, which are smaller");
                set_text(hwnd, IDOK.0, "&Download");
                let caption = crate::wide("Download the stems - BlisStudio");
                let _ = SetWindowTextW(hwnd, PCWSTR(caption.as_ptr()));
                focus(hwnd, fetch);
            } else {
                focus(hwnd, if a.twelve { IDC_T_TWELVE } else { IDC_T_TWO });
            }
            0
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let a = &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AskedStems);
            match id {
                x if x == IDOK.0 => {
                    a.twelve = checked(hwnd, IDC_T_TWELVE);
                    a.fetch = if checked(hwnd, IDC_T_WAV) {
                        Some(true)
                    } else if checked(hwnd, IDC_T_MP3) {
                        Some(false)
                    } else {
                        None
                    };
                    let _ = EndDialog(hwnd, IDOK.0 as isize);
                    1
                }
                x if x == IDCANCEL.0 => {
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
    fn keys_read_aloud() {
        assert_eq!(key_name("C#m"), "C sharp minor");
        assert_eq!(key_name("A"), "A major");
        assert_eq!(key_name("Bm"), "B minor");
    }

    #[test]
    fn a_sound_sends_only_what_is_given() {
        let e = Effect {
            description: " rain on a tin roof ".into(),
            ..Default::default()
        };
        assert_eq!(e.args(), json!({ "description": "rain on a tin roof" }));
        assert!(e.problem().is_none());
        let l = Effect {
            looped: true,
            tempo: Some(90),
            key: Some("F#m".into()),
            title: "Rain".into(),
            ..e
        };
        assert_eq!(
            l.args(),
            json!({ "description": "rain on a tin roof", "loop": true, "tempo": 90, "key": "F#m", "title": "Rain" })
        );
        assert_eq!(Effect::default().problem().unwrap().1, IDC_S_DESC);
    }

    #[test]
    fn speech_sends_a_script_or_a_prompt() {
        let s = Speech {
            words: "Hello there.".into(),
            style: "calm narrator".into(),
            avoid: "shouting".into(),
            voice: Voice::Female,
            length: Some(20),
            ..Default::default()
        };
        assert!(s.problem().is_none());
        assert_eq!(
            s.args(),
            json!({ "script": "Hello there.", "style": "calm narrator", "negative_style": "shouting", "vocal_gender": "female", "duration": 20 })
        );
        // Typed words with no length: fitted to them.
        let fitted = Speech {
            length: None,
            ..s.clone()
        };
        assert_eq!(fitted.args()["duration"], json!(15));
        let long = Speech {
            words: "word ".repeat(100),
            ..fitted
        };
        assert_eq!(long.args()["duration"], json!(56));
        let w = Speech {
            write: true,
            style: String::new(),
            avoid: String::new(),
            voice: Voice::Own(Group {
                id: "v1".into(),
                ..Group::default()
            }),
            music: true,
            ..s.clone()
        };
        assert_eq!(
            w.args(),
            json!({ "prompt": "Hello there.", "voice_id": "v1", "backing_music": true, "duration": 20 })
        );
        // Suno refuses a style, or styles to avoid, with words it writes.
        let styled = Speech {
            style: "warm".into(),
            ..w.clone()
        };
        assert_eq!(styled.problem().unwrap().1, IDC_P_STYLE);
        let avoid = Speech {
            write: false,
            style: String::new(),
            avoid: "polka".into(),
            ..w
        };
        assert_eq!(avoid.problem().unwrap().1, IDC_P_AVOID);
        assert_eq!(Speech::default().problem().unwrap().1, IDC_P_WORDS);
        assert!(s.carried().words.is_empty());
    }

    #[test]
    fn ids_match_the_template() {
        let rc = include_str!("../blisstudio.rc");
        let id = |name: &str| -> i32 {
            let line = rc
                .lines()
                .find(|l| l.starts_with(&format!("#define {name} ")))
                .unwrap_or_else(|| panic!("{name} is not in the template"));
            line.split_whitespace().nth(2).unwrap().parse().unwrap()
        };
        assert_eq!(id("IDD_SOUND"), IDD_SOUND as i32);
        assert_eq!(id("IDD_SPEECH"), IDD_SPEECH as i32);
        assert_eq!(id("IDD_STEMS"), IDD_STEMS as i32);
        for (name, value) in [
            ("IDC_S_ABOUT", IDC_S_ABOUT),
            ("IDC_S_DESC", IDC_S_DESC),
            ("IDC_S_LOOP", IDC_S_LOOP),
            ("IDC_S_TEMPO", IDC_S_TEMPO),
            ("IDC_S_KEY", IDC_S_KEY),
            ("IDC_S_TITLE", IDC_S_TITLE),
            ("IDC_P_ABOUT", IDC_P_ABOUT),
            ("IDC_P_EXACT", IDC_P_EXACT),
            ("IDC_P_WRITE", IDC_P_WRITE),
            ("IDC_P_WORDS", IDC_P_WORDS),
            ("IDC_P_STYLE", IDC_P_STYLE),
            ("IDC_P_AVOID", IDC_P_AVOID),
            ("IDC_P_VOICE", IDC_P_VOICE),
            ("IDC_P_MUSIC", IDC_P_MUSIC),
            ("IDC_P_LENGTH", IDC_P_LENGTH),
            ("IDC_P_WORKSPACE", IDC_P_WORKSPACE),
            ("IDC_P_TITLE", IDC_P_TITLE),
            ("IDC_T_ABOUT", IDC_T_ABOUT),
            ("IDC_T_TWO", IDC_T_TWO),
            ("IDC_T_TWELVE", IDC_T_TWELVE),
            ("IDC_T_WAV", IDC_T_WAV),
            ("IDC_T_MP3", IDC_T_MP3),
            ("IDC_T_LEAVE", IDC_T_LEAVE),
        ] {
            assert_eq!(id(name), value, "{name}");
        }
    }
}
