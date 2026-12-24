//! The Remix window: a new song made from one already made. A cover (the
//! song in a new style or voice), an extension (more of it, from a time), a
//! mashup (it blended with another), or an edit described in words (Suno
//! changes what it is told to). Each is charged to the user's song credits;
//! nothing is spent until Create is pressed.
//!
//! As in the Create window, every label sits just before its box, and the
//! boxes that do not apply to this kind of remix are hidden, so Tab never
//! reaches them. What cannot be sent is refused with what is wrong and how
//! to put it right, and focus goes to the box (accessible-windows-apps).

// Written for Rust 2021, where an unsafe fn's body is unsafe throughout.
#![allow(unsafe_op_in_unsafe_fn)]

use serde_json::{Value, json};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

use crate::create::{check, checked, chosen, fill, home_line, item, number};
use crate::drafts::{self, Field};
use crate::message;
use crate::suno::Group;
use crate::ui::{focus, get_text, set_text};

const IDD_REMIX: u16 = 130;
const IDC_R_ABOUT: i32 = 1200;
const IDC_R_WORDS_LABEL: i32 = 1201;
const IDC_R_WORDS: i32 = 1202;
const IDC_R_OTHER_LABEL: i32 = 1203;
const IDC_R_OTHER: i32 = 1204;
const IDC_R_AT_LABEL: i32 = 1205;
const IDC_R_AT: i32 = 1206;
const IDC_R_KEEP: i32 = 1207;
const IDC_R_LYRICS_LABEL: i32 = 1208;
const IDC_R_LYRICS: i32 = 1209;
const IDC_R_STYLE_LABEL: i32 = 1210;
const IDC_R_STYLE: i32 = 1211;
const IDC_R_TITLE_LABEL: i32 = 1212;
const IDC_R_TITLE: i32 = 1213;
const IDC_R_INSTRUMENTAL: i32 = 1214;
const IDC_R_MODEL: i32 = 1215;
const IDC_R_LENGTH: i32 = 1216;
const IDC_R_WEIRD: i32 = 1217;
const IDC_R_AVOID_LABEL: i32 = 1218;
const IDC_R_AVOID: i32 = 1219;
const IDC_R_INFLUENCE_LABEL: i32 = 1220;
const IDC_R_INFLUENCE: i32 = 1221;
const IDC_R_AUDIO_LABEL: i32 = 1222;
const IDC_R_AUDIO: i32 = 1223;
const IDC_R_VARIETY_LABEL: i32 = 1224;
const IDC_R_VARIETY: i32 = 1225;
const IDC_R_WORKSPACE: i32 = 1226;
const IDC_R_MAX: i32 = 1227;
const IDC_R_VOICE_LABEL: i32 = 1228;
const IDC_R_VOICE: i32 = 1229;

const VARIETIES: [&str; 6] = [
    "The model's default",
    "Off",
    "Normal",
    "High",
    "Extra",
    "Max",
];

/// What is made from the song.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Kind {
    /// The song again, in a new style or voice.
    #[default]
    Cover,
    /// More of the song, from a time in it.
    Extend,
    /// The song blended with another.
    Mashup,
    /// The song changed as described, such as "add a saxophone solo".
    Words,
}

