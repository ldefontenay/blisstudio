//! The Play window, opened by Enter on a song that can be played here: its
//! sound, with Play or pause, Back and Forward 10 seconds, and the arrow keys
//! for 2 seconds; Up and Down for the volume, Shift with them for the speed;
//! Page Down and Page Up for the next or previous song in the list.
//!
//! From VidFetch's listen.rs, which is Video Scribe's (same author, MIT),
//! where each behaviour was settled with its user:
//!
//! - Every move is said out loud, as the window has nothing to see. Except a
//!   skip while playing: the sound says where it is, and a time over it is
//!   clutter; T says it on request. The Where playing is box holds the same,
//!   for reading at any time, and is kept current even while it has focus.
//! - Nothing is said as it opens ("absolutely nothing announced"), and JAWS
//!   is hushed as it starts reading the window; only "Please wait" while the
//!   sound is still coming.
//! - The window stays open from one song to the next, so only the next one's
//!   name is said.
//!
//! What is BlisStudio's own: the sound always comes from Suno as a signed
//! link, which lasts about an hour. When a link fails, after a long pause, a
//! fresh one is asked for once, and playing carries on from the same place.
//! YouTube's chapters, fetching a whole file and carrying on where the user
//! stopped last time are VidFetch's, and left out.
//!
//! The song can be left playing (F6): the window is hidden, not closed, and
//! its timer goes on, so everything here works as before, with the main
//! window free. The function keys then reach the song from any window of
//! BlisStudio's (`Do`), and nothing is said unless asked (log entry 27,
//! item 28).
//!
//! A song never downloaded can play through suno.com's own player instead,
//! when the user has turned that on (web.rs); the keys are the same.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetKeyState, IsWindowEnabled, VK_CONTROL, VK_DOWN, VK_END, VK_HOME, VK_LEFT,
    VK_MENU, VK_NEXT, VK_PRIOR, VK_RIGHT, VK_SHIFT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PCWSTR;

use crate::player::{Player, SPEED_STEP};
use crate::ui::{focus, set_text};
use crate::web::WebPlayer;
use crate::wide;

const IDD_PLAY: u16 = 110;
const IDC_L_WHERE: i32 = 1060;
const IDC_L_PLAY: i32 = 1061;
const IDC_L_BACK: i32 = 1062;
const IDC_L_FORWARD: i32 = 1063;
const IDC_L_KEYS: i32 = 1064;
const IDC_L_LEAVE: i32 = 1065;

/// What the keys do, in a box to read, not said as the window opens.
const KEYS: &str = "Left and Right arrows: move 2 seconds back or forward.\r\n\
                    Home: start of the song. End: move to 10 seconds before the end.\r\n\
                    T: time elapsed.\r\n\
                    Up and Down arrows: adjust volume.\r\n\
                    Shift with Up and Down arrows: adjust speed.\r\n\
                    Page Down and Page Up: next or previous song in the list.\r\n\
                    Ctrl+D: download the song.\r\n\
                    Ctrl+L: like the song, or take the like away.\r\n\
                    Delete: mark the song for the trash, or take the mark off. It goes there when you close or leave the player.\r\n\
                    Ctrl+E: extend the song from here, in the Extend window.\r\n\
                    Ctrl+B: about the music. Ctrl+K: ask Suno about this song.\r\n\
                    L: say the line being sung. Shift+L: read along, each line said as it starts.\r\n\
                    Ctrl+G: what is going on, such as songs being made.\r\n\
                    Shift+F10, or the Applications key: all of these in a menu.\r\n\
                    Tab out of this help box to make sure these keys work reliably.\r\n\
                    F6: leave the song playing, and go back to the list. F6 there comes back here.\r\n\
                    These work here and in the rest of BlisStudio: F7: pause/resume. F8: what is playing. F9 and Shift+F9: next or previous song. F11 and F12: quieter or louder. Shift+F7: stop.\r\n\
                    Escape: stop the song and close the player.";

/// Posted to the main window when the Play window is over, or left with its
/// song playing: WPARAM is one of the three below.
pub const WM_PLAY_OVER: u32 = WM_APP + 20;
/// Closed while it was shown.
pub const CLOSED: usize = 0;
/// Left, with the song playing on.
pub const LEFT: usize = 1;
/// Over while out of sight: stopped, ended or failed.
pub const OVER_UNSEEN: usize = 2;

/// Posted to the Play window by itself: it is closed, and goes once nothing
/// is using it.
const WM_GONE: u32 = WM_APP + 21;

/// Posted to the main window when F11 or F12 moved the volume songs are
/// lowered to outside the Play window: WPARAM is the percentage.
pub const WM_PLAY_LEVEL: u32 = WM_APP + 22;

/// What can be asked of the song from any window of BlisStudio's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    /// Leave the Play window with the song playing, or come back to it.
    Window,
    Pause,
    Stop,
    What,
    Next,
    Previous,
    Quieter,
    Louder,
}

/// The function key that asks it, if `key` is one.
pub fn key_for(key: u16, shift: bool) -> Option<Do> {
    Some(match (key, shift) {
        (0x75, false) => Do::Window,
        (0x76, false) => Do::Pause,
        (0x76, true) => Do::Stop,
        (0x77, false) => Do::What,
        (0x78, false) => Do::Next,
        (0x78, true) => Do::Previous,
        (0x7A, false) => Do::Quieter,
        (0x7B, false) => Do::Louder,
        _ => return None,
    })
}

/// The timer that quietens the window's opening, how often, and how many times.
const HUSH_TIMER: usize = 77;
/// How long a song's sound may take to come from Suno before it is given up.
const COMING_LIMIT: Duration = Duration::from_secs(45);
const HUSH_MS: u32 = 220;
const HUSHES: u32 = 4;

/// Seconds a button skips, and an arrow key.
const SKIP: f64 = 10.0;
const STEP: f64 = 2.0;
/// Percent of volume an arrow key moves.
const LOUDER: i32 = 5;
const VK_T: u16 = b'T' as u16;
const VK_D: u16 = b'D' as u16;
const VK_E: u16 = b'E' as u16;
const VK_L: u16 = b'L' as u16;
const VK_B: u16 = b'B' as u16;
const VK_K: u16 = b'K' as u16;
const VK_DEL: u16 = 0x2E;
const VK_G: u16 = b'G' as u16;

/// How often the window checks on the player: for the end, for a sound
/// that has come, and to keep the Where playing is box current.
const TICK_MS: u32 = 250;
const TIMER: usize = 1;

/// Where the sound is.
pub enum Source {
    /// A file, or a web address.
    Ready(String),
    /// Being asked of Suno: its signed link, or why not, when it comes.
    Coming(Receiver<Result<String, String>>),
    /// Played through suno.com's own player: the song's ID.
    Website(String),
}

/// What plays: BlisStudio's own player, or suno.com's.
enum Sound {
    Here(Player),
    Website(WebPlayer),
}

/// Each command handed to whichever player it is.
macro_rules! both {
    ($self:ident, $p:ident => $e:expr) => {
        match $self {
            Sound::Here($p) => $e,
            Sound::Website($p) => $e,
        }
    };
}

impl Sound {
    fn open(hwnd: HWND, source: &Source, speed: f64) -> Option<Result<Sound, String>> {
        Some(match source {
            Source::Ready(s) => Player::open(s, speed, false).map(Sound::Here),
            Source::Website(id) => WebPlayer::open(hwnd, id, speed).map(Sound::Website),
            Source::Coming(_) => return None,
        })
    }
    /// The sound has begun coming; until then, "Please wait".
    fn ready(&self) -> bool {
        match self {
            Sound::Here(_) => true,
            Sound::Website(p) => p.ready(),
        }
    }
    fn speed(&self) -> f64 {
        both!(self, p => p.speed())
    }
    fn set_speed(&mut self, speed: f64) -> f64 {
        both!(self, p => p.set_speed(speed))
    }
    fn volume(&self) -> u32 {
        both!(self, p => p.volume())
    }
    fn set_volume(&self, percent: i32) -> u32 {
        both!(self, p => p.set_volume(percent))
    }
    fn ceiling_changed(&self) {
        both!(self, p => p.ceiling_changed())
    }
    fn secs(&self) -> f64 {
        both!(self, p => p.secs())
    }
    fn at(&self) -> f64 {
        both!(self, p => p.at())
    }
    fn playing(&self) -> bool {
        both!(self, p => p.playing())
    }
    fn take_ended(&self) -> bool {
        both!(self, p => p.take_ended())
    }
    fn take_failure(&self) -> Option<String> {
        both!(self, p => p.take_failure())
    }
    fn play(&self) {
        both!(self, p => p.play())
    }
    fn pause(&self) {
        both!(self, p => p.pause())
    }
    fn seek(&self, secs: f64) -> f64 {
        both!(self, p => p.seek(secs))
    }
}

/// A fresh signed link for the song, being asked of Suno.
pub type Fresh = Box<dyn FnMut() -> Receiver<Result<String, String>>>;

/// One song to play.
pub struct Track {
    /// The song's ID, for its timed lyrics.
    pub id: String,
    pub source: Source,
    /// What is playing, for the title.
    pub name: String,
    pub has_next: bool,
    pub has_previous: bool,
    /// Ctrl+D: downloads it; what to say.
    pub download: Option<Box<dyn FnMut() -> String>>,
    /// Ctrl+E: the Extend window, owned by the Play window, with the time
    /// given filled in; what to say, if anything.
    pub extend: Option<Box<dyn FnMut(HWND, f64) -> String>>,
    /// Ctrl+L: likes it, or takes the like away.
    pub like: Option<Box<dyn FnMut() -> String>>,
    /// Delete: marks it for the trash, or takes the mark off; what to say
    /// (log entry 27, item 29).
    pub bin: Option<Box<dyn FnMut() -> String>>,
    /// A fresh link, for when the one playing has expired.
    pub fresh: Option<Fresh>,
    /// Ctrl+B: About the music; Ctrl+K: Ask Suno about this song, with the
    /// Play window as the owner of its question box. What to say.
    pub about: Option<Box<dyn FnMut(HWND, bool) -> String>>,
}

/// What to play, and what the window may do besides.
pub struct Listen {
    pub track: Track,
    /// Playing speed: normal for every new song.
    pub speed: f64,
    /// At the end, go on to the next.
    pub play_next: bool,
    /// Page Down (true) and Page Up: the next or previous song in the list
    /// that can be played here, which the list chooses as it goes. None when
    /// there is none.
    pub step: Option<Step>,
}

pub type Step = Box<dyn FnMut(bool) -> Option<Track>>;

struct State {
    /// None until the sound has come.
    player: Option<Sound>,
    listen: Listen,
    /// The main window.
    owner: HWND,
    /// Shown again after being left: what is playing is said once it is up.
    back: bool,
    /// What the Where playing is box last said, to change it only when needed.
    shown: String,
    /// Say the name as it starts: it came by Page Down, or at the end of
    /// the one before.
    stepped: bool,
    /// How many times the opening has been quietened.
    hushed: u32,
    /// Where to carry on from when a fresh link comes; and whether one has
    /// been asked for already for this song.
    resume: Option<f64>,
    renewed: bool,
    /// When the sound being fetched was first waited for: Suno may never
    /// answer, and the window must not wait for ever.
    coming: Option<Instant>,
    /// The line last said by read-along.
    last_line: Option<usize>,
}

/// A song's timed lyrics: asked for, come, or none.
enum Lines {
    Asked,
    Come(Vec<crate::suno::Line>, String),
}

thread_local! {
    /// The timed lyrics of the songs played, by song ID.
    static LINES: RefCell<HashMap<String, Lines>> = RefCell::new(HashMap::new());
    /// Shift+L: each line said as it starts. For the whole session.
    static READ_ALONG: Cell<bool> = const { Cell::new(false) };
}

/// Whether the song's timed lyrics are still to be asked for; if so, they
/// are taken to be asked for now.
pub fn lines_wanted(id: &str) -> bool {
    LINES.with(|l| {
        let mut l = l.borrow_mut();
        if l.contains_key(id) {
            false
        } else {
            l.insert(id.to_string(), Lines::Asked);
            true
        }
    })
}

/// The song's timed lyrics have come, or Suno has none (`status`).
pub fn lines_arrived(id: &str, lines: Vec<crate::suno::Line>, status: &str) {
    LINES.with(|l| {
        let mut l = l.borrow_mut();
        if status == "processing" {
            // Still being timed after ten minutes: asked again next time.
            l.remove(id);
        } else {
            l.insert(id.to_string(), Lines::Come(lines, status.to_string()));
        }
    });
}

/// The line being sung at `at`, by its place: the last that has started.
fn line_at(lines: &[crate::suno::Line], at: f64) -> Option<usize> {
    lines.iter().rposition(|l| l.at <= at + 0.2)
}