impl Kind {
    /// The Suno tool that makes it.
    pub fn tool(self) -> &'static str {
        match self {
            Kind::Cover => "audio-covers-create",
            Kind::Extend => "audio-extensions-create",
            Kind::Mashup => "audio-mashups-create",
            Kind::Words => "audio-create",
        }
    }

    fn caption(self) -> &'static str {
        match self {
            Kind::Cover => "Cover - BlisStudio",
            Kind::Extend => "Extend - BlisStudio",
            Kind::Mashup => "Mash up - BlisStudio",
            Kind::Words => "Edit with words - BlisStudio",
        }
    }

    /// The boxes shown for it, with their labels.
    fn shows(self) -> &'static [i32] {
        match self {
            Kind::Cover => &[
                IDC_R_KEEP,
                IDC_R_LYRICS_LABEL,
                IDC_R_LYRICS,
                IDC_R_STYLE_LABEL,
                IDC_R_STYLE,
                IDC_R_VOICE_LABEL,
                IDC_R_VOICE,
                IDC_R_AVOID_LABEL,
                IDC_R_AVOID,
                IDC_R_INFLUENCE_LABEL,
                IDC_R_INFLUENCE,
                IDC_R_AUDIO_LABEL,
                IDC_R_AUDIO,
                IDC_R_VARIETY_LABEL,
                IDC_R_VARIETY,
                IDC_R_MAX,
            ],
            Kind::Extend => &[
                IDC_R_AT_LABEL,
                IDC_R_AT,
                IDC_R_LYRICS_LABEL,
                IDC_R_LYRICS,
                IDC_R_STYLE_LABEL,
                IDC_R_STYLE,
                IDC_R_INSTRUMENTAL,
                IDC_R_VOICE_LABEL,
                IDC_R_VOICE,
                IDC_R_AVOID_LABEL,
                IDC_R_AVOID,
                IDC_R_INFLUENCE_LABEL,
                IDC_R_INFLUENCE,
                IDC_R_AUDIO_LABEL,
                IDC_R_AUDIO,
                IDC_R_VARIETY_LABEL,
                IDC_R_VARIETY,
                IDC_R_MAX,
            ],
            Kind::Mashup => &[
                IDC_R_OTHER_LABEL,
                IDC_R_OTHER,
                IDC_R_KEEP,
                IDC_R_LYRICS_LABEL,
                IDC_R_LYRICS,
                IDC_R_STYLE_LABEL,
                IDC_R_STYLE,
                IDC_R_AVOID_LABEL,
                IDC_R_AVOID,
                IDC_R_INFLUENCE_LABEL,
                IDC_R_INFLUENCE,
                IDC_R_AUDIO_LABEL,
                IDC_R_AUDIO,
                IDC_R_VARIETY_LABEL,
                IDC_R_VARIETY,
                IDC_R_MAX,
            ],
            Kind::Words => &[IDC_R_WORDS_LABEL, IDC_R_WORDS],
        }
    }
}

/// Every box that only some kinds show.
const SOMETIMES: [i32; 23] = [
    IDC_R_VOICE_LABEL,
    IDC_R_VOICE,
    IDC_R_WORDS_LABEL,
    IDC_R_WORDS,
    IDC_R_OTHER_LABEL,
    IDC_R_OTHER,
    IDC_R_AT_LABEL,
    IDC_R_AT,
    IDC_R_KEEP,
    IDC_R_LYRICS_LABEL,
    IDC_R_LYRICS,
    IDC_R_STYLE_LABEL,
    IDC_R_STYLE,
    IDC_R_INSTRUMENTAL,
    IDC_R_AVOID_LABEL,
    IDC_R_AVOID,
    IDC_R_INFLUENCE_LABEL,
    IDC_R_INFLUENCE,
    IDC_R_AUDIO_LABEL,
    IDC_R_AUDIO,
    IDC_R_VARIETY_LABEL,
    IDC_R_VARIETY,
    IDC_R_MAX,
];

/// What a draft of this window holds: all but the workspace, which follows
/// the one shown, and the time to continue from, which is last and left out
/// when the Play window gave one.
const DRAFTED: [Field; 17] = [
    Field::Words(IDC_R_WORDS),
    Field::Words(IDC_R_LYRICS),
    Field::Words(IDC_R_STYLE),
    Field::Words(IDC_R_TITLE),
    Field::Words(IDC_R_AVOID),
    Field::Tick(IDC_R_KEEP),
    Field::Tick(IDC_R_INSTRUMENTAL),
    Field::Tick(IDC_R_MAX),
    Field::Pick(IDC_R_OTHER),
    Field::Pick(IDC_R_MODEL),
    Field::Pick(IDC_R_VOICE),
    Field::Pick(IDC_R_VARIETY),
    Field::Number(IDC_R_LENGTH),
    Field::Number(IDC_R_WEIRD),
    Field::Number(IDC_R_INFLUENCE),
    Field::Number(IDC_R_AUDIO),
    Field::Number(IDC_R_AT),
];