/// L: the line being sung, or what there is instead.
fn say_line(hwnd: HWND, s: &State) {
    let at = s.player.as_ref().map_or(0.0, |p| p.at());
    let said = LINES.with(|l| match l.borrow().get(&s.listen.track.id) {
        None | Some(Lines::Asked) => {
            "Suno is still timing the lyrics. Try again in a minute.".to_string()
        }
        Some(Lines::Come(lines, status)) if lines.is_empty() => {
            if status == "complete" {
                "This song has no words to follow: Suno heard none.".to_string()
            } else {
                "Suno has no timed lyrics for this song.".to_string()
            }
        }
        Some(Lines::Come(lines, _)) => match line_at(lines, at) {
            Some(i) => lines[i].text.clone(),
            None => format!(
                "The singing starts at {}: {}",
                clock(lines[0].at),
                lines[0].text
            ),
        },
    });
    say(hwnd, &said);
}

/// Read-along: the line just started, said once.
fn read_along(hwnd: HWND, s: &mut State) {
    if !READ_ALONG.with(|r| r.get()) {
        return;
    }
    let Some(p) = &s.player else { return };
    if !p.playing() {
        return;
    }
    let at = p.at();
    let now = LINES.with(|l| match l.borrow().get(&s.listen.track.id) {
        Some(Lines::Come(lines, _)) => line_at(lines, at).map(|i| (i, lines[i].text.clone())),
        _ => None,
    });
    if let Some((i, text)) = now
        && s.last_line != Some(i)
    {
        s.last_line = Some(i);
        say(hwnd, &text);
    }
}

thread_local! {
    /// The window, shown or left playing, for the keyboard hook.
    static OPEN: Cell<Option<HWND>> = const { Cell::new(None) };
    /// Whether it is shown.
    static SHOWN: Cell<bool> = const { Cell::new(false) };
    static HOOKED: Cell<bool> = const { Cell::new(false) };
    static PLAY_NEXT: Cell<bool> = const { Cell::new(false) };
    /// A play key was pressed in another program: nothing is said.
    static QUIET: Cell<bool> = const { Cell::new(false) };
    /// What songs are lowered to outside the Play window, in percent, if
    /// they are.
    static LEVEL: Cell<Option<u32>> = const { Cell::new(None) };
}

/// The song in the Play window, for the worker, which asks for its timed
/// lyrics only while it is there.
static NOW: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn set_now(id: &str) {
    if let Ok(mut now) = NOW.lock() {
        now.clear();
        now.push_str(id);
    }
}

/// Whether the song is the one in the Play window.
pub fn playing_now(id: &str) -> bool {
    NOW.lock().is_ok_and(|now| *now == id)
}

/// The Play window, while it is shown.
pub fn window() -> Option<HWND> {
    OPEN.with(|o| o.get()).filter(|_| SHOWN.with(|s| s.get()))
}

/// A link already fetched comes back from the worker within a few
/// milliseconds: it is waited for briefly, so playing starts at once rather
/// than at the next tick.
fn settle(track: &mut Track) {
    let Source::Coming(rx) = &track.source else {
        return;
    };
    match rx.recv_timeout(std::time::Duration::from_millis(40)) {
        Ok(Ok(address)) => track.source = Source::Ready(address),
        // Why not, put back for the tick to say once the window is open.
        Ok(Err(why)) => {
            let (tx, rx) = std::sync::mpsc::channel();
            let _ = tx.send(Err(why));
            track.source = Source::Coming(rx);
        }
        Err(_) => {}
    }
}

/// There is a song: in the Play window, or left playing or paused.
pub fn is_open() -> bool {
    OPEN.with(|o| o.get().is_some())
}

/// New songs ready now are not to start playing: the Play window is shown,
/// or its song plays on. One left paused gives way to them.
pub fn in_use() -> bool {
    window().is_some()
        || OPEN.with(|o| o.get()).is_some_and(|hwnd| {
            let s = unsafe { state(hwnd) };
            s.player.as_ref().is_none_or(|p| p.playing())
        })
}

/// Opens the window and plays, and on through the list as the user goes.
/// Returns at once; `owner` cannot be used until the window is closed or
/// left, and is then sent WM_PLAY_OVER.
pub fn show(owner: HWND, mut listen: Listen) {
    stop();
    play_next(listen.play_next);
    settle(&mut listen.track);
    set_now(&listen.track.id);
    let state = Box::new(State {
        // Opened in the window, once it is there to say why one fails.
        player: None,
        listen,
        owner,
        back: false,
        shown: String::new(),
        stepped: false,
        hushed: 0,
        resume: None,
        renewed: false,
        coming: None,
        last_line: None,
    });
    unsafe {
        if !HOOKED.with(|h| h.replace(true)) {
            // For as long as BlisStudio runs; Windows takes it away.
            let _ = SetWindowsHookExW(WH_MSGFILTER, Some(keys), None, GetCurrentThreadId());
        }
        let Ok(instance) = GetModuleHandleW(None) else {
            return;
        };
        let _ = EnableWindow(owner, false);
        SHOWN.with(|s| s.set(true));
        // The window owns its state from WM_INITDIALOG on, and lets it go
        // in WM_NCDESTROY.
        match CreateDialogParamW(
            Some(instance.into()),
            PCWSTR(IDD_PLAY as usize as *const u16),
            Some(owner),
            Some(proc),
            LPARAM(Box::into_raw(state) as isize),
        ) {
            Ok(hwnd) => {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            Err(_) => {
                SHOWN.with(|s| s.set(false));
                let _ = EnableWindow(owner, true);
            }
        }
    }
}

/// The song stops and the window goes, if there is one.
pub fn stop() {
    if let Some(hwnd) = OPEN.with(|o| o.get()) {
        close(hwnd, unsafe { state(hwnd) });
    }
}

/// For the main window's loop: whether the message was the Play window's,
/// and has been dealt with.
pub fn dialog_message(msg: &MSG) -> bool {
    window().is_some_and(|hwnd| unsafe { IsDialogMessageW(hwnd, msg) }.as_bool())
}

/// Does what was asked of the song, from the menus or a function key.
/// False if there is no song.
pub fn ask(what: Do) -> bool {
    let Some(hwnd) = OPEN.with(|o| o.get()) else {
        return false;
    };
    let s = unsafe { state(hwnd) };
    // A window of the song's own is open, such as Extend: the song must stay
    // the one it is about.
    if asking(hwnd) && matches!(what, Do::Window | Do::Stop | Do::Next | Do::Previous) {
        say(hwnd, "Close this window first.");
        return true;
    }
    match what {
        Do::Window if window().is_some() => leave(hwnd, s),
        Do::Window => come_back(hwnd, s),
        Do::Pause => toggle(hwnd, s),
        Do::Stop => {
            let owner = s.owner;
            let text = format!("Stopped {}.", s.listen.track.name);
            close(hwnd, s);
            if QUIET.with(|q| q.get()) {
                crate::ui::note(owner, &text);
            } else {
                crate::ui::say(owner, &text);
            }
        }
        Do::What => {
            let text = what_plays(s);
            say(hwnd, &text);
        }
        Do::Next => go(hwnd, s, true, true),
        Do::Previous => go(hwnd, s, false, true),
        Do::Quieter => louder(hwnd, s, -LOUDER),
        Do::Louder => louder(hwnd, s, LOUDER),
    }
    true
}

/// One of the keyboard's or a headset's own play keys (`mediakeys`), which
/// work whatever program is in front. In BlisStudio they say what F7 to F9
/// say; elsewhere nothing is said, as the music is the answer.
pub fn media(key: usize) {
    use crate::mediakeys as keys;
    let Some(hwnd) = OPEN.with(|o| o.get()) else {
        return;
    };
    let here = unsafe {
        let mut process = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process));
        process == windows::Win32::System::Threading::GetCurrentProcessId()
    };
    let playing = unsafe { state(hwnd) }
        .player
        .as_ref()
        .is_none_or(|p| p.playing());
    let what = match key {
        // Windows says which it wants; doing the other would be worse than
        // doing nothing.
        keys::PLAY if !playing => Do::Pause,
        keys::PAUSE if playing => Do::Pause,
        // Closing the Play window would bring BlisStudio to the front.
        keys::STOP if !here && window().is_some() && playing => Do::Pause,
        keys::STOP if here || window().is_none() => Do::Stop,
        keys::NEXT => Do::Next,
        keys::PREVIOUS => Do::Previous,
        _ => return,
    };
    QUIET.with(|q| q.set(!here));
    ask(what);
    QUIET.with(|q| q.set(false));
    tell_keys();
}

/// Windows is told what is playing, for those keys.
fn tell_keys() {
    let Some(hwnd) = OPEN.with(|o| o.get()) else {
        return;
    };
    let s = unsafe { state(hwnd) };
    let playing = s.player.as_ref().is_none_or(|p| p.playing());
    crate::mediakeys::now(s.owner, Some((&s.listen.track.name, playing)));
}

/// Whether the Play window has opened a window of its own, over it: Extend,
/// or a question. What opened it still holds the song.
fn asking(hwnd: HWND) -> bool {
    window().is_some() && !unsafe { IsWindowEnabled(hwnd) }.as_bool()
}

/// The song goes on, if it was paused; nothing is said.
pub fn play_on() {
    if let Some(hwnd) = OPEN.with(|o| o.get())
        && let Some(p) = &unsafe { state(hwnd) }.player
        && !p.playing()
    {
        p.play();
    }
}

/// At the end of a song, go on to the next: as set now, for the song playing
/// too.
pub fn play_next(on: bool) {
    PLAY_NEXT.with(|p| p.set(on));
}

/// Songs are lowered to `level` percent outside the Play window, or not at
/// all: as set now, for the song playing too.
pub fn lower_to(level: Option<u32>) {
    if LEVEL.with(|l| l.replace(level)) != level {
        settle_ceiling();
    }
}

/// How loud songs may be now: as the user has them in the Play window, and
/// lowered once it is left. The song's own volume stays as it is.
fn settle_ceiling() {
    let left = is_open() && window().is_none();
    let now = LEVEL.with(|l| l.get()).filter(|_| left).unwrap_or(100);
    let was = crate::player::CEILING.swap(now, std::sync::atomic::Ordering::Relaxed);
    if was != now
        && let Some(hwnd) = OPEN.with(|o| o.get())
        && let Some(p) = &unsafe { state(hwnd) }.player
    {
        p.ceiling_changed();
    }
}

/// "Night v2, 1:23 of 5:11, playing."
fn what_plays(s: &State) -> String {
    match &s.player {
        Some(p) => format!(
            "{}, {}, {}.",
            s.listen.track.name,
            where_text(p.at(), p.secs()),
            how(p)
        ),
        None => waiting(s),
    }
}

/// F6: the window goes out of sight, the song plays on, and the main window
/// is back.
fn leave(hwnd: HWND, s: &mut State) {
    SHOWN.with(|o| o.set(false));
    settle_ceiling();
    unsafe {
        let _ = KillTimer(Some(hwnd), HUSH_TIMER);
        // The main window first, or Windows would bring another program's
        // to the front.
        let _ = EnableWindow(s.owner, true);
        let _ = ShowWindow(hwnd, SW_HIDE);
        let _ = SetForegroundWindow(s.owner);
        // A song that could not be played has nothing to go on with.
        if s.player.is_none() && !matches!(s.listen.track.source, Source::Coming(_)) {
            close(hwnd, s);
            let _ = PostMessageW(Some(s.owner), WM_PLAY_OVER, WPARAM(CLOSED), LPARAM(0));
        } else {
            let _ = PostMessageW(Some(s.owner), WM_PLAY_OVER, WPARAM(LEFT), LPARAM(0));
        }
    }
}

/// F6 again: the window is shown as it was left.
fn come_back(hwnd: HWND, s: &mut State) {
    if !unsafe { IsWindowEnabled(s.owner) }.as_bool() {
        return say(
            hwnd,
            "Close this window first. F6 then goes back to the song.",
        );
    }
    SHOWN.with(|o| o.set(true));
    settle_ceiling();
    s.hushed = 0;
    s.back = true;
    s.last_line = None;
    unsafe {
        let _ = EnableWindow(s.owner, false);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        SetTimer(Some(hwnd), HUSH_TIMER, HUSH_MS, None);
    }
    title(hwnd, s);
    focus(hwnd, IDC_L_PLAY);
    show_where(hwnd, s);
}