/// A song, as the remix needs it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Source {
    pub id: String,
    /// What the list calls it, such as "Bubu-Bubu v2".
    pub name: String,
    /// Seconds; zero if not known.
    pub duration: f64,
    pub style: String,
}

/// What the user asked for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Remix {
    pub kind: Kind,
    pub source: Source,
    /// The song mashed up with it.
    pub other: Option<Source>,
    /// Extend: where to carry on from, in seconds; None for the end.
    pub at: Option<f64>,
    /// Edit with words: the change, described.
    pub words: String,
    pub lyrics: String,
    /// Cover or mashup: with no lyrics typed, sing the songs' own. Without
    /// lyrics, Suno makes either an instrumental (milestone 5 test: a mashup
    /// of two sung songs had no singing).
    pub keep_lyrics: bool,
    pub style: String,
    pub avoid: String,
    pub title: String,
    /// Extend: no singing in what is added.
    pub instrumental: bool,
    pub model: Option<String>,
    /// One of the user's custom models, instead of `model`.
    pub custom_model: Option<Group>,
    /// Cover or extend: one of the user's suno.com voices, to sing in.
    pub voice: Option<Group>,
    pub length: Option<u32>,
    /// Percent, 0 to 100; None for the default.
    pub weirdness: Option<u32>,
    pub influence: Option<u32>,
    pub audio: Option<u32>,
    pub variety: Option<u32>,
    pub workspace: Option<Group>,
    pub max_mode: bool,
}

/// "1:05", "65" or "1:05.5" as seconds.
pub fn parse_time(text: &str) -> Option<f64> {
    let t = text.trim();
    let (m, s) = match t.split_once(':') {
        Some((m, s)) => (m.trim().parse::<u32>().ok()?, s.trim()),
        None => (0, t),
    };
    let secs: f64 = s.parse().ok()?;
    if !(0.0..f64::INFINITY).contains(&secs) || (t.contains(':') && secs >= 60.0) {
        return None;
    }
    Some(m as f64 * 60.0 + secs)
}