/// Seconds as "1:23" or "1:02:05", whole seconds: tenths are too many to
/// listen to.
pub fn clock(t: f64) -> String {
    let s = t.max(0.0).floor() as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// "1:23 of 5:11", or "1:23" when the length is not known.
fn where_text(at: f64, secs: f64) -> String {
    if secs > 0.0 {
        format!("{} of {}", clock(at), clock(secs))
    } else {
        clock(at)
    }
}

/// "normal speed", or "1.25 times as fast".
pub fn speed_words(speed: f64) -> String {
    if (speed - 1.0).abs() < 0.01 {
        "normal speed".into()
    } else if speed < 1.0 {
        format!("{} times, slower", trim(speed))
    } else {
        format!("{} times as fast", trim(speed))
    }
}

fn trim(x: f64) -> String {
    let t = format!("{x:.2}");
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

unsafe fn state<'a>(hwnd: HWND) -> &'a mut State {
    unsafe { &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State) }
}

/// Said from the Play window; or from the main window, and kept in its
/// Status box, while the Play window is out of sight.
fn say(hwnd: HWND, text: &str) {
    if QUIET.with(|q| q.get()) {
        crate::ui::note(unsafe { state(hwnd) }.owner, text);
    } else if window().is_some() {
        crate::announce::say(hwnd, text);
    } else {
        crate::ui::say(unsafe { state(hwnd) }.owner, text);
    }
}

fn how(p: &Sound) -> String {
    let playing = if p.playing() { "playing" } else { "paused" };
    if (p.speed() - 1.0).abs() < 0.01 {
        playing.to_string()
    } else {
        format!("{playing}, {}", speed_words(p.speed()))
    }
}

/// What the Where playing is box says while the sound is still coming.
fn waiting(s: &State) -> String {
    format!("Waiting for {} from Suno.", s.listen.track.name)
}

/// Keeps the Where playing is box current, even while it has focus: a
/// screen reader reads the new text when asked, without being interrupted.
fn show_where(hwnd: HWND, s: &mut State) {
    let text = match &s.player {
        Some(p) => format!("{}, {}", where_text(p.at(), p.secs()), how(p)),
        None => waiting(s),
    };
    if text != s.shown {
        set_text(hwnd, IDC_L_WHERE, &text);
        s.shown = text;
    }
}

/// Starts the player just opened, from the start or from where a fresh link
/// carries on. Nothing is said, except the name of what Page Down or Page Up
/// moved to.
fn start(hwnd: HWND, s: &mut State) {
    let Some(p) = &s.player else { return };
    if let Some(at) = s.resume.take() {
        p.seek(at);
    }
    p.play();
    show_where(hwnd, s);
    if s.stepped {
        say(hwnd, &format!("{}.", s.listen.track.name));
    }
}

/// JAWS reads a window as it opens and nothing tells it not to, so what it is
/// reading is stopped, a few times as it may start late; then, if the sound
/// is still being fetched, "Please wait", the only thing said.
fn hush_opening(hwnd: HWND, s: &mut State) {
    let in_front = unsafe { GetForegroundWindow() } == hwnd;
    if in_front {
        crate::announce::hush();
    }
    s.hushed += 1;
    if s.hushed >= HUSHES {
        unsafe {
            let _ = KillTimer(Some(hwnd), HUSH_TIMER);
        }
        let waiting = s.player.as_ref().is_none_or(|p| !p.ready());
        if std::mem::take(&mut s.back) {
            say(hwnd, &what_plays(s));
        } else if waiting && in_front {
            say(hwnd, "Please wait.");
        }
    }
}

fn toggle(hwnd: HWND, s: &mut State) {
    let Some(p) = &s.player else {
        say(hwnd, "Please wait: it has not started yet.");
        return;
    };
    let at = where_text(p.at(), p.secs());
    if p.playing() {
        p.pause();
        say(hwnd, &format!("Paused at {at}."));
    } else {
        p.play();
        say(hwnd, &format!("Playing from {at}."));
    }
    show_where(hwnd, s);
}

/// Moves by `by` seconds. Paused, says the time it moved to; playing,
/// nothing, as the sound says where it is.
fn skip(hwnd: HWND, s: &mut State, by: f64) {
    let Some(p) = &s.player else {
        say(hwnd, "Please wait: it has not started yet.");
        return;
    };
    let to = p.seek(p.at() + by);
    if !p.playing() {
        say(hwnd, &clock(to));
    }
    show_where(hwnd, s);
}

/// Goes on to the next or the previous song in the list, if there is one, in
/// this same window. `asked`: by the user, who is told its name; when a song
/// left playing ends, the next one just starts.
fn go(hwnd: HWND, s: &mut State, next: bool, asked: bool) {
    let there = if next {
        s.listen.track.has_next
    } else {
        s.listen.track.has_previous
    };
    let found = if there {
        s.listen.step.as_mut().and_then(|step| step(next))
    } else {
        None
    };
    let Some(track) = found else {
        say(
            hwnd,
            if next {
                "This is the last song here that can be played in BlisStudio."
            } else {
                "This is the first song here that can be played in BlisStudio."
            },
        );
        return;
    };
    // Every song starts at normal speed (milestone 2c test: "make it go
    // back to normal speed whenever a new song starts").
    s.listen.speed = 1.0;
    // Stopped at once: the old sound must not run on under the new name.
    s.player = None;
    s.listen.track = track;
    settle(&mut s.listen.track);
    set_now(&s.listen.track.id);
    s.stepped = asked;
    s.resume = None;
    s.renewed = false;
    title(hwnd, s);
    open_ready(hwnd, s);
}

/// The window's title: what is playing.
fn title(hwnd: HWND, s: &State) {
    let t = wide(&format!("Playing {} - BlisStudio", s.listen.track.name));
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(t.as_ptr()));
    }
}

/// Opens the player when the sound is ready; when it is still coming, says
/// the name, and the timer opens it once it comes.
fn open_ready(hwnd: HWND, s: &mut State) {
    let Some(opened) = Sound::open(hwnd, &s.listen.track.source, s.listen.speed) else {
        if s.stepped {
            say(hwnd, &format!("{}.", s.listen.track.name));
            // Said once: when it comes, it simply plays.
            s.stepped = false;
        }
        show_where(hwnd, s);
        return;
    };
    match opened {
        Ok(p) => {
            s.player = Some(p);
            start(hwnd, s);
            s.stepped = false;
        }
        Err(why) => failed(hwnd, s, &why),
    }
}

/// Says why the song cannot play, and shows it in the Where playing is box
/// to read again.
fn failed(hwnd: HWND, s: &mut State, why: &str) {
    s.player = None;
    let text = format!("{} could not be played: {why}", s.listen.track.name);
    if window().is_none() {
        // Left playing: it is over, and that must be said, as nothing else
        // would show it.
        close(hwnd, s);
        crate::ui::say(s.owner, &text);
        return;
    }
    set_text(hwnd, IDC_L_WHERE, &text);
    s.shown = text.clone();
    let next = if s.listen.track.has_next {
        " Page Down goes to the next; Escape closes."
    } else {
        " Escape closes."
    };
    say(hwnd, &format!("{text}{next}"));
}

/// A link that failed is asked for afresh, once, and playing carries on
/// from the same place. True if it was.
fn renew(hwnd: HWND, s: &mut State) -> bool {
    if s.renewed {
        return false;
    }
    let Some(fresh) = s.listen.track.fresh.as_mut() else {
        return false;
    };
    s.renewed = true;
    s.resume = s.player.as_ref().map(|p| p.at()).filter(|&at| at > 0.0);
    s.player = None;
    s.listen.track.source = Source::Coming(fresh());
    show_where(hwnd, s);
    true
}

/// The sound came, or failed: checked each tick.
fn tick(hwnd: HWND, s: &mut State) {
    // Ending or failing now would take the song away from the window open
    // over it: seen to once that has closed.
    if asking(hwnd) {
        return;
    }
    let came = match &s.listen.track.source {
        Source::Coming(rx) => match rx.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("Suno did not answer.".into())),
        },
        Source::Ready(_) | Source::Website(_) => None,
    };
    let still_coming = came.is_none() && matches!(s.listen.track.source, Source::Coming(_));
    if !still_coming {
        s.coming = None;
    } else if s.coming.get_or_insert_with(Instant::now).elapsed() > COMING_LIMIT {
        s.coming = None;
        s.listen.track.source = Source::Ready(String::new());
        failed(
            hwnd,
            s,
            "Suno took too long to send it. Check your internet connection, then try again.",
        );
        return;
    }
    match came {
        Some(Ok(address)) => {
            s.listen.track.source = Source::Ready(address);
            open_ready(hwnd, s);
            return;
        }
        Some(Err(why)) => {
            s.listen.track.source = Source::Ready(String::new());
            failed(hwnd, s, &why);
            return;
        }
        None => {}
    }
    if window().is_some() {
        read_along(hwnd, s);
    }
    let Some(p) = &s.player else { return };
    if let Some(why) = p.take_failure() {
        if !renew(hwnd, s) {
            failed(hwnd, s, &why);
        }
        return;
    }
    if p.take_ended() {
        if PLAY_NEXT.with(|p| p.get()) && s.listen.track.has_next {
            go(hwnd, s, true, window().is_some());
            return;
        }
        if window().is_none() {
            // The quiet says it is over; the Status box says which it was.
            crate::ui::note(s.owner, &format!("{} has ended.", s.listen.track.name));
            close(hwnd, s);
            return;
        }
        say(
            hwnd,
            if s.listen.track.has_next {
                "Reached the end. Page Down plays the next song; Play or pause starts again; Escape closes."
            } else {
                "Reached the end. Play or pause starts again from the beginning; Escape closes."
            },
        );
    }
    show_where(hwnd, s);
}

/// The song stops. The window is out of the way at once, and gone once
/// nothing is using it.
fn close(hwnd: HWND, s: &mut State) {
    if OPEN.with(|o| o.get()) != Some(hwnd) {
        return;
    }
    let shown = window().is_some();
    OPEN.with(|o| o.set(None));
    SHOWN.with(|o| o.set(false));
    set_now("");
    if let Some(p) = &s.player {
        p.pause();
    }
    s.player = None;
    crate::mediakeys::now(s.owner, None);
    settle_ceiling();
    unsafe {
        let _ = KillTimer(Some(hwnd), TIMER);
        let _ = KillTimer(Some(hwnd), HUSH_TIMER);
        if shown {
            let _ = EnableWindow(s.owner, true);
            let _ = ShowWindow(hwnd, SW_HIDE);
            let _ = SetForegroundWindow(s.owner);
        }
        let how = if shown { CLOSED } else { OVER_UNSEEN };
        let _ = PostMessageW(Some(s.owner), WM_PLAY_OVER, WPARAM(how), LPARAM(0));
        let _ = PostMessageW(Some(hwnd), WM_GONE, WPARAM(0), LPARAM(0));
    }
}

/// Up and Down, or F12 and F11: the volume, by `by` percent. Outside the
/// Play window, where songs are lowered, what they are lowered to.
fn louder(hwnd: HWND, s: &State, by: i32) {
    let Some(p) = &s.player else {
        return say(hwnd, &waiting(s));
    };
    let ceiling = LEVEL.with(|l| l.get()).filter(|_| window().is_none());
    let (own, level) = moved(p.volume(), ceiling, by);
    if own != p.volume() || level.is_none() {
        p.set_volume(own as i32);
    }
    if let Some(level) = level
        && ceiling != Some(level)
    {
        lower_to(Some(level));
        unsafe {
            let _ = PostMessageW(
                Some(s.owner),
                WM_PLAY_LEVEL,
                WPARAM(level as usize),
                LPARAM(0),
            );
        }
    }
    let heard = level.map_or(p.volume(), |l| l.min(p.volume()));
    say(hwnd, &format!("Volume {heard} percent."));
}

/// The song's own volume and the ceiling over it, once what is heard has
/// moved by `by`. The one that decides what is heard moves; the other only
/// if it would be in the way.
fn moved(own: u32, ceiling: Option<u32>, by: i32) -> (u32, Option<u32>) {
    let to = |from: u32| (from as i32 + by).clamp(0, 100) as u32;
    match ceiling {
        None => (to(own), None),
        Some(c) if c < own => (own.max(to(c)), Some(to(c))),
        Some(c) => (to(own), Some(c.max(to(own)))),
    }
}

/// The Play window's context menu: every key's work, with the key, to find
/// and learn them by (milestone 19 test). The key, whether Shift and Ctrl are
/// down with it, and its words; an empty line between groups.
const MENU: [(u16, bool, bool, &str); 16] = [
    (0x76, false, false, "&Pause/resume\tF7"),
    (VK_NEXT.0, false, false, "&Next song\tPage Down"),
    (VK_PRIOR.0, false, false, "P&revious song\tPage Up"),
    (
        0x75,
        false,
        false,
        "&Leave it playing, and go to the list\tF6",
    ),
    (0, false, false, ""),
    (VK_L, false, true, "L&ike, or take the like away\tCtrl+L"),
    (
        VK_DEL,
        false,
        false,
        "Mark for the &trash, or take the mark off\tDelete",
    ),
    (VK_D, false, true, "&Download\tCtrl+D"),
    (VK_E, false, true, "&Extend from here...\tCtrl+E"),
    (VK_B, false, true, "&About the music\tCtrl+B"),
    (VK_K, false, true, "As&k Suno about this song...\tCtrl+K"),
    (0, false, false, ""),
    (VK_L, false, false, "Sa&y the line being sung\tL"),
    (
        VK_L,
        true,
        false,
        "Read alon&g, each line as it starts\tShift+L",
    ),
    (0, false, false, ""),
    (0x1B, false, false, "&Stop, and close the player\tEscape"),
];