/// Seconds as "1:05".
fn clock(secs: f64) -> String {
    let s = secs.max(0.0).round() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

impl Remix {
    /// The name of its draft (drafts.rs): one for each song and kind.
    pub fn draft_key(&self) -> String {
        let kind = match self.kind {
            Kind::Cover => "cover",
            Kind::Extend => "extend",
            Kind::Mashup => "mashup",
            Kind::Words => "words",
        };
        format!("{kind}:{}", self.source.id)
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
        match self.kind {
            Kind::Words => {
                if self.words.trim().is_empty() {
                    return Some((
                        "Say what to change, such as \"add a saxophone solo\" or \"make the chorus louder\". Then press Create.".into(),
                        IDC_R_WORDS,
                    ));
                }
                if let Some(p) =
                    too_long("description of the change", &self.words, 3000, IDC_R_WORDS)
                {
                    return Some(p);
                }
            }
            Kind::Mashup if self.other.is_none() => {
                return Some((
                    "Choose the song to mash it up with. Then press Create.".into(),
                    IDC_R_OTHER,
                ));
            }
            Kind::Extend if self.instrumental && self.voice.is_some() => {
                return Some((
                    "A voice always sings, so what is added in your own voice cannot be instrumental. Untick Instrumental, or choose Suno chooses for the voice. Then press Create.".into(),
                    IDC_R_INSTRUMENTAL,
                ));
            }
            Kind::Extend => {
                if let Some(at) = self.at {
                    let end = self.source.duration;
                    if at < 0.4 || (end > 0.0 && at > end) {
                        let upto = if end > 0.0 {
                            format!(" and {}", clock(end))
                        } else {
                            String::new()
                        };
                        return Some((
                            format!(
                                "Continue from must be a time in the song, between 0:01{upto}, such as 1:30, or blank for its end. Change it, then press Create."
                            ),
                            IDC_R_AT,
                        ));
                    }
                }
            }
            _ => {}
        }
        if self.kind != Kind::Words
            && let Some(p) = [
                too_long("lyrics", &self.lyrics, 5000, IDC_R_LYRICS),
                too_long("style", &self.style, 1000, IDC_R_STYLE),
                too_long("list of styles to avoid", &self.avoid, 1000, IDC_R_AVOID),
            ]
            .into_iter()
            .flatten()
            .next()
        {
            return Some(p);
        }
        too_long("title", &self.title, 256, IDC_R_TITLE)
    }

    /// The arguments for its tool. `lyrics`: the song's own, to sing in a
    /// cover when none were typed; `end`: the song's length, to extend from
    /// its end when no time was given.
    pub fn args(&self, own_lyrics: &str, end: f64) -> Value {
        let mut a = json!({});
        let words = self.kind == Kind::Words;
        if words {
            a["reference_audio_ids"] = json!([self.source.id]);
            a["description"] = json!(self.words.trim());
        } else {
            a["id"] = json!(self.source.id);
            let lyrics = if self.needs_lyrics() {
                own_lyrics.trim()
            } else {
                self.lyrics.trim()
            };
            if !lyrics.is_empty() {
                a["lyrics"] = json!(lyrics);
            }
            if !self.style.trim().is_empty() {
                a["style"] = json!(self.style.trim());
            }
            if !self.avoid.trim().is_empty() {
                a["negative_style"] = json!(self.avoid.trim());
            }
            if self.max_mode {
                a["max_mode"] = json!(true);
            }
        }
        match self.kind {
            Kind::Extend => {
                // The very end may leave Suno nothing to carry on from, so
                // a moment before it.
                let at = self
                    .at
                    .unwrap_or(((end - 0.5) * 10.0).floor() / 10.0)
                    .max(0.4);
                a["continue_at"] = json!(at);
                if self.instrumental {
                    a["instrumental"] = json!(true);
                }
            }
            Kind::Mashup => {
                if let Some(o) = &self.other {
                    a["additional_audio_id"] = json!(o.id);
                }
            }
            _ => {}
        }
        if !self.title.trim().is_empty() {
            a["title"] = json!(self.title.trim());
        }
        if let Some(c) = &self.custom_model {
            a["custom_model_id"] = json!(c.id);
        } else if let Some(m) = &self.model {
            a["model"] = json!(m);
        }
        if let Some(v) = &self.voice
            && matches!(self.kind, Kind::Cover | Kind::Extend)
        {
            a["voice_id"] = json!(v.id);
        }
        if let Some(s) = self.length {
            a["duration"] = json!(s);
        }
        if let Some(w) = &self.workspace {
            a["workspace_id"] = json!(w.id);
        }
        let mut controls = json!({});
        if let Some(w) = self.weirdness {
            controls["weirdness"] = json!(w as f64 / 100.0);
        }
        if !words {
            if let Some(i) = self.influence {
                controls["style_influence"] = json!(i as f64 / 100.0);
            }
            if let Some(i) = self.audio {
                controls["audio_influence"] = json!(i as f64 / 100.0);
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

    /// Whether the song's own lyrics must be fetched first.
    pub fn needs_lyrics(&self) -> bool {
        matches!(self.kind, Kind::Cover | Kind::Mashup)
            && self.keep_lyrics
            && self.lyrics.trim().is_empty()
    }

    /// Whether the song's length must be fetched first.
    pub fn needs_length(&self) -> bool {
        self.kind == Kind::Extend && self.at.is_none() && self.source.duration <= 0.0
    }

    /// A few words for what is being made.
    pub fn summary(&self) -> String {
        let name = &self.source.name;
        match self.kind {
            Kind::Cover => format!("a cover of {name}"),
            Kind::Extend => match self.at {
                Some(at) => format!("an extension of {name} from {}", clock(at)),
                None => format!("an extension of {name} from its end"),
            },
            Kind::Mashup => format!(
                "a mashup of {name} and {}",
                self.other
                    .as_ref()
                    .map_or("another song", |o| o.name.as_str())
            ),
            Kind::Words => {
                let w: Vec<&str> = self.words.split_whitespace().take(8).collect();
                let more = if self.words.split_whitespace().count() > 8 {
                    "..."
                } else {
                    ""
                };
                format!("{name}, changed: {}{more}", w.join(" "))
            }
        }
    }

    /// Settings kept from the last remix, for the next: never what was
    /// typed for one song in particular.
    pub fn carried(&self) -> Remix {
        Remix {
            model: self.model.clone(),
            custom_model: self.custom_model.clone(),
            voice: self.voice.clone(),
            weirdness: self.weirdness,
            influence: self.influence,
            audio: self.audio,
            variety: self.variety,
            workspace: self.workspace.clone(),
            keep_lyrics: self.keep_lyrics,
            ..Remix::default()
        }
    }
}

struct Asked<'a> {
    remix: Remix,
    /// The songs it can be mashed up with.
    others: &'a [Source],
    offer: &'a crate::create::Offer,
    workspaces: &'a [Group],
    credits: Option<i64>,
}

/// The Remix window for `start`, whose kind and source are set, with the
/// settings carried from last time. `others`: the songs it can be mashed up
/// with. The remix, or None if the user cancelled.
pub fn ask(
    owner: HWND,
    start: Remix,
    others: &[Source],
    offer: &crate::create::Offer,
    workspaces: &[Group],
    credits: Option<i64>,
) -> Option<Remix> {
    let mut asked = Asked {
        remix: start,
        others,
        offer,
        workspaces,
        credits,
    };
    let ok = unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        DialogBoxParamW(
            Some(instance.into()),
            PCWSTR(IDD_REMIX as usize as *const u16),
            Some(owner),
            Some(proc),
            LPARAM(&mut asked as *mut Asked as isize),
        ) == IDOK.0 as isize
    };
    ok.then_some(asked.remix)
}

/// What the window says at its top: what will be made, and what it costs.
fn about(r: &Remix, credits: Option<i64>) -> String {
    let name = &r.source.name;
    let what = match r.kind {
        Kind::Cover => format!("A cover of {name}: the song again, in a new style or voice."),
        Kind::Extend => format!(
            "An extension of {name}: more of it, from the time you give. Get the whole song, in the Create menu, then joins them, free."
        ),
        Kind::Mashup => format!("A mashup of {name} with another song."),
        Kind::Words => format!("{name}, changed as you describe."),
    };
    let cost = match credits {
        Some(n) => format!(" Suno usually makes two songs, from your song credits; you have {n}."),
        None => " Suno usually makes two songs, from your song credits.".into(),
    };
    format!("{what}{cost}")
}

unsafe fn init(hwnd: HWND, a: &Asked) {
    let r = &a.remix;
    let caption = crate::wide(r.kind.caption());
    let _ = SetWindowTextW(hwnd, PCWSTR(caption.as_ptr()));
    set_text(hwnd, IDC_R_ABOUT, &about(r, a.credits));
    set_text(hwnd, IDC_R_WORDS, &r.words);
    let names: Vec<String> = a.others.iter().map(|o| o.name.clone()).collect();
    let mut choose = vec!["Choose a song".to_string()];
    choose.extend(names);
    let at = r
        .other
        .as_ref()
        .and_then(|o| a.others.iter().position(|x| x.id == o.id))
        .map_or(0, |i| i + 1);
    fill(hwnd, IDC_R_OTHER, &choose, at);
    set_text(hwnd, IDC_R_AT, &r.at.map(clock).unwrap_or_default());
    check(hwnd, IDC_R_KEEP, r.keep_lyrics);
    if r.kind == Kind::Mashup {
        set_text(
            hwnd,
            IDC_R_KEEP,
            "&Sing both songs' lyrics, one after the other, if no others are typed below",
        );
    }
    let lyrics_label = match r.kind {
        Kind::Extend => "&Lyrics for what is added, or blank for Suno to carry on the song's own:",
        Kind::Cover => "&Lyrics to sing instead, a line each, or blank:",
        _ => "&Lyrics, a line each, or blank:",
    };
    set_text(hwnd, IDC_R_LYRICS_LABEL, lyrics_label);
    set_text(hwnd, IDC_R_LYRICS, &r.lyrics);
    crate::lyricskeys::attach(item(hwnd, IDC_R_LYRICS));
    set_text(hwnd, IDC_R_STYLE, &r.style);
    set_text(
        hwnd,
        IDC_R_TITLE_LABEL,
        match r.kind {
            Kind::Cover | Kind::Extend => "&Title, or blank to keep the song's own:",
            _ => "&Title, or blank for Suno to give one:",
        },
    );
    set_text(hwnd, IDC_R_TITLE, &r.title);
    check(hwnd, IDC_R_INSTRUMENTAL, r.instrumental);
    let (models, at) = a
        .offer
        .model_lines(r.model.as_deref(), r.custom_model.as_ref());
    fill(hwnd, IDC_R_MODEL, &models, at);
    let mut voices = vec!["Suno chooses".to_string()];
    voices.extend(a.offer.voice_lines());
    let at = a.offer.voice_index(r.voice.as_ref()).map_or(0, |i| i + 1);
    fill(hwnd, IDC_R_VOICE, &voices, at);
    let text = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
    set_text(hwnd, IDC_R_LENGTH, &text(r.length));
    set_text(hwnd, IDC_R_WEIRD, &text(r.weirdness));
    set_text(hwnd, IDC_R_AVOID, &r.avoid);
    set_text(hwnd, IDC_R_INFLUENCE, &text(r.influence));
    set_text(hwnd, IDC_R_AUDIO, &text(r.audio));
    let varieties: Vec<String> = VARIETIES.iter().map(|v| v.to_string()).collect();
    fill(
        hwnd,
        IDC_R_VARIETY,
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
    fill(hwnd, IDC_R_WORKSPACE, &spaces, at);
    check(hwnd, IDC_R_MAX, r.max_mode);
    let drafted = if r.at.is_some() {
        &DRAFTED[..DRAFTED.len() - 1]
    } else {
        &DRAFTED[..]
    };
    let clear = drafts::Clear::Own(match r.kind {
        // The song keeps its words, as the first time.
        Kind::Cover | Kind::Mashup => &[IDC_R_KEEP],
        _ => &[],
    });
    drafts::open(hwnd, &r.draft_key(), drafted, clear);
    let shown = r.kind.shows();
    for id in SOMETIMES {
        let on = shown.contains(&id);
        let _ = ShowWindow(item(hwnd, id), if on { SW_SHOW } else { SW_HIDE });
    }
    let first = match r.kind {
        Kind::Words => IDC_R_WORDS,
        Kind::Mashup => IDC_R_OTHER,
        Kind::Extend => IDC_R_AT,
        Kind::Cover => IDC_R_KEEP,
    };
    focus(hwnd, first);
}

/// The boxes read into a remix, or what is wrong and where.
unsafe fn read(hwnd: HWND, a: &Asked) -> Result<Remix, (String, i32)> {
    let num = |id: i32, lo: u32, hi: u32, what: &str| {
        number(&get_text(hwnd, id), lo, hi).map_err(|_| {
            (
                format!("{what} must be a whole number from {lo} to {hi}, or left blank. Change it, then press Create."),
                id,
            )
        })
    };
    let at_text = get_text(hwnd, IDC_R_AT);
    let at = if at_text.trim().is_empty() {
        None
    } else {
        Some(parse_time(&at_text).ok_or_else(|| {
            (
                "Continue from must be a time such as 1:30, or a number of seconds such as 90, or blank for the song's end. Change it, then press Create.".to_string(),
                IDC_R_AT,
            )
        })?)
    };
    let old = &a.remix;
    let (model, custom_model) = a.offer.model_at(chosen(hwnd, IDC_R_MODEL));
    let r = Remix {
        kind: old.kind,
        source: old.source.clone(),
        other: chosen(hwnd, IDC_R_OTHER)
            .checked_sub(1)
            .and_then(|i| a.others.get(i).cloned()),
        at,
        words: get_text(hwnd, IDC_R_WORDS),
        lyrics: get_text(hwnd, IDC_R_LYRICS),
        keep_lyrics: checked(hwnd, IDC_R_KEEP),
        style: get_text(hwnd, IDC_R_STYLE),
        avoid: get_text(hwnd, IDC_R_AVOID),
        title: get_text(hwnd, IDC_R_TITLE),
        instrumental: checked(hwnd, IDC_R_INSTRUMENTAL),
        model,
        custom_model,
        voice: chosen(hwnd, IDC_R_VOICE)
            .checked_sub(1)
            .and_then(|i| a.offer.voices.get(i).cloned()),
        length: num(IDC_R_LENGTH, 15, 360, "The length in seconds")?,
        weirdness: num(IDC_R_WEIRD, 0, 100, "Weirdness")?,
        influence: num(IDC_R_INFLUENCE, 0, 100, "Style influence")?,
        audio: num(IDC_R_AUDIO, 0, 100, "Audio influence")?,
        variety: chosen(hwnd, IDC_R_VARIETY).checked_sub(1).map(|v| v as u32),
        workspace: chosen(hwnd, IDC_R_WORKSPACE)
            .checked_sub(1)
            .and_then(|i| a.workspaces.get(i).cloned()),
        max_mode: checked(hwnd, IDC_R_MAX),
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
                x if x == IDOK.0 => {
                    match read(hwnd, a) {
                        Ok(r) => {
                            a.remix = r;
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
                    let home = home_line(a.workspaces, a.offer.home.as_ref());
                    drafts::clear(hwnd, Some((IDC_R_WORKSPACE, home)), || {});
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

#[cfg(test)]
mod tests {
    use super::*;

    fn song() -> Source {
        Source {
            id: "s1".into(),
            name: "Night v2".into(),
            duration: 120.0,
            style: "jazz".into(),
        }
    }

    #[test]
    fn a_cover_sings_the_songs_own_lyrics_unless_others_are_typed() {
        let r = Remix {
            kind: Kind::Cover,
            source: song(),
            keep_lyrics: true,
            style: "punk".into(),
            audio: Some(30),
            ..Default::default()
        };
        assert!(r.needs_lyrics());
        assert_eq!(
            r.args("La la", 0.0),
            json!({ "id": "s1", "lyrics": "La la", "style": "punk", "controls": { "audio_influence": 0.3 } })
        );
        let typed = Remix {
            lyrics: "Oh oh".into(),
            ..r.clone()
        };
        assert!(!typed.needs_lyrics());
        assert_eq!(typed.args("La la", 0.0)["lyrics"], json!("Oh oh"));
        let bare = Remix {
            keep_lyrics: false,
            ..r
        };
        assert!(bare.args("La la", 0.0).get("lyrics").is_none());
    }

    #[test]
    fn an_extension_carries_on_from_a_time_or_near_the_end() {
        let r = Remix {
            kind: Kind::Extend,
            source: song(),
            instrumental: true,
            ..Default::default()
        };
        assert_eq!(
            r.args("", 120.0),
            json!({ "id": "s1", "continue_at": 119.5, "instrumental": true })
        );
        let at = Remix {
            at: Some(65.0),
            ..r.clone()
        };
        assert_eq!(at.args("", 120.0)["continue_at"], json!(65.0));
        assert!(!r.needs_length());
        let unknown = Remix {
            source: Source {
                duration: 0.0,
                ..song()
            },
            ..r
        };
        assert!(unknown.needs_length());
        let late = Remix {
            at: Some(200.0),
            ..at
        };
        assert_eq!(late.problem().unwrap().1, IDC_R_AT);
    }

    #[test]
    fn a_mashup_needs_its_second_song() {
        let r = Remix {
            kind: Kind::Mashup,
            source: song(),
            ..Default::default()
        };
        assert_eq!(r.problem().unwrap().1, IDC_R_OTHER);
        let with = Remix {
            other: Some(Source {
                id: "s2".into(),
                name: "Day".into(),
                ..Default::default()
            }),
            ..r
        };
        assert_eq!(with.problem(), None);
        assert_eq!(
            with.args("", 0.0),
            json!({ "id": "s1", "additional_audio_id": "s2" })
        );
        let sung = Remix {
            keep_lyrics: true,
            ..with.clone()
        };
        assert!(sung.needs_lyrics());
        assert_eq!(sung.args("La\n\nDa", 0.0)["lyrics"], json!("La\n\nDa"));
        assert_eq!(with.summary(), "a mashup of Night v2 and Day");
    }

    #[test]
    fn an_edit_with_words_refers_to_the_song_and_sends_no_style() {
        let r = Remix {
            kind: Kind::Words,
            source: song(),
            words: "add a saxophone solo".into(),
            style: "left over".into(),
            influence: Some(50),
            weirdness: Some(10),
            ..Default::default()
        };
        assert_eq!(
            r.args("", 0.0),
            json!({ "reference_audio_ids": ["s1"], "description": "add a saxophone solo", "controls": { "weirdness": 0.1 } })
        );
        let empty = Remix {
            words: " ".into(),
            ..r
        };
        assert_eq!(empty.problem().unwrap().1, IDC_R_WORDS);
    }

    #[test]
    fn times_read_as_minutes_and_seconds() {
        assert_eq!(parse_time("1:05"), Some(65.0));
        assert_eq!(parse_time(" 90 "), Some(90.0));
        assert_eq!(parse_time("1:05.5"), Some(65.5));
        assert_eq!(parse_time("1:75"), None);
        assert_eq!(parse_time("soon"), None);
        assert_eq!(clock(65.4), "1:05");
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
        assert_eq!(id("IDD_REMIX"), IDD_REMIX as i32);
        for (name, value) in [
            ("IDC_R_ABOUT", IDC_R_ABOUT),
            ("IDC_R_WORDS_LABEL", IDC_R_WORDS_LABEL),
            ("IDC_R_WORDS", IDC_R_WORDS),
            ("IDC_R_OTHER_LABEL", IDC_R_OTHER_LABEL),
            ("IDC_R_OTHER", IDC_R_OTHER),
            ("IDC_R_AT_LABEL", IDC_R_AT_LABEL),
            ("IDC_R_AT", IDC_R_AT),
            ("IDC_R_KEEP", IDC_R_KEEP),
            ("IDC_R_LYRICS_LABEL", IDC_R_LYRICS_LABEL),
            ("IDC_R_LYRICS", IDC_R_LYRICS),
            ("IDC_R_VOICE_LABEL", IDC_R_VOICE_LABEL),
            ("IDC_R_VOICE", IDC_R_VOICE),
            ("IDC_R_STYLE_LABEL", IDC_R_STYLE_LABEL),
            ("IDC_R_STYLE", IDC_R_STYLE),
            ("IDC_R_TITLE_LABEL", IDC_R_TITLE_LABEL),
            ("IDC_R_TITLE", IDC_R_TITLE),
            ("IDC_R_INSTRUMENTAL", IDC_R_INSTRUMENTAL),
            ("IDC_R_MODEL", IDC_R_MODEL),
            ("IDC_R_LENGTH", IDC_R_LENGTH),
            ("IDC_R_WEIRD", IDC_R_WEIRD),
            ("IDC_R_AVOID_LABEL", IDC_R_AVOID_LABEL),
            ("IDC_R_AVOID", IDC_R_AVOID),
            ("IDC_R_INFLUENCE_LABEL", IDC_R_INFLUENCE_LABEL),
            ("IDC_R_INFLUENCE", IDC_R_INFLUENCE),
            ("IDC_R_AUDIO_LABEL", IDC_R_AUDIO_LABEL),
            ("IDC_R_AUDIO", IDC_R_AUDIO),
            ("IDC_R_VARIETY_LABEL", IDC_R_VARIETY_LABEL),
            ("IDC_R_VARIETY", IDC_R_VARIETY),
            ("IDC_R_WORKSPACE", IDC_R_WORKSPACE),
            ("IDC_R_MAX", IDC_R_MAX),
        ] {
            assert_eq!(id(name), value, "{name}");
        }
    }

    #[test]
    fn only_settings_are_carried_to_the_next() {
        let r = Remix {
            kind: Kind::Extend,
            source: song(),
            lyrics: "La".into(),
            model: Some("v6".into()),
            weirdness: Some(20),
            ..Default::default()
        };
        let c = r.carried();
        assert_eq!(c.model, Some("v6".into()));
        assert_eq!(c.weirdness, Some(20));
        assert!(c.lyrics.is_empty() && c.source.id.is_empty());
    }
}