/// Shift+F10, the Applications key or a right click in the window.
fn context_menu(hwnd: HWND, at: LPARAM) {
    let items: Vec<(i32, &str, bool)> = MENU
        .iter()
        .enumerate()
        .map(|(i, (key, shift, _, words))| {
            let ticked = *key == VK_L && *shift && READ_ALONG.with(|r| r.get());
            (
                if words.is_empty() { 0 } else { i as i32 + 1 },
                *words,
                ticked,
            )
        })
        .collect();
    let chosen = crate::ui::popup(hwnd, crate::ui::menu_point(at), &items);
    let Some((key, shift, ctrl, _)) = usize::try_from(chosen - 1).ok().and_then(|i| MENU.get(i))
    else {
        return;
    };
    if window() != Some(hwnd) {
        return;
    }
    if *key == 0x1B {
        close(hwnd, unsafe { state(hwnd) });
    } else if let Some(what) = key_for(*key, *shift).filter(|_| !ctrl) {
        ask(what);
    } else {
        act_on_key(hwnd, *key, *shift, *ctrl);
    }
}

/// The keys of the window, anywhere in it except the Where playing is box,
/// whose text the arrows read. A dialog's own buttons do nothing with them,
/// so nothing is lost. The function keys, in any window of BlisStudio's.
unsafe extern "system" fn keys(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if code == MSGF_DIALOGBOX as i32 {
            let msg = &*(lparam.0 as *const MSG);
            let down = |k: u16| GetKeyState(k as i32) < 0;
            if msg.message == WM_KEYDOWN
                && is_open()
                && !down(VK_CONTROL.0)
                && let Some(what) = key_for(msg.wParam.0 as u16, down(VK_SHIFT.0))
            {
                // Held down, only the volume goes on changing.
                if !held(msg) || matches!(what, Do::Quieter | Do::Louder) {
                    ask(what);
                }
                return LRESULT(1);
            }
            if let Some(dialog) = window() {
                let ours = msg.hwnd == dialog || IsChild(dialog, msg.hwnd).as_bool();
                let in_box = [IDC_L_WHERE, IDC_L_KEYS]
                    .iter()
                    .any(|&id| GetDlgItem(Some(dialog), id).is_ok_and(|c| c == msg.hwnd));
                let key = msg.wParam.0 as u16;
                if msg.message == WM_KEYDOWN && ours && !in_box && handle(dialog, key) {
                    return LRESULT(1);
                }
            }
        }
        CallNextHookEx(None, code, wparam, lparam)
    }
}

/// Whether the key was down already, and repeats.
pub fn held(msg: &MSG) -> bool {
    msg.lParam.0 & (1 << 30) != 0
}

/// A key pressed in the window; true if it was one of ours.
unsafe fn handle(dialog: HWND, key: u16) -> bool {
    let down = |k: u16| unsafe { GetKeyState(k as i32) } < 0;
    !down(VK_MENU.0) && act_on_key(dialog, key, down(VK_SHIFT.0), down(VK_CONTROL.0))
}

/// What a key does, pressed or chosen in the context menu.
fn act_on_key(dialog: HWND, key: u16, shift: bool, ctrl: bool) -> bool {
    let s = unsafe { state(dialog) };
    let wait = |s: &State| {
        if s.player.is_none() {
            say(dialog, &waiting(s));
            true
        } else {
            false
        }
    };
    match key {
        k if k == VK_LEFT.0 && !shift && !ctrl => skip(dialog, s, -STEP),
        k if k == VK_RIGHT.0 && !shift && !ctrl => skip(dialog, s, STEP),
        k if k == VK_T && !shift && !ctrl => {
            if !wait(s) {
                let p = s.player.as_ref().unwrap();
                say(
                    dialog,
                    &format!("{}, {}.", where_text(p.at(), p.secs()), how(p)),
                );
            }
        }
        k if k == VK_HOME.0 && !shift && !ctrl => {
            if !wait(s) {
                // Said even while playing: it is a long way to go.
                s.player.as_ref().unwrap().seek(0.0);
                say(dialog, "At the start.");
                show_where(dialog, s);
            }
        }
        k if k == VK_END.0 && !shift && !ctrl => {
            if !wait(s) {
                let p = s.player.as_ref().unwrap();
                if p.secs() > 0.0 {
                    let to = p.seek(p.secs() - 10.0);
                    say(dialog, &format!("10 seconds from the end, {}.", clock(to)));
                }
                show_where(dialog, s);
            }
        }
        k if (k == VK_UP.0 || k == VK_DOWN.0) && shift && !ctrl => {
            let by = if k == VK_UP.0 {
                SPEED_STEP
            } else {
                -SPEED_STEP
            };
            let now = s.listen.speed;
            let new = match s.player.as_mut() {
                Some(p) => p.set_speed(now + by),
                None => {
                    let v = ((now + by) / SPEED_STEP).round() * SPEED_STEP;
                    v.clamp(crate::player::SLOWEST, crate::player::FASTEST)
                }
            };
            s.listen.speed = new;
            let said = if (new - now).abs() < 0.01 {
                format!(
                    "Already at {}, as {} as it goes.",
                    speed_words(new),
                    if by > 0.0 { "fast" } else { "slow" }
                )
            } else {
                format!("{}.", capital(&speed_words(new)))
            };
            say(dialog, &said);
            show_where(dialog, s);
        }
        k if (k == VK_UP.0 || k == VK_DOWN.0) && !shift && !ctrl => {
            louder(dialog, s, if k == VK_UP.0 { LOUDER } else { -LOUDER });
        }
        k if k == VK_NEXT.0 && !shift && !ctrl => go(dialog, s, true, true),
        k if k == VK_PRIOR.0 && !shift && !ctrl => go(dialog, s, false, true),
        // Not a single key, as pressing it by chance would be a nuisance
        // (log entry 14, Q2). Playing pauses, so the time stays the one
        // given; Play or pause carries on.
        k if (k == VK_B || k == VK_K) && ctrl && !shift => {
            let said = match s.listen.track.about.as_mut() {
                Some(about) => about(dialog, k == VK_K),
                None => "Not for this song.".to_string(),
            };
            if !said.is_empty() {
                say(dialog, &said);
            }
        }
        k if k == VK_L && ctrl && !shift => {
            let said = match s.listen.track.like.as_mut() {
                Some(like) => like(),
                None => "This song cannot be liked from here.".to_string(),
            };
            // The like itself is said once Suno has taken it.
            if !said.is_empty() {
                say(dialog, &said);
            }
        }
        k if k == VK_DEL && !ctrl && !shift => {
            let said = match s.listen.track.bin.as_mut() {
                Some(bin) => bin(),
                None => "This song is not in your library, or is in the trash already.".to_string(),
            };
            say(dialog, &said);
        }
        k if k == VK_G && ctrl && !shift => {
            say(dialog, &crate::ui::going_on(crate::worker::doing()));
        }
        k if k == VK_L && !ctrl && !shift => say_line(dialog, s),
        k if k == VK_L && !ctrl && shift => {
            let on = !READ_ALONG.with(|r| r.get());
            READ_ALONG.with(|r| r.set(on));
            s.last_line = None;
            let none = LINES.with(|l| {
                matches!(l.borrow().get(&s.listen.track.id), Some(Lines::Come(lines, _)) if lines.is_empty())
            });
            say(
                dialog,
                match (on, none) {
                    (true, false) => {
                        "Read-along on: each line is said as it starts. Shift+L turns it off."
                    }
                    (true, true) => {
                        "Read-along on, for songs with lyrics: this one has none to follow. Shift+L turns it off."
                    }
                    _ => "Read-along off.",
                },
            );
        }
        k if k == VK_E && ctrl && !shift => {
            let Some(p) = &s.player else {
                say(dialog, &waiting(s));
                return true;
            };
            let at = p.at();
            if p.playing() {
                p.pause();
            }
            show_where(dialog, s);
            let said = match s.listen.track.extend.as_mut() {
                Some(e) => e(dialog, at),
                None => "This song cannot be extended from here.".to_string(),
            };
            // Nothing said means the extension was sent: the Play window
            // closes, so that focus is back in the list and the new songs
            // can play when ready (milestone 5b test).
            if said.is_empty() {
                close(dialog, s);
            } else {
                say(dialog, &said);
            }
        }
        k if k == VK_D && ctrl && !shift => {
            let said = match s.listen.track.download.as_mut() {
                Some(d) => d(),
                None => "This song cannot be downloaded from here.".to_string(),
            };
            say(dialog, &said);
        }
        _ => return false,
    }
    true
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

unsafe extern "system" fn proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    unsafe {
        match message {
            WM_INITDIALOG => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, lparam.0);
                OPEN.with(|o| o.set(Some(hwnd)));
                let s = state(hwnd);
                title(hwnd, s);
                set_text(hwnd, IDC_L_KEYS, KEYS);
                SetTimer(Some(hwnd), TIMER, TICK_MS, None);
                SetTimer(Some(hwnd), HUSH_TIMER, HUSH_MS, None);
                focus(hwnd, IDC_L_PLAY);
                open_ready(hwnd, s);
                0
            }
            WM_TIMER if OPEN.with(|o| o.get()) != Some(hwnd) => 0,
            WM_TIMER => {
                if wparam.0 == HUSH_TIMER {
                    hush_opening(hwnd, state(hwnd));
                } else {
                    tick(hwnd, state(hwnd));
                    tell_keys();
                }
                0
            }
            // Closed already: only to go.
            WM_COMMAND if OPEN.with(|o| o.get()) != Some(hwnd) => 0,
            WM_COMMAND => {
                let id = (wparam.0 & 0xFFFF) as i32;
                let s = state(hwnd);
                match id {
                    IDC_L_PLAY => toggle(hwnd, s),
                    IDC_L_BACK => skip(hwnd, s, -SKIP),
                    IDC_L_FORWARD => skip(hwnd, s, SKIP),
                    IDC_L_LEAVE => leave(hwnd, s),
                    _ if id == IDCANCEL.0 => {
                        close(hwnd, s);
                        return 1;
                    }
                    _ => {}
                }
                0
            }
            WM_CONTEXTMENU if window() == Some(hwnd) => {
                context_menu(hwnd, lparam);
                1
            }
            // What arrives waits while a menu is open, as in the main window.
            WM_ENTERMENULOOP | WM_EXITMENULOOP => {
                crate::ui::in_menu(message == WM_ENTERMENULOOP);
                0
            }
            WM_GONE => {
                let _ = DestroyWindow(hwnd);
                0
            }
            WM_NCDESTROY => {
                if OPEN.with(|o| o.get()) == Some(hwnd) {
                    OPEN.with(|o| o.set(None));
                    SHOWN.with(|o| o.set(false));
                }
                let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                if ptr != 0 {
                    drop(Box::from_raw(ptr as *mut State));
                }
                0
            }
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_volume_heard_is_the_one_that_moves() {
        assert_eq!(moved(80, None, 5), (85, None));
        // Lowered to 30: only that moves, and the song's own stays.
        assert_eq!(moved(80, Some(30), 5), (80, Some(35)));
        assert_eq!(moved(80, Some(30), -5), (80, Some(25)));
        // Already quieter than that: its own volume moves.
        assert_eq!(moved(20, Some(30), -5), (15, Some(30)));
        assert_eq!(moved(30, Some(30), 5), (35, Some(35)));
        assert_eq!(moved(100, Some(100), 5), (100, Some(100)));
    }

    #[test]
    fn the_context_menu_has_letters_of_its_own() {
        let mut letters: Vec<char> = MENU
            .iter()
            .filter_map(|m| m.3.split('&').nth(1)?.chars().next())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        assert_eq!(letters.len(), 13);
        letters.sort();
        letters.dedup();
        assert_eq!(letters.len(), 13);
    }

    #[test]
    fn where_playing_is_said_in_whole_seconds() {
        assert_eq!(where_text(83.7, 311.6), "1:23 of 5:11");
        assert_eq!(where_text(0.0, 3725.0), "0:00 of 1:02:05");
        assert_eq!(where_text(61.0, 0.0), "1:01");
    }

    #[test]
    fn the_line_sung_is_the_last_started() {
        let line = |at: f64| crate::suno::Line {
            at,
            text: String::new(),
        };
        let lines = [line(16.5), line(20.5), line(24.4)];
        assert_eq!(line_at(&lines, 3.0), None);
        assert_eq!(line_at(&lines, 16.4), Some(0));
        assert_eq!(line_at(&lines, 22.0), Some(1));
        assert_eq!(line_at(&lines, 300.0), Some(2));
    }

    #[test]
    fn speeds_are_said_plainly() {
        assert_eq!(speed_words(1.0), "normal speed");
        assert_eq!(speed_words(1.25), "1.25 times as fast");
        assert_eq!(speed_words(2.0), "2 times as fast");
        assert_eq!(speed_words(0.75), "0.75 times, slower");
    }
}
