//! The main window: a modeless dialog from the IDD_MAIN template, so every
//! control is a real Win32 control that a screen reader already knows.
//!
//! From VidFetch's `ui.rs` (same author, MIT): the message loop, the menu
//! shortcuts, greying menu items as a menu opens, the context menu, the
//! Show tree, the Status box, help, and the control helpers.

mod discover;
mod groups;
mod lists;
mod making;
mod menus;
mod playing;
mod probes;
mod projects;
mod trash;
mod website;

use discover::*;
use groups::*;
use lists::*;
use making::*;
use menus::*;
use playing::*;
use probes::*;
use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex};
use trash::*;
use website::*;

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{
    HTREEITEM, NMHDR, TVE_EXPAND, TVE_TOGGLE, TVGN_CARET, TVGN_CHILD, TVGN_NEXT, TVGN_ROOT,
    TVHITTESTINFO, TVI_LAST, TVI_ROOT, TVIF_PARAM, TVIF_TEXT, TVINSERTSTRUCTW, TVINSERTSTRUCTW_0,
    TVIS_EXPANDED, TVITEMW, TVM_DELETEITEM, TVM_EXPAND, TVM_GETITEMRECT, TVM_GETITEMSTATE,
    TVM_GETITEMW, TVM_GETNEXTITEM, TVM_HITTEST, TVM_INSERTITEMW, TVM_SELECTITEM,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_DELETE, VK_ESCAPE, VK_F2, VK_F5, VK_MENU,
    VK_RETURN, VK_SHIFT,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR};

use crate::cancel::Cancel;
use crate::config::{self, Config};
use crate::listen::{self, Listen, Source, Track};
use crate::message;
use crate::sound::{self, Sound};
use crate::suno::{self, Group, Me, Song, Usage, View};
use crate::web::Task;
use crate::wide;
use crate::worker::{Change, Command, UiEvent, WM_APP_EVENTS, Worker};

const IDD_MAIN: u16 = 100;
const IDC_LIST_LABEL: i32 = 1003;
const IDC_STATUS: i32 = 1004;
const IDC_LIST: i32 = 1005;
const IDC_PLAY: i32 = 1006;
const IDC_REFRESH: i32 = 1007;
const IDC_SHOW: i32 = 1008;
const IDC_DOWNLOAD: i32 = 1009;

const IDM_SIGN_IN: i32 = 2001;
const IDM_SIGN_OUT: i32 = 2002;
const IDM_SIGN_IN_OWN: i32 = 2091;
/// The Show tree's context menu, in place of Enter.
const IDM_TREE_SHOW: i32 = 2110;
const IDM_EXIT: i32 = 2003;
const IDM_FOLDER: i32 = 2004;
const IDM_PLAY: i32 = 2010;
const IDM_OPEN_PAGE: i32 = 2011;
const IDM_PROJECTS: i32 = 2049;
const IDM_STUDIO_OPEN: i32 = 2048;
const IDM_STUDIO: i32 = 2047;
const IDM_COPY_LINK: i32 = 2012;
const IDM_DOWNLOAD: i32 = 2013;
const IDM_DETAILS: i32 = 2014;
const IDM_LIKE: i32 = 2015;
const IDM_NEW_PLAYLIST: i32 = 2016;
const IDM_REMOVE: i32 = 2017;
const IDM_NEW_WORKSPACE: i32 = 2018;
const IDM_OUT_OF_WORKSPACE: i32 = 2019;
const IDM_CREATE: i32 = 2025;
const IDM_PLAY_NEW: i32 = 2046;
const IDM_RENAME_GROUP: i32 = 2060;
const IDM_DELETE_GROUP: i32 = 2061;
const IDM_PUBLIC: i32 = 2062;
const IDM_SONG_PUBLIC: i32 = 2063;
const IDM_TRASH_SONG: i32 = 2064;
const IDM_RESTORE: i32 = 2065;
const IDM_PURGE: i32 = 2067;
const IDM_COVER: i32 = 2026;
const IDM_EXTEND: i32 = 2027;
const IDM_MASHUP: i32 = 2028;
const IDM_WORDS: i32 = 2029;
const IDM_WHOLE: i32 = 2032;
const IDM_UPLOAD: i32 = 2033;
const IDM_SOUND: i32 = 2034;
const IDM_SPEECH: i32 = 2035;
const IDM_STEMS: i32 = 2036;
const IDM_MIDI: i32 = 2037;
const IDM_FROM_MIDI: i32 = 2038;
const IDM_ANALYSIS: i32 = 2072;
const IDM_ASK: i32 = 2073;
const IDM_STEM_FILES: i32 = 2074;
const IDM_CREATOR: i32 = 2075;
const IDM_FOLLOW: i32 = 2076;
const IDM_FIND_ALL: i32 = 2077;
const IDM_BACK: i32 = 2078;
const IDM_UNFOLLOW: i32 = 2079;
const IDM_MORE: i32 = 2080;
const IDM_COMMENTS: i32 = 2081;
const IDM_WRITE_COMMENT: i32 = 2082;
const IDM_NOTIFICATIONS: i32 = 2083;
const IDM_NEWER: i32 = 2084;
const IDM_REPORT: i32 = 2092;
const IDM_EDIT_SONG: i32 = 2085;
const IDM_REUSE: i32 = 2086;
const IDM_MAKE_VOICE: i32 = 2087;
const IDM_VOICES: i32 = 2088;
const IDM_DOING: i32 = 2089;
const IDM_OPTIONS: i32 = 2090;
/// The remix items, in the Create menu and the context menu's Remix.
const REMIX_ITEMS: [(i32, &str); 7] = [
    (IDM_REUSE, "Make this song &again, with changes..."),
    (IDM_COVER, "&Cover this song..."),
    (IDM_EXTEND, "E&xtend this song...\tCtrl+E"),
    (IDM_MASHUP, "&Mash up this song with another..."),
    (IDM_WORDS, "Edit this song with &words..."),
    (IDM_WHOLE, "Get the w&hole song, after extending"),
    (IDM_STEMS, "Get s&tems, the song's parts..."),
];
/// Delete on a song: out of the playlist shown, or else to the trash. Not
/// in any menu.
/// The Playing menu: what can be asked of the song playing.
const IDM_SONG_WINDOW: i32 = 2100;
const IDM_SONG_PAUSE: i32 = 2101;
const IDM_SONG_STOP: i32 = 2102;
const IDM_SONG_WHAT: i32 = 2103;
const IDM_SONG_NEXT: i32 = 2104;
const IDM_SONG_PREVIOUS: i32 = 2105;
const IDM_SONG_QUIETER: i32 = 2106;
const IDM_SONG_LOUDER: i32 = 2107;
const SONG_ITEMS: [(i32, listen::Do); 8] = [
    (IDM_SONG_WINDOW, listen::Do::Window),
    (IDM_SONG_PAUSE, listen::Do::Pause),
    (IDM_SONG_STOP, listen::Do::Stop),
    (IDM_SONG_WHAT, listen::Do::What),
    (IDM_SONG_NEXT, listen::Do::Next),
    (IDM_SONG_PREVIOUS, listen::Do::Previous),
    (IDM_SONG_QUIETER, listen::Do::Quieter),
    (IDM_SONG_LOUDER, listen::Do::Louder),
];
const IDM_DELETE_KEY: i32 = 2066;
/// Ctrl+Space and Ctrl+A on the list. Not in any menu.
const IDM_TOGGLE_CHOSEN: i32 = 2068;
const IDM_CHOOSE_ALL: i32 = 2069;
/// Ctrl+Up and Ctrl+Down on the list. Not in any menu.
const IDM_CARET_UP: i32 = 2070;
const IDM_CARET_DOWN: i32 = 2071;
/// The playlists and workspaces in the Add and Move submenus, made as the
/// menu opens: the first playlist is IDM_PLAYLISTS, the next one up.
const IDM_PLAYLISTS: i32 = 3000;
const IDM_WORKSPACES: i32 = 3500;
const MOST_IN_MENU: i32 = 500;
const IDM_CREDITS: i32 = 2020;
const IDM_MORE_CREDITS: i32 = 2021;
const IDM_REFRESH: i32 = 2030;
const IDM_FIND: i32 = 2031;
const IDM_SOUNDS: i32 = 2040;
const IDM_VOLUME_QUIET: i32 = 2041;
const IDM_VOLUME_NORMAL: i32 = 2042;
const IDM_VOLUME_LOUD: i32 = 2043;
const IDM_PLAY_NEXT: i32 = 2044;
const IDM_WEB_PLAY: i32 = 2045;
const IDM_HELP: i32 = 2050;
const IDM_ABOUT: i32 = 2051;

const EM_SETSEL: u32 = 0x00B1;
const EM_SCROLLCARET: u32 = 0x00B7;
const EN_SETFOCUS: u32 = 0x0100;
const LBN_SELCHANGE: u32 = 1;
const LBN_DBLCLK: u32 = 2;

/// Posted at start, after the window is shown: the welcome, or a note about
/// the settings file, then sign-in.
const WM_START: u32 = WM_APP + 13;

/// Arrowing through the Show tree chooses each list in turn; the list is
/// fetched only once the user has stayed on one this long.
const SHOW_TIMER: usize = 41;
/// NM_KILLFOCUS, from the Show tree: focus has left it.
const NM_KILLFOCUS_CODE: u32 = (-8i32) as u32;

/// Resting on a song that plays here fetches its link to play, so that Enter
/// plays at once; arrowing past songs fetches nothing.
const PREFETCH_TIMER: usize = 42;
const PREFETCH_MS: u32 = 400;

/// Choosing with Shift and the arrows, or Ctrl+A: how many are chosen is
/// said once the keys stop, after the screen reader has read the song
/// (milestone 7 test: the count was not said).
const CHOSEN_TIMER: usize = 44;
const CHOSEN_MS: u32 = 700;

/// Development only: how long BLISSTUDIO_PROBE=website waits before playing,
/// so the browser has opened suno.com as it does for the user.
const PROBE_TIMER: usize = 43;
const PROBE_MS: u32 = 8000;

/// Posted after start, so the window is up before the browser starts.
const WM_WARM: u32 = WM_APP + 15;

/// Posted when new songs are ready and Play new songs when ready is on, so
/// the Play window opens outside the handling of events.
const WM_PLAY_NEW: u32 = WM_APP + 17;
/// Posted by play_songs: the Play window opens with nothing else going on,
/// so that what arrives while it plays can change the lists.
const WM_PLAY_SONGS: u32 = WM_APP + 19;
/// Looks again at what waits for a window to close, this often.
const WAITING_TIMER: usize = 45;
const WAITING_MS: u32 = 400;

const WELCOME: &str = "Welcome to BlisStudio, an accessible interface for Suno, the music maker.

BlisStudio works with your own Suno account, and never needs your password: you sign in on Suno's own page, in a window of BlisStudio's, and Suno lets BlisStudio in. It works through Suno's official connection for apps, and, for what that does not offer, such as streaming and Discover, through suno.com's own pages, in an internal browser kept out of sight.

The list holds your songs, newest first. The Show tree beside it chooses others: the songs you like, those you have downloaded, and, in its Playlists and Workspaces branches, which Right Arrow opens, each playlist and workspace. Ctrl+F finds songs by their title or style, and Escape goes back.

Enter plays a song. Songs you have not downloaded stream through the internal browser, which signing in turns on; Options, Stream songs using internal browser, turns it off, and they then open on suno.com in your own browser. Ctrl+D downloads a song, after asking you, as the first download of a song uses one of your download credits.

The menus hold every command, with its shortcut. Press Alt to reach them. F1 opens the guide.

Press Enter to close this note.";

const ABOUT: &str = "BlisStudio, version {VERSION}.

An accessible interface for Suno, with a screen reader first. It works through Suno's official MCP server, and, for what that does not offer, such as streaming, Discover, comments and the trash, through suno.com's own pages in an internal browser.

BlisStudio is free and open source, under the MIT licence. Its sign-in comes from NoteFetch, and through it from plaud-cli by Lee Gonzales, also under the MIT licence. Its windows, player and announcements come from VidFetch.

Suno is a trademark of Suno, Inc. BlisStudio is not made or endorsed by Suno.";

struct App {
    cfg: Config,
    welcome: bool,
    problems: Vec<String>,
    worker: Option<Worker>,
    events: Arc<Mutex<VecDeque<UiEvent>>>,
    /// Which songs the list shows, and how many lists have been asked for,
    /// so pages of one no longer wanted are left alone.
    view: View,
    list: u64,
    songs: Vec<Song>,
    /// What the list shows now, one line per song.
    shown: Vec<String>,
    /// The songs those lines are for, by ID.
    shown_ids: Vec<String>,
    /// The song to choose again when the list is filled afresh.
    keep: Option<String>,
    /// The songs chosen before the list was fetched again, when there were
    /// several: chosen again as they come.
    keep_all: HashSet<String>,
    /// The songs downloaded once, which play in BlisStudio; None until known.
    downloaded: Option<HashSet<String>>,
    playlists: Vec<Group>,
    workspaces: Vec<Group>,
    /// The Create window's settings last time, to start from next time.
    last_request: crate::create::Request,
    /// The Remix window's settings last time, to start from next time.
    last_remix: crate::remix::Remix,
    /// The settings of the last sound effect, without its words.
    last_effect: crate::extras::Effect,
    /// The settings of the last speech, without its words.
    last_speech: crate::extras::Speech,
    /// The user's suno.com voices.
    voices: Vec<Group>,
    /// The user's custom models.
    custom_models: Vec<Group>,
    /// suno.com's voice page was opened: voices are fetched again when
    /// BlisStudio is next used.
    voices_stale: bool,
    /// The last Get stems was twelve parts.
    last_twelve: bool,
    /// Get stems: then downloaded as WAV (true) or MP3, or left.
    last_stem_fetch: Option<bool>,
    /// New songs to play, once WM_PLAY_NEW arrives.
    play_new: Vec<Song>,
    /// The playlists and workspaces in the menu open last, in its order, so
    /// that a choice means what was offered even if the lists change.
    menu_playlists: Vec<Group>,
    menu_workspaces: Vec<Group>,
    /// What the Show tree offers; each item's number is its place here.
    offered: Vec<View>,
    /// The Show tree's lines as last filled, so it is filled again only
    /// when something in it has changed.
    tree_lines: Vec<String>,
    /// The list the tree was last put on.
    tree_view: Option<View>,
    /// The last words found, offered again by Ctrl+F.
    last_find: String,
    me: Option<Me>,
    /// Searches, creators and playlists opened in Discover this session,
    /// newest last, shown under Discover in the tree.
    discovered: Vec<View>,
    /// Discover lists already read, by their page: shown again at once,
    /// until F5 (milestone 8 test).
    web_cache: std::collections::HashMap<String, Vec<Song>>,
    /// The lists left by opening a playlist or creator from a list, with
    /// the row that was chosen: Backspace goes back to them, like a folder
    /// (milestone 9 test).
    back: Vec<Left>,
    /// The comments window opens with focus in its box to write in.
    write_next: bool,
    /// How many times a Discover page is scrolled for more, by page, once
    /// More songs has asked for more than the first.
    web_more: std::collections::HashMap<String, u32>,
    /// More songs asked for on this page, with how many rows it had.
    more_from: Option<(String, usize)>,
    usage: Option<Usage>,
    signed_in: bool,
    fetching: bool,
    /// The first list after starting is said with who is signed in.
    greeted: bool,
    /// Set while signing in, so Escape can cancel it.
    signing_in: Option<Cancel>,
    /// The number of the list the sign-in under way brings, if it succeeds.
    sign_in_list: u64,
    /// Signed in to suno.com in the browser inside BlisStudio, as far as
    /// is known this time.
    web_signed_in: bool,
    /// The sign-in under way is in the user's own web browser.
    own_browser: bool,
    /// F11 or F12 moved a setting, not yet in the settings file.
    unsaved: bool,
    /// A change being made on suno.com's own pages, and the playlist or
    /// workspace as it was (for a song, its ID and title).
    acting: Option<(Task, Group)>,
    /// Changes waiting their turn, with what to say as each begins.
    queue: VecDeque<(Task, Group, String)>,
}

pub fn run(cfg: Config, problems: Vec<String>, welcome: bool) {
    let app = Box::new(App {
        cfg,
        welcome,
        problems,
        worker: None,
        events: Arc::default(),
        view: View::Mine,
        list: 0,
        songs: Vec::new(),
        shown: Vec::new(),
        shown_ids: Vec::new(),
        keep: None,
        keep_all: HashSet::new(),
        downloaded: None,
        playlists: Vec::new(),
        workspaces: Vec::new(),
        last_request: crate::create::Request::default(),
        last_remix: crate::remix::Remix::default(),
        last_effect: crate::extras::Effect::default(),
        last_speech: crate::extras::Speech::default(),
        voices: Vec::new(),
        custom_models: Vec::new(),
        voices_stale: false,
        last_twelve: false,
        last_stem_fetch: Some(true),
        play_new: Vec::new(),
        menu_playlists: Vec::new(),
        menu_workspaces: Vec::new(),
        offered: Vec::new(),
        discovered: Vec::new(),
        web_cache: std::collections::HashMap::new(),
        back: Vec::new(),
        write_next: false,
        web_more: std::collections::HashMap::new(),
        more_from: None,
        tree_lines: Vec::new(),
        tree_view: None,
        last_find: String::new(),
        me: None,
        usage: None,
        signed_in: crate::auth::has_sign_in(),
        fetching: false,
        greeted: false,
        signing_in: None,
        sign_in_list: 0,
        web_signed_in: false,
        own_browser: false,
        unsaved: false,
        acting: None,
        queue: VecDeque::new(),
    });
    let hwnd = unsafe {
        let Ok(instance) = GetModuleHandleW(None) else {
            return;
        };
        match CreateDialogParamW(
            Some(instance.into()),
            PCWSTR(IDD_MAIN as usize as *const u16),
            None,
            Some(dialog_proc),
            LPARAM(Box::into_raw(app) as isize),
        ) {
            Ok(h) => h,
            Err(_) => return,
        }
    };
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
    let mut msg = MSG::default();
    loop {
        // Zero is WM_QUIT and -1 an error; as_bool would spin forever on -1.
        let r = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if r.0 <= 0 {
            break;
        }
        if listen::dialog_message(&msg) {
            continue;
        }
        // Alt+T on the Status box already: say it again, every time. Left to
        // the dialog, the third press said nothing (VidFetch, milestone 2).
        if msg.message == WM_SYSKEYDOWN && msg.wParam.0 as u8 == b'T' {
            let status = unsafe { GetDlgItem(Some(hwnd), IDC_STATUS) };
            if status.is_ok_and(|s| unsafe { GetFocus() } == s) {
                crate::announce::say(hwnd, &get_text(hwnd, IDC_STATUS));
                continue;
            }
        }
        // Enter in the Show tree: that list now, and on to it.
        if msg.message == WM_KEYDOWN && msg.wParam.0 as u16 == VK_RETURN.0 && msg.hwnd == tree(hwnd)
        {
            let tv = tree(hwnd);
            let at = selected_item(tv);
            if item_view(tv, at).is_none() {
                // A branch: Enter opens or closes it, as Right and Left do.
                unsafe {
                    SendMessageW(
                        tv,
                        TVM_EXPAND,
                        Some(WPARAM(TVE_TOGGLE.0 as usize)),
                        Some(LPARAM(at.0)),
                    );
                }
            } else {
                unsafe {
                    SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(IDM_TREE_SHOW as usize)), None);
                }
            }
            continue;
        }
        // Alt+Enter: the chosen song's details, as Windows' Properties.
        if msg.message == WM_SYSKEYDOWN && msg.wParam.0 as u16 == VK_RETURN.0 {
            unsafe {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(IDM_DETAILS as usize)), None);
            }
            continue;
        }
        // The menus' shortcuts, for this window only: the other windows are
        // modal and run their own loops.
        if msg.message == WM_KEYDOWN
            && (msg.hwnd == hwnd || unsafe { IsChild(hwnd, msg.hwnd) }.as_bool())
            && let Some(id) = shortcut(
                msg.wParam.0 as u16,
                msg.hwnd == list(hwnd),
                msg.hwnd == tree(hwnd),
            )
        {
            // F6 or F7 held down does its work once.
            let once = SONG_ITEMS.iter().any(|(i, _)| *i == id)
                && !matches!(id, IDM_SONG_QUIETER | IDM_SONG_LOUDER);
            if !(once && listen::held(&msg)) {
                unsafe {
                    SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(id as usize)), None);
                }
            }
            continue;
        }
        // The whole keyboard behaviour of the window: Tab, Enter for the
        // default button, Escape, mnemonics.
        if unsafe { IsDialogMessageW(hwnd, &msg) }.as_bool() {
            continue;
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe fn app<'a>(hwnd: HWND) -> Option<&'a mut App> {
    unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App).as_mut() }
}

unsafe extern "system" fn dialog_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    unsafe {
        match message {
            WM_INITDIALOG => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, lparam.0);
                if let Some(app) = app(hwnd) {
                    app.worker = Some(Worker::start(hwnd, app.events.clone()));
                    fill_show(hwnd, app);
                    let ready = if app.signed_in {
                        "Connecting to Suno."
                    } else {
                        "Not signed in to Suno. Choose Sign in from the File menu."
                    };
                    set_text(hwnd, IDC_STATUS, ready);
                    focus(hwnd, IDC_LIST);
                    if app.signed_in {
                        app.fetching = true;
                        send(app, Command::Start);
                    }
                }
                let _ = PostMessageW(Some(hwnd), WM_START, WPARAM(0), LPARAM(0));
                0 // zero: we set the focus ourselves
            }
            WM_START => {
                if let Some(app) = app(hwnd) {
                    start(hwnd, app);
                    if app.cfg.play_through_website {
                        let _ = PostMessageW(Some(hwnd), WM_WARM, WPARAM(0), LPARAM(0));
                    }
                    if crate::dev_var("BLISSTUDIO_PROBE").is_ok_and(|v| {
                        v.starts_with("website:")
                            || v.ends_with("sign-in")
                            || v.starts_with("create")
                            || v.starts_with("remix-")
                            || v == "upload"
                            || v == "sound"
                            || v == "speech"
                            || v == "stems"
                            || v.starts_with("stem")
                            || v == "list"
                            || v == "edit-song"
                            || v == "web-check"
                            || v == "forget"
                            || v == "voices"
                            || v.starts_with("act:")
                            || v.starts_with("browse:")
                    }) {
                        // BLISSTUDIO_PROBE_MS: sooner or later, such as
                        // while the browser is still opening suno.com.
                        let ms = crate::dev_var("BLISSTUDIO_PROBE_MS")
                            .ok()
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(PROBE_MS);
                        SetTimer(Some(hwnd), PROBE_TIMER, ms, None);
                    }
                }
                1
            }
            WM_WARM => {
                crate::web::warm(hwnd);
                1
            }
            WM_PLAY_NEW => {
                arrived(hwnd, Waiting::PlayNew);
                1
            }
            WM_PLAY_SONGS => {
                play_window(hwnd);
                1
            }
            listen::WM_PLAY_LEVEL => {
                if let Some(app) = app(hwnd) {
                    app.cfg.duck_level = wparam.0 as u32;
                    app.unsaved = true;
                }
                1
            }
            crate::mediakeys::WM_MEDIA_KEY => {
                listen::media(wparam.0);
                1
            }
            listen::WM_PLAY_OVER => {
                play_over(hwnd, wparam.0);
                1
            }
            // A menu is open: what arrives waits, as for a window.
            WM_ENTERMENULOOP | WM_EXITMENULOOP => {
                IN_MENU.with(|m| m.set(message == WM_ENTERMENULOOP));
                0
            }
            WM_TIMER if wparam.0 == WAITING_TIMER => {
                // Seen free twice running: what was said as the window
                // closed is heard before anything opens.
                if front(hwnd) == Front::Busy {
                    SEEN_FREE.with(|f| f.set(false));
                } else if SEEN_FREE.with(|f| f.replace(true)) {
                    let _ = KillTimer(Some(hwnd), WAITING_TIMER);
                    SEEN_FREE.with(|f| f.set(false));
                    catch_up(hwnd);
                }
                0
            }
            WM_TIMER if wparam.0 == PROBE_TIMER => {
                let _ = KillTimer(Some(hwnd), PROBE_TIMER);
                if let Some(app) = app(hwnd) {
                    probe_website(hwnd, app);
                }
                0
            }
            crate::web::WM_WEB_SIGNED_IN => {
                arrived(
                    hwnd,
                    Waiting::WebSignedIn {
                        both: lparam.0 == 1,
                        yes: wparam.0 == 1,
                    },
                );
                1
            }
            crate::web::WM_WEB_DONE => {
                arrived(hwnd, Waiting::WebDone(wparam.0 == 1));
                1
            }
            crate::web::WM_WEB_CLOSED => {
                arrived(hwnd, Waiting::WebClosed);
                1
            }
            WM_APP_EVENTS => {
                let Some(events) = app(hwnd).map(|a| a.events.clone()) else {
                    return 1;
                };
                loop {
                    let next = events.lock().ok().and_then(|mut q| q.pop_front());
                    let Some(event) = next else { break };
                    arrived(hwnd, Waiting::Event(Box::new(event)));
                }
                1
            }
            WM_TIMER if wparam.0 == CHOSEN_TIMER => {
                let _ = KillTimer(Some(hwnd), CHOSEN_TIMER);
                if front(hwnd) == Front::Free
                    && let Some(app) = app(hwnd)
                {
                    say(hwnd, &chosen_words(hwnd, app));
                }
                0
            }
            WM_TIMER if wparam.0 == PREFETCH_TIMER => {
                let _ = KillTimer(Some(hwnd), PREFETCH_TIMER);
                if front(hwnd) == Front::Free
                    && let Some(app) = app(hwnd)
                    && app.signed_in
                    && let Some(song) = chosen(hwnd, app).filter(|s| playable(app, s))
                {
                    send(
                        app,
                        Command::Prefetch {
                            id: song.id.clone(),
                        },
                    );
                }
                0
            }
            WM_TIMER if wparam.0 == SHOW_TIMER => {
                let _ = KillTimer(Some(hwnd), SHOW_TIMER);
                // Only when focus went elsewhere in this window, as with
                // Tab: not when another window came to the front.
                let now = GetFocus();
                if !now.is_invalid()
                    && now != tree(hwnd)
                    && IsChild(hwnd, now).as_bool()
                    && let Some(app) = app(hwnd)
                {
                    show_chosen(hwnd, app);
                }
                0
            }
            WM_COMMAND => {
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                let Some(app) = app(hwnd) else { return 0 };
                match (id, code) {
                    (IDC_STATUS, EN_SETFOCUS) => caret_to_start(hwnd, IDC_STATUS),
                    (IDC_LIST, LBN_DBLCLK) => command(hwnd, app, IDM_PLAY),
                    (IDC_LIST, LBN_SELCHANGE) => {
                        SetTimer(Some(hwnd), PREFETCH_TIMER, PREFETCH_MS, None);
                        if GetKeyState(i32::from(VK_SHIFT.0)) < 0 {
                            SetTimer(Some(hwnd), CHOSEN_TIMER, CHOSEN_MS, None);
                        }
                        return 0;
                    }
                    (IDC_LIST | IDC_STATUS | IDC_SHOW, _) => return 0,
                    // The buttons do what their menu items do. Enter is Play
                    // anywhere it is the default.
                    (IDC_PLAY, _) => command(hwnd, app, IDM_PLAY),
                    (id, _) if id == IDOK.0 => command(hwnd, app, IDM_PLAY),
                    (IDC_DOWNLOAD, _) => command(hwnd, app, IDM_DOWNLOAD),
                    (IDC_REFRESH, _) => command(hwnd, app, IDM_REFRESH),
                    (id, _) if id == IDCANCEL.0 => escape(hwnd, app),
                    // Menus and shortcuts: code 0 or 1, no control.
                    (id, 0 | 1) if lparam.0 == 0 => command(hwnd, app, id),
                    _ => return 0,
                }
                1
            }
            // Shift+F10, the Applications key or a right click on the list
            // or the Show tree.
            WM_CONTEXTMENU => {
                let Some(app) = app(hwnd) else { return 0 };
                if wparam.0 == list(hwnd).0 as usize {
                    context_menu(hwnd, app, lparam);
                } else if wparam.0 == tree(hwnd).0 as usize {
                    tree_menu(hwnd, app, lparam);
                } else {
                    return 0;
                }
                1
            }
            WM_NOTIFY => {
                let hdr = &*(lparam.0 as *const NMHDR);
                // A list chosen in the Show tree is fetched on Enter, or
                // when focus leaves the tree, as with Tab: never as the
                // arrows go by (milestone 8 test: "each press of the arrow
                // key in the tree view triggers a refresh").
                if hdr.idFrom == IDC_SHOW as usize && hdr.code == NM_KILLFOCUS_CODE {
                    SetTimer(Some(hwnd), SHOW_TIMER, 1, None);
                }
                0
            }
            WM_INITMENUPOPUP => {
                if let Some(app) = app(hwnd) {
                    init_menu(hwnd, app);
                }
                0
            }
            WM_HELP => {
                help(hwnd);
                1
            }
            WM_ACTIVATEAPP if wparam.0 != 0 => {
                arrived(hwnd, Waiting::Activated);
                0
            }
            WM_CLOSE if front(hwnd) == Front::Busy => 1,
            WM_CLOSE => {
                // Escape can arrive as WM_CLOSE; only Alt+F4 and the close
                // button should end the app.
                if GetKeyState(VK_ESCAPE.0 as i32) < 0 {
                    if let Some(app) = app(hwnd) {
                        escape(hwnd, app);
                    }
                    return 1;
                }
                if let Some(app) = app(hwnd)
                    && let Some(c) = &app.signing_in
                {
                    c.cancel();
                }
                if !may_close(hwnd) {
                    return 1;
                }
                if let Some(app) = app(hwnd) {
                    keep_volume(hwnd, app);
                }
                let _ = DestroyWindow(hwnd);
                1
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            WM_NCDESTROY => {
                let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                if ptr != 0 {
                    drop(Box::from_raw(ptr as *mut App));
                }
                0
            }
            _ => 0,
        }
    }
}

/// Whether BlisStudio may close now: asked if that would cut something
/// short (log entry 27, item 21).
fn may_close(hwnd: HWND) -> bool {
    let mut doing: Vec<&str> = crate::worker::under_way();
    if let Some(app) = unsafe { app(hwnd) }
        && (app.acting.as_ref().is_some_and(|(t, _)| !t.reads())
            || app.queue.iter().any(|(t, _, _)| !t.reads()))
    {
        doing.push("a change on suno.com");
    }
    let what = match doing.as_slice() {
        [] => return true,
        [one] => one.to_string(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    };
    chime(Sound::Attention);
    let yes = message::ask(
        hwnd,
        &format!(
            "BlisStudio is still busy with {what}. If you close it now, that is not finished. Close it anyway?"
        ),
        "&Close anyway",
        "&Stay open",
        false,
    );
    if !yes {
        say(hwnd, "Staying open.");
    }
    yes
}

fn send(app: &App, command: Command) {
    send_cancellable(app, command, Cancel::new());
}

fn send_cancellable(app: &App, command: Command, cancel: Cancel) {
    if let Some(w) = &app.worker {
        w.send(command, cancel);
    }
}

/// After the window is shown: problems in the settings file, the first-run
/// welcome, and the offer to sign in.
fn start(hwnd: HWND, app: &mut App) {
    crate::web::VOLUME.store(app.cfg.stream_volume, std::sync::atomic::Ordering::Relaxed);
    SOUNDS.with(|s| s.set((app.cfg.sounds, app.cfg.sound_volume)));
    listen::lower_to(app.cfg.duck.then_some(app.cfg.duck_level));
    if !app.problems.is_empty() {
        let text = format!(
            "Some of your settings could not be read, so BlisStudio used its own for those. The settings file is {}.\n\n{}",
            config::config_path().display(),
            app.problems.join("\n")
        );
        message::problem(hwnd, &text);
    }
    if app.welcome {
        message::welcome(hwnd, WELCOME);
        // Written now, so the welcome comes only once.
        save(hwnd, app);
        if !app.signed_in
            && message::ask(
                hwnd,
                "To list your songs, BlisStudio needs you to sign in to Suno. Suno's sign-in page will open. Sign in now?",
                "&Sign in",
                "&Not now",
                true,
            )
        {
            command(hwnd, app, IDM_SIGN_IN);
        }
    }
    if std::env::args().any(|a| a == crate::newer::UPDATED) {
        say(
            hwnd,
            &format!(
                "BlisStudio is updated to version {}.",
                env!("CARGO_PKG_VERSION")
            ),
        );
    } else if crate::dev_var("BLISSTUDIO_PROBE").is_err() {
        // Said only if there is one: nothing is said of the latest.
        send(
            app,
            Command::Newer {
                asked: false,
                betas: app.cfg.betas,
            },
        );
    }
    focus(hwnd, IDC_LIST);
}

/// What GitHub said of a newer BlisStudio; asked, offers to install it.
/// From VidFetch's `ui.rs`.
fn newer_found(
    hwnd: HWND,
    app: &mut App,
    asked: bool,
    answer: std::result::Result<Option<crate::newer::Release>, String>,
) {
    let release = match answer {
        Ok(Some(r)) if asked => r,
        Ok(Some(r)) => {
            return say(
                hwnd,
                &format!(
                    "BlisStudio {} is available. Check for a newer version, in the Help menu, installs it.",
                    r.tag
                ),
            );
        }
        Ok(None) if asked => {
            return say(
                hwnd,
                &format!(
                    "You have version {}, the latest of BlisStudio.",
                    env!("CARGO_PKG_VERSION")
                ),
            );
        }
        Err(_) if asked => {
            return say(
                hwnd,
                "GitHub could not be reached to look for a newer version. Check your internet connection, then try again.",
            );
        }
        _ => return,
    };
    let tag = release.tag.clone();
    let yes = message::ask(
        hwnd,
        &format!(
            "BlisStudio {tag} is available; you have {}. Install it now? It takes a few seconds, then BlisStudio starts again by itself. Your sign-in, settings and downloads stay as they are. Anything being made on Suno goes on, and is in My songs when it is done.",
            env!("CARGO_PKG_VERSION")
        ),
        "&Install now",
        "&Not now",
        true,
    );
    focus(hwnd, IDC_LIST);
    if !yes {
        return say(hwnd, "Not installed.");
    }
    say(hwnd, &format!("Fetching BlisStudio {tag}. Please wait."));
    send(app, Command::Install { release });
}

/// The new BlisStudio is in place: it is started, and this one closes. If
/// it could not be, says why and offers its page.
fn installed(
    hwnd: HWND,
    app: &mut App,
    tag: &str,
    done: std::result::Result<std::path::PathBuf, String>,
) {
    let why = match done.and_then(|exe| crate::newer::restart(&exe)) {
        Ok(()) => {
            save(hwnd, app);
            std::process::exit(0);
        }
        Err(why) => why,
    };
    if message::ask(
        hwnd,
        &format!(
            "BlisStudio {tag} could not be installed: {why}. This version goes on working. Open the new version's page in your browser, to download it yourself?"
        ),
        "&Open the page",
        "&Not now",
        true,
    ) {
        browse(&format!(
            "https://github.com/ldefontenay/blisstudio/releases/tag/{tag}"
        ));
    }
    focus(hwnd, IDC_LIST);
}

/// Nothing of the account stays for the next one: its lists, voices and
/// models, what was found, and what was last made (log entry 27, item 6).
fn forget_account(app: &mut App) {
    app.me = None;
    app.usage = None;
    app.downloaded = None;
    app.playlists.clear();
    app.workspaces.clear();
    app.menu_playlists.clear();
    app.menu_workspaces.clear();
    app.voices.clear();
    app.custom_models.clear();
    app.voices_stale = false;
    app.discovered.clear();
    app.web_cache.clear();
    app.web_more.clear();
    app.more_from = None;
    app.back.clear();
    app.keep = None;
    app.keep_all.clear();
    app.play_new.clear();
    app.write_next = false;
    app.last_find.clear();
    app.last_request = Default::default();
    app.last_remix = Default::default();
    app.last_effect = Default::default();
    app.last_speech = Default::default();
}

/// A list left for another, to go back to.
struct Left {
    view: View,
    /// The song that was chosen, by ID; empty if none.
    row: String,
    /// What it held, to be shown again at once, as a folder is. None if it
    /// had not all arrived, or has changed since: it is then fetched again.
    songs: Option<Vec<Song>>,
}

/// Something that has arrived for the main window: from the worker, or from
/// the internal browser.
enum Waiting {
    Event(Box<UiEvent>),
    /// New songs, whose arrival has been said already.
    Made(Vec<Song>, String),
    /// `app.play_new` is to be played.
    PlayNew,
    WebSignedIn {
        both: bool,
        yes: bool,
    },
    WebDone(bool),
    WebClosed,
    /// BlisStudio has come to the front.
    Activated,
}

/// What is over the main window now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Front {
    Free,
    /// The Play window, with nothing over it.
    Playing,
    /// Any other window or question, or a menu. The user is in the middle
    /// of something, and what opened it still holds the window's data.
    Busy,
}

thread_local! {
    static WAITING: std::cell::RefCell<VecDeque<Waiting>> = const { std::cell::RefCell::new(VecDeque::new()) };
    static IN_MENU: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static SEEN_FREE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Whether sounds are on, and how loud, for `chime`.
    static SOUNDS: std::cell::Cell<(bool, config::Volume)> = const { std::cell::Cell::new((false, config::Volume::Quiet)) };
    /// What the Play window is to play: the songs, which one, and whether
    /// they are the list's.
    static TO_PLAY: std::cell::RefCell<Option<(Vec<Song>, usize, bool)>> = const { std::cell::RefCell::new(None) };
}

/// A menu of another window's, such as the Play window's, opens or closes.
pub fn in_menu(open: bool) {
    IN_MENU.with(|m| m.set(open));
}

/// Where a context menu goes, from WM_CONTEXTMENU's `at`: under the control
/// with focus when it came from the keyboard.
pub fn menu_point(at: LPARAM) -> POINT {
    if at.0 as i32 != -1 {
        return POINT {
            x: (at.0 & 0xFFFF) as i16 as i32,
            y: ((at.0 >> 16) & 0xFFFF) as i16 as i32,
        };
    }
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(GetFocus(), &mut r);
    }
    POINT {
        x: r.left + 8,
        y: r.bottom,
    }
}

/// The same for a list with one choice: under its chosen line, or at the
/// mouse, whose line is then chosen.
pub fn list_point(lb: HWND, at: LPARAM) -> POINT {
    let mut point = menu_point(at);
    unsafe {
        if at.0 as i32 == -1 {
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
                let line = WPARAM((hit & 0xFFFF) as usize);
                SendMessageW(lb, LB_SETCURSEL, Some(line), None);
            }
        }
    }
    point
}

/// Shows a context menu of `items`, each its ID, words and whether it is
/// ticked; 0 is a line between groups. The ID chosen, or 0. Words carry the
/// item's key after a tab, so that the menu teaches it (milestone 19 test).
pub fn popup(owner: HWND, at: POINT, items: &[(i32, &str, bool)]) -> i32 {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return 0;
        };
        for (id, words, ticked) in items {
            if *id == 0 {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                continue;
            }
            let w = wide(words);
            let tick = if *ticked { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(menu, MF_STRING | tick, *id as usize, PCWSTR(w.as_ptr()));
        }
        let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON;
        let id = TrackPopupMenu(menu, flags, at.x, at.y, None, owner, None).0;
        let _ = DestroyMenu(menu);
        id
    }
}

fn front(hwnd: HWND) -> Front {
    if IN_MENU.with(|m| m.get()) {
        return Front::Busy;
    }
    // A window over another disables it, message boxes and file windows too.
    let enabled = |w: HWND| {
        unsafe { windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(w) }.as_bool()
    };
    if enabled(hwnd) {
        Front::Free
    } else if listen::window().is_some_and(enabled) {
        Front::Playing
    } else {
        Front::Busy
    }
}

/// Everything that arrives comes through here. What is only said is said
/// now. The rest may change the lists or open a window: it is done now if
/// nothing is in the way, and otherwise once the user closes the window
/// they are in (log entry 27, items 11 and 39, and Q2).
fn arrived(hwnd: HWND, what: Waiting) {
    let what = match what {
        Waiting::Event(e) => match *e {
            UiEvent::Say(text, s) => {
                if let Some(s) = s {
                    chime(s);
                }
                return say(hwnd, &text);
            }
            UiEvent::Note(text) => return set_text(hwnd, IDC_STATUS, &text),
            UiEvent::Used(ticket) => return crate::drafts::used(&ticket),
            UiEvent::Lines { id, lines, status } => {
                return listen::lines_arrived(&id, lines, &status);
            }
            other => Waiting::Event(Box::new(other)),
        },
        w => w,
    };
    let now = front(hwnd);
    let waits = !may_go(hwnd, &what, now);
    let what = if waits { tell(hwnd, what) } else { what };
    WAITING.with(|w| {
        let mut w = w.borrow_mut();
        // Once is enough for these.
        let again = |a: &Waiting, b: &Waiting| {
            matches!(
                (a, b),
                (Waiting::Activated, Waiting::Activated) | (Waiting::PlayNew, Waiting::PlayNew)
            ) || matches!((a, b), (Waiting::Event(a), Waiting::Event(b))
                if matches!((&**a, &**b), (UiEvent::SignInNeeded(_), UiEvent::SignInNeeded(_))))
        };
        if !w.iter().any(|x| again(x, &what)) {
            w.push_back(what);
        }
    });
    catch_up(hwnd);
}

/// Whether `what` can be dealt with while `now` is over the main window.
fn may_go(hwnd: HWND, what: &Waiting, now: Front) -> bool {
    match now {
        Front::Free => true,
        Front::Busy => false,
        // Over a song, only what was asked for there opens a window: the
        // credit question, and what Suno says about the song.
        Front::Playing => match what {
            Waiting::Event(e) => !matches!(
                **e,
                UiEvent::Details(_)
                    | UiEvent::Reuse(_)
                    | UiEvent::EditSong(_)
                    | UiEvent::VoiceList(_)
                    | UiEvent::SignInNeeded(_)
                    | UiEvent::Newer { .. }
                    | UiEvent::Installed { .. }
            ),
            Waiting::WebDone(ok) => !(*ok && opens_window(hwnd).is_some()),
            _ => true,
        },
    }
}

/// What the task under way on suno.com brings, if it opens a window.
fn opens_window(hwnd: HWND) -> Option<String> {
    match unsafe { app(hwnd) }?.acting.as_ref()? {
        (Task::Comments { .. }, g) => Some(format!("The comments on {} are here.", g.name)),
        (Task::Notifications, _) => Some("Your notifications are here.".into()),
        _ => None,
    }
}

/// `what` has to wait: a sound, and what it is, if the user is waiting for
/// it.
fn tell(hwnd: HWND, what: Waiting) -> Waiting {
    let what = match what {
        Waiting::Event(e) => match *e {
            UiEvent::Created { songs, what } => {
                let (sound, said) = made_words(&songs, &what);
                chime(sound);
                say(hwnd, &said);
                return Waiting::Made(songs, what);
            }
            other => Waiting::Event(Box::new(other)),
        },
        w => w,
    };
    let opens = |s: String| format!("{s} It opens when you close this window.");
    let (sound, said) = match &what {
        Waiting::Event(e) => match &**e {
            UiEvent::Report { said, .. } => (Sound::Finished, opens(said.clone())),
            UiEvent::Details(s) => (
                Sound::Finished,
                format!(
                    "The details of {} are here. They open when you close this window.",
                    suno::title_of(s)
                ),
            ),
            UiEvent::Reuse(s) => (
                Sound::Finished,
                format!(
                    "The words and style of {} are here. New song opens with them when you close this window.",
                    suno::title_of(s)
                ),
            ),
            UiEvent::EditSong(s) => (
                Sound::Finished,
                opens(format!(
                    "The text of {} is here to edit.",
                    suno::title_of(s)
                )),
            ),
            UiEvent::VoiceList(_) => (
                Sound::Finished,
                opens("Your list of voices is here.".into()),
            ),
            UiEvent::NeedsCredit { songs, .. } => (
                Sound::Attention,
                match songs.as_slice() {
                    [(song, _)] => format!(
                        "{} needs a download credit. BlisStudio asks about it when you close this window.",
                        suno::title_of(song)
                    ),
                    more => format!(
                        "{} songs need a download credit each. BlisStudio asks about them when you close this window.",
                        more.len()
                    ),
                },
            ),
            UiEvent::StemsNeedCredit { set, .. } => (
                Sound::Attention,
                format!(
                    "The stems of {} need download credits. BlisStudio asks about it when you close this window.",
                    set.name
                ),
            ),
            UiEvent::Newer { asked: true, .. } => (
                Sound::Finished,
                opens("GitHub has answered about a newer version.".into()),
            ),
            _ => return what,
        },
        Waiting::WebDone(true) => match opens_window(hwnd) {
            Some(s) => (
                Sound::Finished,
                format!("{s} They open when you close this window."),
            ),
            None => return what,
        },
        _ => return what,
    };
    chime(sound);
    say(hwnd, &said);
    what
}

/// Deals with what is waiting, as far as it can be now; a timer comes back
/// for the rest.
fn catch_up(hwnd: HWND) {
    loop {
        let now = front(hwnd);
        // Taken out before it is dealt with: a window it opens brings more.
        let next = WAITING.with(|w| {
            let mut w = w.borrow_mut();
            let at = w.iter().position(|x| may_go(hwnd, x, now))?;
            w.remove(at)
        });
        let Some(next) = next else { break };
        let Some(app) = (unsafe { app(hwnd) }) else {
            return;
        };
        match next {
            Waiting::Event(e) => event_arrived(hwnd, app, *e),
            Waiting::Made(songs, what) => created(hwnd, app, songs, &what, true),
            Waiting::PlayNew => {
                let songs = std::mem::take(&mut app.play_new);
                if !songs.is_empty() && !listen::in_use() {
                    play_songs(hwnd, songs, 0, false);
                }
            }
            Waiting::WebSignedIn { both, yes } => {
                if both {
                    signed_in_both(hwnd, app, yes);
                } else {
                    streaming_checked(hwnd, app, yes);
                }
                next_task(hwnd, app);
            }
            Waiting::WebDone(ok) => acted(hwnd, app, ok),
            Waiting::WebClosed => {
                unsafe {
                    let _ = SetForegroundWindow(hwnd);
                }
                focus(hwnd, IDC_LIST);
                if let Some(c) = app.signing_in.take() {
                    c.cancel();
                }
                next_task(hwnd, app);
            }
            Waiting::Activated => {
                // Back from suno.com's voice page: a new voice may be ready.
                if app.voices_stale && app.signed_in {
                    app.voices_stale = false;
                    send(app, Command::Voices);
                }
            }
        }
    }
    if WAITING.with(|w| !w.borrow().is_empty()) {
        unsafe {
            SetTimer(Some(hwnd), WAITING_TIMER, WAITING_MS, None);
        }
    }
}

/// A sound, if sounds are on, without the window's data.
fn chime(s: Sound) {
    let (on, volume) = SOUNDS.with(|s| s.get());
    if on {
        sound::play(s, volume);
    }
}

fn event_arrived(hwnd: HWND, app: &mut App, event: UiEvent) {
    match event {
        UiEvent::Newer { asked, answer } => newer_found(hwnd, app, asked, answer),
        UiEvent::Installed { tag, done } => installed(hwnd, app, &tag, done),
        UiEvent::Say(text, s) => {
            if let Some(s) = s {
                play(app, s);
            }
            say(hwnd, &text);
        }
        UiEvent::Note(text) => set_text(hwnd, IDC_STATUS, &text),
        UiEvent::SignInEnded => {
            app.signing_in = None;
            crate::web::suno_sign_in_over();
        }
        UiEvent::SignInPage(url) => suno_sign_in_page(hwnd, app, &url),
        UiEvent::SignedIn(me, list) => {
            app.signed_in = true;
            if list != 0 && list == app.sign_in_list {
                // Signed in afresh: My songs, from the start. Another
                // account sees nothing of the last one's.
                let same = app.me.as_ref().is_none_or(|m| m.handle == me.handle);
                if !same {
                    forget_account(app);
                }
                app.greeted = false;
                app.back.clear();
                app.songs.clear();
                app.view = View::Mine;
                app.list = list;
                app.fetching = true;
                fill_show(hwnd, app);
                fill_list(hwnd, app, true);
            }
            app.me = Some(me);
        }
        UiEvent::Used(key) => crate::drafts::used(&key),
        UiEvent::SignedOut => {
            listen::stop();
            // The internal browser is signed out of suno.com too, so the
            // next sign-in can be another account.
            if let Err(why) = crate::web::forget_suno(hwnd) {
                say(
                    hwnd,
                    &format!(
                        "{why} Before signing in with another account, close BlisStudio, then delete the Browser folder in {}.",
                        crate::config::local_dir().display()
                    ),
                );
            }
            app.signed_in = false;
            app.web_signed_in = false;
            app.acting = None;
            app.queue.clear();
            forget_account(app);
            crate::drafts::forget_all();
            crate::history::forget();
            // Any list still on its way is this account's: not wanted.
            app.list += 1;
            app.fetching = false;
            app.songs.clear();
            app.view = View::Mine;
            app.greeted = false;
            fill_show(hwnd, app);
            fill_list(hwnd, app, true);
        }
        UiEvent::SignInNeeded(expired) => {
            app.signed_in = false;
            let text = if expired {
                "Your Suno sign-in has expired. Sign in again now? Suno's sign-in page will open."
            } else {
                "You are not signed in to Suno. Sign in now? Suno's sign-in page will open."
            };
            if app.signing_in.is_none() && message::ask(hwnd, text, "&Sign in", "&Not now", true) {
                command(hwnd, app, IDM_SIGN_IN);
            }
        }
        UiEvent::Usage(u) => app.usage = Some(u),
        UiEvent::Songs {
            list,
            mut songs,
            first,
        } => {
            if list != app.list {
                return;
            }
            // Only someone else's song keeps its creator's handle. Not yet
            // knowing who the user is, all are taken as theirs, as before.
            let me = app
                .me
                .as_ref()
                .map(|m| m.handle.clone())
                .unwrap_or_default();
            for s in songs.iter_mut() {
                if me.is_empty() || s.handle.eq_ignore_ascii_case(&me) {
                    s.handle.clear();
                }
            }
            // Stems made here stay out of My songs (log entry 17, Q1).
            if matches!(app.view, View::Mine | View::Search(_)) {
                let stems = crate::stems::all_ids();
                if !stems.is_empty() {
                    songs.retain(|s| !stems.contains(&s.id));
                }
            }
            if first {
                app.keep = chosen(hwnd, app).map(|s| s.id.clone()).or(app.keep.take());
                let all = chosen_all(hwnd, app);
                app.keep_all = if all.len() > 1 {
                    all.into_iter().map(|i| app.songs[i].id.clone()).collect()
                } else {
                    HashSet::new()
                };
                app.songs = songs;
            } else {
                app.songs.extend(songs);
            }
            fill_list(hwnd, app, first);
        }
        UiEvent::ListDone {
            list,
            count,
            asked,
            more,
            failed,
        } => {
            if list != app.list {
                return;
            }
            app.fetching = false;
            app.keep_all.clear();
            if failed {
                return;
            }
            if count == 0 {
                app.songs.clear();
                fill_list(hwnd, app, true);
            }
            let mut text = list_said(&app.view, count);
            if count == 0 && matches!(app.view, View::Search(_)) && !app.back.is_empty() {
                text.push_str(" Escape goes back.");
            }
            if more {
                text.push_str(" Only the newest are listed; the rest are on suno.com.");
            }
            if !app.greeted {
                app.greeted = true;
                if let Some(me) = &app.me {
                    let name = if me.display_name.is_empty() {
                        &me.handle
                    } else {
                        &me.display_name
                    };
                    if !name.is_empty() && !asked {
                        text = format!("Signed in as {name}. {text}");
                    }
                }
            }
            if asked {
                play(app, Sound::Finished);
            }
            say(hwnd, &text);
            probe_play(hwnd, app);
        }
        UiEvent::Groups {
            playlists,
            workspaces,
        } => {
            app.playlists = playlists;
            app.workspaces = workspaces;
            fill_show(hwnd, app);
        }
        UiEvent::Voices(v) => app.voices = v,
        UiEvent::CustomModels(m) => app.custom_models = m,
        UiEvent::VoiceList(list) => your_voices(hwnd, app, &list),
        UiEvent::VoicePage(url) => {
            if browse(&url) {
                app.voices_stale = true;
                say(
                    hwnd,
                    "suno.com's Create page is opening in your browser, signed in as you are there. Choose Voice, then Create Voice, and record or upload at least 10 seconds of your singing; suno.com then asks you to verify it is you. Once your voice is ready, it is offered in New song, under Vocal gender, and in Cover, Extend and Speech.",
                );
            } else {
                refused(hwnd, app, "Windows could not open your browser.");
            }
        }
        UiEvent::StemsNeedCredit {
            set,
            wav,
            folder,
            need,
            credits,
        } => {
            let each = if need == 1 {
                "1 of them needs a download credit".to_string()
            } else {
                format!("{need} of them need a download credit each")
            };
            let text = format!(
                "Download the {} stems of {}? Suno counts stems as downloads, and {each}. These are download credits, not song credits: you have {credits}.\n\nThere are two ways. Download {} itself first, for 1 download credit, into your download folder: then all its stems are free. Or spend {need} download credit{} on the stems alone.",
                set.stems.len(),
                set.name,
                set.name,
                if need == 1 { "" } else { "s" }
            );
            let stems = format!(
                "&Stems alone, {need} credit{}",
                if need == 1 { "" } else { "s" }
            );
            let spend = match message::choose(
                listen::window().unwrap_or(hwnd),
                &text,
                "&Download the song, 1 credit",
                &stems,
                "&Not now",
            ) {
                1 => crate::worker::StemSpend::Song,
                2 => crate::worker::StemSpend::Stems,
                _ => {
                    return say(hwnd, "Nothing downloaded, and no credits spent.");
                }
            };
            send(
                app,
                Command::StemFiles {
                    set,
                    wav,
                    folder,
                    spend,
                },
            );
        }
        UiEvent::Lines { id, lines, status } => listen::lines_arrived(&id, lines, &status),
        UiEvent::Report {
            said,
            heading,
            text,
        } => {
            play(app, Sound::Finished);
            say(hwnd, &said);
            // Over the Play window, if it is open, so as not to lose it.
            let owner = listen::window().unwrap_or(hwnd);
            message::report(owner, &heading, &text);
        }
        UiEvent::Downloaded(ids) => {
            app.downloaded = Some(ids);
            fill_list(hwnd, app, false);
        }
        UiEvent::NeedsCredit { songs, of, credits } => {
            needs_credit(hwnd, app, songs, of, credits);
        }
        UiEvent::Saved { id, .. } => {
            app.downloaded.get_or_insert_with(HashSet::new).insert(id);
            left_changed(app, |v| *v == View::Downloaded);
            fill_list(hwnd, app, false);
        }
        UiEvent::Details(song) => message::details(hwnd, &song.details()),
        UiEvent::Reuse(song) => reuse_song(hwnd, app, &song),
        UiEvent::EditSong(song) => {
            let name = suno::title_of(&song);
            let asked = crate::songedit::ask(hwnd, &song.id, &song.title, &song.lyrics);
            focus(hwnd, IDC_LIST);
            match asked {
                Some(changes) if !changes.none() => {
                    say(hwnd, &format!("Saving the changes to {name}."));
                    send(
                        app,
                        Command::SaveSong {
                            id: song.id,
                            changes,
                        },
                    );
                }
                Some(_) => say(hwnd, "Nothing was changed."),
                None => closed_unsent(hwnd, "Not changed.", &crate::songedit::draft_key(&song.id)),
            }
        }
        UiEvent::Edited { id, title, lyrics } => {
            crate::drafts::used(&crate::songedit::draft_key(&id));
            let mut name = String::new();
            change_left(app, &id, |s| {
                if let Some(t) = &title {
                    s.title = t.clone();
                }
                if let Some(l) = &lyrics {
                    s.lyrics = l.clone();
                }
            });
            for s in app.songs.iter_mut().filter(|s| s.id == id) {
                if let Some(t) = &title {
                    s.title = t.clone();
                }
                if let Some(l) = &lyrics {
                    s.lyrics = l.clone();
                }
                name = suno::title_of(s);
            }
            fill_list(hwnd, app, false);
            play(app, Sound::Finished);
            say(
                hwnd,
                &if lyrics.is_some() {
                    format!(
                        "Saved the changes to {name}. Suno times the new lyrics again, for the read-along, in a few minutes."
                    )
                } else {
                    format!("Saved the changes to {name}.")
                },
            );
        }
        UiEvent::Created { songs, what } => created(hwnd, app, songs, &what, false),
        UiEvent::Removed { list, id } => {
            if list == app.list {
                remove_row(hwnd, app, &id);
            }
        }
        UiEvent::Published { id, public } => {
            let seen = if public { "public" } else { "private" };
            for s in app.songs.iter_mut().filter(|s| s.id == id) {
                s.visibility = seen.into();
            }
            change_left(app, &id, |s| s.visibility = seen.into());
            fill_list(hwnd, app, false);
        }
        UiEvent::Liked { id, on } => {
            for s in app.songs.iter_mut().filter(|s| s.id == id) {
                s.liked = on;
            }
            for s in app.web_cache.values_mut().flatten().filter(|s| s.id == id) {
                s.liked = on;
            }
            change_left(app, &id, |s| s.liked = on);
            left_changed(app, |v| *v == View::Liked);
            fill_list(hwnd, app, false);
        }
        UiEvent::Browse(url) => {
            if browse(&url) {
                say(
                    hwnd,
                    "Opening Suno's page for more credits in your browser.",
                );
            } else {
                refused(hwnd, app, "Windows could not open your browser.");
            }
        }
    }
}

/// Some of the songs to download need a credit each: asked once for all of
/// them (log entry 27, item 12), over the Play window if it is open.
fn needs_credit(
    hwnd: HWND,
    app: &mut App,
    mut songs: Vec<(Song, String)>,
    of: usize,
    credits: i64,
) {
    let n = songs.len();
    let one = (n == 1)
        .then(|| songs.first().map(|(s, _)| suno::title_of(s)))
        .flatten();
    if credits <= 0 {
        // A free plan has none at all (log entry 26).
        let free = app
            .usage
            .as_ref()
            .is_some_and(|u| u.plan.to_lowercase().starts_with("free"));
        let (have, they) = match &one {
            Some(title) => (format!("{title} has"), "it"),
            None => (format!("{n} songs have"), "they"),
        };
        let why = if free {
            format!(
                "Suno's free plan has no download credits, so {they} cannot be downloaded. You can still play {} in BlisStudio if you stream songs using the internal browser, in the Options menu.",
                if n == 1 { "it" } else { "them" }
            )
        } else {
            format!("you have no download credits left, so {they} cannot be downloaded now.")
        };
        return refused(
            hwnd,
            app,
            &format!(
                "{have} not been downloaded before, and {why} Account, Get more credits on suno.com, shows Suno's plans."
            ),
        );
    }
    let can = n.min(credits as usize);
    let question = match &one {
        Some(title) => format!(
            "{title} has not been downloaded before, so downloading it uses one of your {credits} download credits. After that it can be played in BlisStudio whenever you like, and downloaded again at no cost. Download it?"
        ),
        None => {
            let which = if n == of {
                format!(
                    "None of these {n} songs has been downloaded before, so each needs a download credit."
                )
            } else {
                format!(
                    "{n} of these {of} songs have not been downloaded before, so each of those needs a download credit. The others need none."
                )
            };
            let ask = if can == n {
                format!("You have {credits}. Spend {n}, and download them?")
            } else if can == 1 {
                "You have only 1. Spend it, and download the first of them?".to_string()
            } else {
                format!("You have only {credits}. Spend them, and download the first {can}?")
            };
            format!(
                "{which} After that they can be played in BlisStudio whenever you like, and downloaded again at no cost. {ask}"
            )
        }
    };
    let yes = match can {
        1 => "&Download".to_string(),
        _ => format!("&Download, {can} credits"),
    };
    play(app, Sound::Attention);
    let owner = listen::window().unwrap_or(hwnd);
    if !message::ask(owner, &question, &yes, "&Not now", false) {
        return say(
            hwnd,
            if n == 1 {
                "Not downloaded. No credit was used."
            } else {
                "Those are not downloaded. No credit was used."
            },
        );
    }
    songs.truncate(can);
    set_text(
        hwnd,
        IDC_STATUS,
        &match songs.as_slice() {
            [(song, _)] => format!("Downloading {}.", suno::title_of(song)),
            more => format!("Downloading {} songs.", more.len()),
        },
    );
    send(
        app,
        Command::Download {
            songs,
            folder: app.cfg.download_folder.clone(),
            spend: true,
        },
    );
}

/// A row that is not a song, such as a creator, and something only a song
/// can have done to it: said, and true (log entry 27, item 17). Adding
/// several rows to a playlist leaves out what is not a song by itself.
fn row_refuses(hwnd: HWND, app: &App, id: i32) -> bool {
    let Some(row) = chosen(hwnd, app).filter(|s| not_a_song(s)) else {
        return false;
    };
    let songs_only = [
        IDM_STUDIO_OPEN,
        IDM_STUDIO,
        IDM_LIKE,
        IDM_DETAILS,
        IDM_COMMENTS,
        IDM_WRITE_COMMENT,
        IDM_REUSE,
        IDM_COVER,
        IDM_EXTEND,
        IDM_MASHUP,
    ]
    .contains(&id);
    let needs_page = [
        IDM_OPEN_PAGE,
        IDM_COPY_LINK,
        IDM_CREATOR,
        IDM_FOLLOW,
        IDM_UNFOLLOW,
    ]
    .contains(&id);
    if !songs_only && !(needs_page && more_row(row)) {
        return false;
    }
    let title = suno::title_of(row);
    let why = match row.status.as_str() {
        "more" => {
            "This row only fetches more from this page, with Enter. Choose a song first.".into()
        }
        "creator" => format!("{title} is a creator, not a song. Enter lists their songs."),
        "genre" => format!("{title} is a genre, not a song. Enter shows suno.com's page for it."),
        "album" => format!("{title} is an album, not a song. Enter lists its songs."),
        _ => format!("{title} is a playlist, not a song. Enter lists its songs."),
    };
    refused(hwnd, app, &why);
    true
}

/// Commands from the menus, the buttons and their shortcuts. Every one says
/// what it did, even when it could not.
fn command(hwnd: HWND, app: &mut App, id: i32) {
    if let Some((_, what)) = SONG_ITEMS.iter().find(|(i, _)| *i == id) {
        if *what == listen::Do::Window {
            coming_back(app);
        }
        if !listen::ask(*what) {
            refused(hwnd, app, "Nothing is playing.");
        }
        return;
    }
    // In Discover, what works only on the user's own songs says so.
    if matches!(app.view, View::Web(..))
        && [
            IDM_STUDIO_OPEN,
            IDM_STUDIO,
            IDM_DOWNLOAD,
            IDM_SONG_PUBLIC,
            IDM_TRASH_SONG,
            IDM_RESTORE,
            IDM_PURGE,
            IDM_DELETE_KEY,
            IDM_WHOLE,
            IDM_STEMS,
            IDM_MIDI,
            IDM_ANALYSIS,
            IDM_ASK,
            IDM_STEM_FILES,
            IDM_NEW_WORKSPACE,
            IDM_OUT_OF_WORKSPACE,
            IDM_REMOVE,
            IDM_WORDS,
            IDM_EDIT_SONG,
        ]
        .contains(&id)
        || (matches!(app.view, View::Web(..))
            && (IDM_WORKSPACES..IDM_WORKSPACES + MOST_IN_MENU).contains(&id))
    {
        return refused(
            hwnd,
            app,
            "That works only on your own songs, and this is Discover: other people's music. Like, Add to playlist, Cover, Extend, Mash up, Songs by this creator and Follow this creator work here.",
        );
    }
    // Someone else's song among the user's own, as in a playlist of theirs.
    if !matches!(app.view, View::Web(..))
        && let Some(song) = chosen(hwnd, app).filter(|s| others(s)).cloned()
        && ([
            IDM_STUDIO_OPEN,
            IDM_STUDIO,
            IDM_DOWNLOAD,
            IDM_SONG_PUBLIC,
            IDM_TRASH_SONG,
            IDM_WHOLE,
            IDM_STEMS,
            IDM_MIDI,
            IDM_ANALYSIS,
            IDM_ASK,
            IDM_STEM_FILES,
            IDM_WORDS,
            IDM_EDIT_SONG,
        ]
        .contains(&id)
            || (id == IDM_DELETE_KEY && !matches!(app.view, View::Playlist(..))))
    {
        let by = creator_of(&song).map(|(_, name)| name).unwrap_or_default();
        return refused(
            hwnd,
            app,
            &format!(
                "That works only on your own songs, and {} is by {by}. Like, Add to playlist, Remove from this playlist, Cover, Extend, Mash up, Songs by this creator and Follow this creator work on it.",
                suno::title_of(&song)
            ),
        );
    }
    match id {
        _ if row_refuses(hwnd, app, id) => {}
        IDM_SIGN_IN => sign_in(hwnd, app, false),
        IDM_SIGN_IN_OWN => sign_in(hwnd, app, true),
        IDM_TREE_SHOW => {
            unsafe {
                let _ = KillTimer(Some(hwnd), SHOW_TIMER);
            }
            show_chosen(hwnd, app);
            focus(hwnd, IDC_LIST);
        }
        IDM_SIGN_OUT => {
            if !app.signed_in {
                return refused(
                    hwnd,
                    app,
                    "You are not signed in to Suno, so there is nothing to sign out of.",
                );
            }
            // Asked first: signing out by accident means signing in again
            // in the browser (milestone 1 test, section 9).
            if !message::ask(
                hwnd,
                if crate::drafts::any() || crate::history::any() {
                    "Sign out of Suno? BlisStudio will forget your sign-in, and you will need to sign in again to use it. It will also forget your prompt history, and the drafts of what you typed and have not sent."
                } else {
                    "Sign out of Suno? BlisStudio will forget your sign-in, and you will need to sign in again to use it."
                },
                "Sign &out",
                "&Stay signed in",
                false,
            ) {
                return say(hwnd, "Still signed in.");
            }
            set_text(hwnd, IDC_STATUS, "Signing out of Suno.");
            send(app, Command::SignOut);
        }
        IDM_EXIT => unsafe {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        },
        IDM_FOLDER => open_folder(hwnd, app),
        IDM_WEB_PLAY => {
            app.cfg.play_through_website = !app.cfg.play_through_website;
            // Remembered, so that signing in again leaves it off.
            app.cfg.streaming_declined = !app.cfg.play_through_website;
            if save(hwnd, app) {
                play(app, Sound::Done);
                if !app.cfg.play_through_website {
                    say(
                        hwnd,
                        "Songs not downloaded open on suno.com in your browser again.",
                    );
                } else if app.web_signed_in {
                    crate::web::warm(hwnd);
                    say(
                        hwnd,
                        "Every song now plays in BlisStudio. Those not downloaded stream using the internal browser.",
                    );
                } else if let Err(why) = crate::web::check(hwnd) {
                    refused(hwnd, app, &why);
                } else {
                    set_text(
                        hwnd,
                        IDC_STATUS,
                        "Checking that the internal browser is signed in to suno.com.",
                    );
                }
                fill_list(hwnd, app, false);
            }
        }
        IDM_PLAY => play_chosen(hwnd, app),
        IDM_PROJECTS => projects::refresh(hwnd, app),
        IDM_STUDIO_OPEN => {
            let Some(song) = chosen(hwnd, app) else {
                return no_song(hwnd, app);
            };
            let title = suno::title_of(song);
            let task = Task::OpenStudio {
                id: song.id.clone(),
                title,
            };
            act(
                hwnd,
                app,
                task,
                "Opening the full mix in Studio and checking Advanced Split.",
                Group::default(),
            );
        }
        IDM_STUDIO => {
            let Some(song) = chosen(hwnd, app) else {
                return no_song(hwnd, app);
            };
            let name = suno::title_of(song);
            let group = Group {
                name: name.clone(),
                ..Default::default()
            };
            act(
                hwnd,
                app,
                Task::Studio {
                    title: name,
                    export: None,
                },
                "Looking for the selected song in Suno Studio.",
                group,
            );
        }
        IDM_OPEN_PAGE => {
            let Some(song) = chosen(hwnd, app).cloned() else {
                return no_song(hwnd, app);
            };
            open_page(hwnd, app, &song, false);
        }
        IDM_COPY_LINK => {
            let Some(song) = chosen(hwnd, app).cloned() else {
                return no_song(hwnd, app);
            };
            if copy(hwnd, &page_of(&song)) {
                play(app, Sound::Done);
                say(
                    hwnd,
                    &format!("Copied the link to {}.", suno::title_of(&song)),
                );
            } else {
                refused(
                    hwnd,
                    app,
                    "Windows would not let BlisStudio use the clipboard. Try again.",
                );
            }
        }
        IDM_DOWNLOAD => {
            let all = chosen_all(hwnd, app);
            if all.is_empty() {
                return no_song(hwnd, app);
            }
            if !needs_sign_in(hwnd, app) {
                let names = song_names(&app.songs);
                if all.len() > 1 {
                    say(
                        hwnd,
                        &format!(
                            "Downloading {} songs, one after another. If any need a download credit, you are asked once, at the end.",
                            all.len()
                        ),
                    );
                }
                let songs: Vec<(Song, String)> = all
                    .into_iter()
                    .filter(|&i| !not_a_song(&app.songs[i]) && !others(&app.songs[i]))
                    .map(|i| (app.songs[i].clone(), names[i].clone()))
                    .collect();
                download(hwnd, app, songs);
            }
        }
        IDM_DETAILS => {
            let Some(song) = chosen(hwnd, app).cloned() else {
                return no_song(hwnd, app);
            };
            // Someone else's: Suno lets apps read only the user's own, so
            // what suno.com's page said is shown.
            if others(&song) {
                return message::details(hwnd, &song.details());
            }
            if !needs_sign_in(hwnd, app) {
                set_text(
                    hwnd,
                    IDC_STATUS,
                    &format!("Fetching the details of {}.", suno::title_of(&song)),
                );
                send(app, Command::Details { id: song.id });
            }
        }
        IDM_LIKE => {
            let Some(song) = chosen(hwnd, app).cloned() else {
                return no_song(hwnd, app);
            };
            if !needs_sign_in(hwnd, app) {
                send(
                    app,
                    Command::Like {
                        title: suno::title_of(&song),
                        id: song.id,
                        on: !song.liked,
                    },
                );
            }
        }
        IDM_CREDITS => {
            if !needs_sign_in(hwnd, app) {
                set_text(hwnd, IDC_STATUS, "Asking Suno for your credits.");
                send(app, Command::Account { asked: true });
            }
        }
        IDM_MORE_CREDITS => {
            if !needs_sign_in(hwnd, app) {
                send(app, Command::MoreCredits);
            }
        }
        IDM_FIND => find(hwnd, app),
        IDM_DOING => {
            let mut all = crate::worker::doing();
            if let Some((task, g)) = &app.acting {
                all.push(if task.reads() {
                    "Reading a page of suno.com".to_string()
                } else {
                    format!("Changing {} on suno.com", g.name)
                });
            }
            match app.queue.len() {
                0 => {}
                1 => all.push("One change on suno.com waiting its turn".into()),
                n => all.push(format!("{n} changes on suno.com waiting their turn")),
            }
            if app.fetching {
                all.push(format!("Fetching {} from Suno", app.view.name()));
            }
            say(hwnd, &going_on(all));
        }
        IDM_OPTIONS => options(hwnd, app),
        IDM_REFRESH => {
            if needs_sign_in(hwnd, app) {
                return;
            }
            if app.fetching {
                return say(
                    hwnd,
                    "Already fetching from Suno. It will be said when the list has arrived.",
                );
            }
            if let View::Web(path, _) = &app.view {
                let base = web_base(path).to_string();
                app.web_cache.remove(&base);
            }
            show_view(hwnd, app, app.view.clone(), true);
            send(app, Command::Groups);
        }
        IDM_SOUNDS => {
            app.cfg.sounds = !app.cfg.sounds;
            if save(hwnd, app) {
                play(app, Sound::Done);
                say(
                    hwnd,
                    if app.cfg.sounds {
                        "Earcons on."
                    } else {
                        "Earcons off."
                    },
                );
            }
        }
        IDM_VOLUME_QUIET | IDM_VOLUME_NORMAL | IDM_VOLUME_LOUD => {
            let (v, name) = config::VOLUMES[(id - IDM_VOLUME_QUIET) as usize];
            app.cfg.sound_volume = v;
            if save(hwnd, app) {
                // Heard at the new volume, which is the point.
                sound::play(Sound::Done, v);
                let off = if app.cfg.sounds {
                    ""
                } else {
                    " Earcons are off, so you will not hear them until you turn them on."
                };
                say(
                    hwnd,
                    &format!("Earcon volume {}.{off}", name.to_lowercase()),
                );
            }
        }
        IDM_CREATE => create_song(hwnd, app),
        IDM_PLAY_NEW => {
            app.cfg.play_new_songs = !app.cfg.play_new_songs;
            if save(hwnd, app) {
                play(app, Sound::Done);
                say(
                    hwnd,
                    if app.cfg.play_new_songs {
                        "New songs start playing as soon as they are ready."
                    } else {
                        "New songs are announced when they are ready, but do not start playing."
                    },
                );
            }
        }
        IDM_PLAY_NEXT => {
            app.cfg.play_next = !app.cfg.play_next;
            if save(hwnd, app) {
                play(app, Sound::Done);
                say(
                    hwnd,
                    if app.cfg.play_next {
                        "Continuous playback on: at the end of a song, the next one that can be played here starts."
                    } else {
                        "Continuous playback off: at the end of a song, playing stops."
                    },
                );
            }
        }
        IDM_SONG_PUBLIC => publish_song(hwnd, app),
        IDM_TRASH_SONG => trash_song(hwnd, app),
        IDM_RESTORE => restore(hwnd, app),
        IDM_PURGE => purge(hwnd, app),
        IDM_COVER => remix(hwnd, app, crate::remix::Kind::Cover),
        IDM_EXTEND => remix(hwnd, app, crate::remix::Kind::Extend),
        IDM_MASHUP => remix(hwnd, app, crate::remix::Kind::Mashup),
        IDM_WORDS => remix(hwnd, app, crate::remix::Kind::Words),
        IDM_WHOLE => whole_song(hwnd, app),
        IDM_TOGGLE_CHOSEN => toggle_chosen(hwnd, app),
        IDM_CHOOSE_ALL => choose_all(hwnd),
        IDM_CARET_UP if mixed(app) => jump_kind(hwnd, app, false),
        IDM_CARET_DOWN if mixed(app) => jump_kind(hwnd, app, true),
        IDM_CARET_UP => move_caret(hwnd, app, false),
        IDM_CARET_DOWN => move_caret(hwnd, app, true),
        IDM_UPLOAD => upload(hwnd, app),
        IDM_SOUND => effect(hwnd, app),
        IDM_STEMS => stems(hwnd, app),
        IDM_MIDI => midi(hwnd, app),
        IDM_FROM_MIDI => from_midi(hwnd, app),
        IDM_ANALYSIS => about_music(hwnd, app),
        IDM_ASK => ask_about(hwnd, app),
        IDM_STEM_FILES => stem_files(hwnd, app),
        IDM_CREATOR => creator_songs(hwnd, app),
        IDM_BACK => go_back(hwnd, app, false),
        IDM_FOLLOW => follow(hwnd, app, true),
        IDM_UNFOLLOW => follow(hwnd, app, false),
        IDM_MORE => more_songs(hwnd, app),
        IDM_COMMENTS => comments(hwnd, app),
        IDM_NOTIFICATIONS => notifications(hwnd, app),
        IDM_EDIT_SONG => edit_song(hwnd, app),
        IDM_REUSE => reuse(hwnd, app),
        IDM_VOICES => {
            if !needs_sign_in(hwnd, app) {
                set_text(hwnd, IDC_STATUS, "Asking Suno for your voices.");
                send(app, Command::VoiceList);
            }
        }
        IDM_MAKE_VOICE => {
            if !needs_sign_in(hwnd, app) {
                set_text(hwnd, IDC_STATUS, "Asking Suno for its voice page.");
                send(app, Command::VoicePage);
            }
        }
        IDM_NEWER => {
            say(hwnd, "Looking on GitHub for a newer version.");
            send(
                app,
                Command::Newer {
                    asked: true,
                    betas: app.cfg.betas,
                },
            );
        }
        IDM_REPORT => report(hwnd, app),
        IDM_WRITE_COMMENT => write_comment(hwnd, app),
        IDM_FIND_ALL => find_all(hwnd, app),
        IDM_SPEECH => speech(hwnd, app),
        IDM_DELETE_KEY => match app.view {
            View::Playlist(..) => command(hwnd, app, IDM_REMOVE),
            View::Trash => purge(hwnd, app),
            _ => trash_song(hwnd, app),
        },
        IDM_RENAME_GROUP => rename_group(hwnd, app),
        IDM_DELETE_GROUP => match closable(hwnd, app) {
            Some(v) => close_list(hwnd, app, v),
            None => delete_group(hwnd, app),
        },
        IDM_PUBLIC => publish_group(hwnd, app),
        IDM_HELP => help(hwnd),
        IDM_ABOUT => message::about(hwnd, &ABOUT.replace("{VERSION}", env!("CARGO_PKG_VERSION"))),
        IDM_NEW_PLAYLIST | IDM_NEW_WORKSPACE => {
            // Taken before asking for the name: the list may change meanwhile.
            let songs = chosen_songs(hwnd, app);
            if songs.is_empty() {
                return no_song(hwnd, app);
            }
            let playlist = id == IDM_NEW_PLAYLIST;
            let (title, label) = if playlist {
                ("New playlist - BlisStudio", "&Name of the new playlist:")
            } else {
                ("New workspace - BlisStudio", "&Name of the new workspace:")
            };
            let Some(name) = crate::namebox::ask(hwnd, title, label, "", check_group_name) else {
                return say(
                    hwnd,
                    if playlist {
                        "No playlist made."
                    } else {
                        "No workspace made."
                    },
                );
            };
            let name = name.trim().to_string();
            change_these(
                hwnd,
                app,
                if playlist {
                    Change::NewPlaylist(name)
                } else {
                    Change::NewWorkspace(name)
                },
                songs,
            );
        }
        IDM_REMOVE => match app.view.clone() {
            View::Playlist(id, name) => change(
                hwnd,
                app,
                Change::RemoveFromPlaylist(Group {
                    id,
                    name,
                    ..Group::default()
                }),
            ),
            _ => refused(
                hwnd,
                app,
                "This list is not a playlist, so there is nothing to remove the song from. Choose a playlist in the Show tree first.",
            ),
        },
        IDM_OUT_OF_WORKSPACE => match app.view.clone() {
            View::Workspace(id, name) => change(
                hwnd,
                app,
                Change::OutOfWorkspace(Group {
                    id,
                    name,
                    ..Group::default()
                }),
            ),
            _ => refused(
                hwnd,
                app,
                "This list is not a workspace. Choose a workspace in the Show tree first, or use Move to workspace.",
            ),
        },
        id if (IDM_PLAYLISTS..IDM_PLAYLISTS + MOST_IN_MENU).contains(&id) => {
            if let Some(g) = app
                .menu_playlists
                .get((id - IDM_PLAYLISTS) as usize)
                .cloned()
            {
                change(hwnd, app, Change::AddToPlaylist(g));
            }
        }
        id if (IDM_WORKSPACES..IDM_WORKSPACES + MOST_IN_MENU).contains(&id) => {
            if let Some(g) = app
                .menu_workspaces
                .get((id - IDM_WORKSPACES) as usize)
                .cloned()
            {
                change(hwnd, app, Change::MoveToWorkspace(g));
            }
        }
        _ => {}
    }
}

/// Streaming was turned on, and the internal browser checked: signed in to
/// suno.com, or else Suno's sign-in, in that browser, is offered, which
/// signs in both (milestone 2c test: one sign-in for everything).
fn streaming_checked(hwnd: HWND, app: &mut App, yes: bool) {
    app.web_signed_in = yes;
    if !app.cfg.play_through_website {
        return;
    }
    if yes {
        crate::web::warm(hwnd);
        return say(
            hwnd,
            "Every song now plays in BlisStudio. Those not downloaded stream using the internal browser.",
        );
    }
    if message::ask(
        hwnd,
        "Every song now plays in BlisStudio. Those not downloaded stream from suno.com, using the internal browser, which needs you to sign in to Suno in it once. Sign in now?",
        "&Sign in",
        "&Not now",
        true,
    ) {
        start_sign_in(app, false);
    } else {
        say(
            hwnd,
            "Not signed in for streaming yet. File, Sign in to Suno, does it when you are ready.",
        );
    }
}

/// Suno's own sign-in page, for BlisStudio's connection to Suno, in the
/// browser inside BlisStudio, so that suno.com is signed in for streaming
/// at the same time. In the user's own browser if that browser cannot start.
fn suno_sign_in_page(hwnd: HWND, app: &App, url: &str) {
    if app.signing_in.is_none() {
        return;
    }
    if !app.own_browser && crate::web::sign_in_suno(hwnd, url).is_ok() {
        set_text(
            hwnd,
            IDC_STATUS,
            "Suno's sign-in page is open in BlisStudio's own window. It goes away by itself once you are in; Alt+F4 cancels.",
        );
    } else if crate::auth::open_in_browser(url).is_ok() {
        say(
            hwnd,
            "Suno's sign-in page is open in your web browser. Sign in there, then come back to BlisStudio. Escape here cancels.",
        );
    } else {
        refused(hwnd, app, "Windows could not open Suno's sign-in page.");
        if let Some(c) = &app.signing_in {
            c.cancel();
        }
    }
}

/// After Suno's own sign-in in the browser inside BlisStudio: whether
/// suno.com is signed in for streaming too. If so, streaming is turned on, as
/// one sign-in was meant to serve both. If not, nothing is said: streaming
/// keeps its own sign-in in the File menu.
fn signed_in_both(hwnd: HWND, app: &mut App, yes: bool) {
    app.web_signed_in = yes;
    unsafe {
        let _ = SetForegroundWindow(hwnd);
    }
    focus(hwnd, IDC_LIST);
    if !yes {
        return;
    }
    if app.cfg.streaming_declined {
        return;
    }
    if !app.cfg.play_through_website {
        app.cfg.play_through_website = true;
        if !save(hwnd, app) {
            return;
        }
    }
    crate::web::warm(hwnd);
    say(
        hwnd,
        "Signed in to suno.com for streaming too. Every song now plays in BlisStudio.",
    );
}

/// File, Open the download folder: File Explorer at the folder songs are
/// downloaded to, made first if nothing has been downloaded yet (milestone 2
/// test, section 6). From VidFetch's Open library in file explorer.
fn open_folder(hwnd: HWND, app: &App) {
    let folder = &app.cfg.download_folder;
    if let Err(e) = std::fs::create_dir_all(folder) {
        return refused(
            hwnd,
            app,
            &crate::error::disk("create the folder", folder, &e).to_string(),
        );
    }
    let r = unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &HSTRING::from(folder.as_os_str()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if r.0 as isize > 32 {
        say(
            hwnd,
            &format!("Opening {} in File Explorer.", folder.display()),
        );
    } else {
        refused(hwnd, app, "Windows could not open File Explorer.");
    }
}

/// Opens the song's page on suno.com. `why`: say that it opens there because
/// it cannot be played here.
fn open_page(hwnd: HWND, app: &App, song: &Song, why: bool) {
    let title = suno::title_of(song);
    if browse(&page_of(song)) {
        let said = if why {
            format!("{title} has not been downloaded, so it opens on suno.com.")
        } else {
            format!("Opening {title} on suno.com.")
        };
        say(hwnd, &said);
    } else {
        refused(hwnd, app, "Windows could not open your browser.");
    }
}

/// Ctrl+F: songs whose title or style holds the words typed.
fn find(hwnd: HWND, app: &mut App) {
    if needs_sign_in(hwnd, app) {
        return;
    }
    fn check(words: &str) -> Option<String> {
        match words.chars().count() {
            0 => Some(
                "Type some words to find, such as part of a title or a style, then press Enter."
                    .into(),
            ),
            n if n > 200 => Some(format!(
                "That is {n} characters; Suno finds with up to 200. Make it shorter, then press Enter."
            )),
            _ => None,
        }
    }
    let Some(words) = crate::namebox::ask(
        hwnd,
        "Find songs - BlisStudio",
        "&Words in the title or style:",
        &app.last_find.clone(),
        check,
    ) else {
        return say(hwnd, "Not searched.");
    };
    app.last_find = words.clone();
    // Escape or Backspace goes back to the list this was asked from, and
    // the search then leaves the Show tree (log entry 27, Q6). One search
    // after another takes its place.
    if !matches!(app.view, View::Search(_)) {
        leave_trail(hwnd, app);
    }
    show_view(hwnd, app, View::Search(words), true);
    focus(hwnd, IDC_LIST);
}

/// `own`: on Suno's page in the user's own web browser, where they may be
/// signed in already, as with Google (a user's request, December 2026).
fn sign_in(hwnd: HWND, app: &mut App, own: bool) {
    if app.signing_in.is_some() {
        return say(
            hwnd,
            "Already signing in. Finish on Suno's sign-in page, or press Escape here to cancel.",
        );
    }
    if app.signed_in {
        let who = app
            .me
            .as_ref()
            .map(|m| format!(" as {}", m.handle))
            .unwrap_or_default();
        if !message::ask(
            hwnd,
            &format!(
                "You are already signed in to Suno{who}. Sign in again, perhaps with another account?"
            ),
            "&Sign in again",
            "&Stay signed in",
            false,
        ) {
            return say(hwnd, "Still signed in.");
        }
    }
    if own
        && !message::ask(
            hwnd,
            "Sign in to Suno, in the same menu, is the best choice for nearly everyone: one sign-in, and everything works. This one is for when you need to use your own web browser.\r\n\r\nIt gives BlisStudio your songs, playlists and credits, and lets you create and download.\r\n\r\nThese will not work, as they need BlisStudio's internal browser signed in, and your own browser cannot share its sign-in: streaming songs you have not downloaded, Discover, comments, notifications, the trash, and renaming or deleting playlists. You can choose Sign in to Suno at any time to have them too.",
            "&Open my web browser",
            "&Cancel",
            false,
        )
    {
        return say(hwnd, "Not signing in.");
    }
    start_sign_in(app, own);
}

/// Suno's sign-in, without asking first.
fn start_sign_in(app: &mut App, own: bool) {
    if app.signing_in.is_some() {
        return;
    }
    app.own_browser = own;
    let cancel = Cancel::new();
    app.signing_in = Some(cancel.clone());
    // The list shown stays as it is until the sign-in succeeds: it may be
    // cancelled. The number is one no list asked for meanwhile can reach.
    app.sign_in_list = app.list + 1000;
    send_cancellable(
        app,
        Command::SignIn {
            list: app.sign_in_list,
        },
        cancel,
    );
}

/// True, after saying so, when there is no sign-in to use.
fn needs_sign_in(hwnd: HWND, app: &App) -> bool {
    if app.signed_in {
        return false;
    }
    refused(
        hwnd,
        app,
        "You are not signed in to Suno. Choose Sign in from the File menu.",
    );
    true
}

fn no_song(hwnd: HWND, app: &App) {
    let why = if app.songs.is_empty() {
        "There are no songs in the list."
    } else {
        "No song is chosen. Choose one in the list first."
    };
    refused(hwnd, app, why);
}

fn escape(hwnd: HWND, app: &mut App) {
    if let Some(c) = app.signing_in.take() {
        c.cancel();
        set_text(hwnd, IDC_STATUS, "Cancelling sign-in.");
        return;
    }
    // In the tree too: a search is shown there while it lasts.
    let at = unsafe { GetFocus() };
    if at == list(hwnd) || at == tree(hwnd) {
        go_back(hwnd, app, true);
    }
}

/// What is going on, in one sentence each (log entry 27, item 31).
pub fn going_on(all: Vec<String>) -> String {
    if all.is_empty() {
        return "Nothing is going on. Everything you asked for is done.".into();
    }
    all.iter()
        .map(|w| format!("{w}. "))
        .collect::<String>()
        .trim_end()
        .to_string()
}

/// Options, All options.
fn options(hwnd: HWND, app: &mut App) {
    let Some(new) = crate::options::ask(hwnd, &app.cfg) else {
        return say(hwnd, "Options left as they were.");
    };
    if new == app.cfg {
        return say(hwnd, "Options left as they were.");
    }
    let stream = new.play_through_website != app.cfg.play_through_website;
    let folder = new.download_folder != app.cfg.download_folder;
    app.cfg = Config {
        play_through_website: app.cfg.play_through_website,
        ..new
    };
    if !save(hwnd, app) {
        return;
    }
    // The menu's own way of turning it on or off, which signs in if need
    // be, and says so.
    if stream {
        return command(hwnd, app, IDM_WEB_PLAY);
    }
    play(app, Sound::Done);
    say(
        hwnd,
        &if folder {
            format!(
                "Options saved. Songs are downloaded to {} from now on. Those already downloaded stay where they are.",
                app.cfg.download_folder.display()
            )
        } else {
            "Options saved.".to_string()
        },
    );
}

fn save(hwnd: HWND, app: &App) -> bool {
    SOUNDS.with(|s| s.set((app.cfg.sounds, app.cfg.sound_volume)));
    listen::play_next(app.cfg.play_next);
    listen::lower_to(app.cfg.duck.then_some(app.cfg.duck_level));
    match app.cfg.save() {
        Ok(()) => true,
        Err(e) => {
            let e = crate::error::disk("save your settings in", &config::config_path(), &e);
            message::problem(hwnd, &e.to_string());
            false
        }
    }
}

fn play(app: &App, s: Sound) {
    if app.cfg.sounds {
        sound::play(s, app.cfg.sound_volume);
    }
}

/// Something could not be done: the Refused sound, then why.
fn refused(hwnd: HWND, app: &App, why: &str) {
    play(app, Sound::Refused);
    say(hwnd, why);
}

/// Say it in the Status box and out loud, for things that happen without
/// focus moving: a choice from a menu, a list arriving.
pub fn say(hwnd: HWND, text: &str) {
    note(hwnd, text);
    crate::announce::say(listen::window().unwrap_or(hwnd), text);
}

/// In the Status box only, said by nothing.
pub fn note(hwnd: HWND, text: &str) {
    set_text(hwnd, IDC_STATUS, text);
}

const HELP: &str = include_str!("help.html");

/// F1, or the guide in the Help menu: the help page in the default browser,
/// where a screen reader can move from heading to heading.
fn help(hwnd: HWND) {
    let dir = config::roaming_dir();
    let path = dir.join("help.html");
    let written = std::fs::create_dir_all(&dir).and_then(|_| {
        std::fs::write(
            &path,
            HELP.replace("{{VERSION}}", env!("CARGO_PKG_VERSION")),
        )
    });
    if written.is_err() {
        message::problem(
            hwnd,
            "The guide could not be written to BlisStudio's settings folder, so it cannot be opened.",
        );
        return;
    }
    // A file:/// address goes to the default browser; a bare path can bring
    // up an "Open with" chooser instead, which ShellExecute calls success.
    if !browse(&file_url(&path)) {
        message::problem(
            hwnd,
            &format!(
                "Windows could not open the guide in a browser. It is saved at {}; you can open it from File Explorer.",
                path.display()
            ),
        );
    }
}

/// `C:\Users\Ann Lee\help.html` as `file:///C:/Users/Ann%20Lee/help.html`.
fn file_url(path: &Path) -> String {
    let mut url = String::from("file:///");
    for b in path.to_string_lossy().replace('\\', "/").bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b':' | b'.' | b'-' | b'_' | b'~' => {
                url.push(b as char)
            }
            _ => url += &format!("%{b:02X}"),
        }
    }
    url
}

/// Where reports go by email: given by the user for this (log entry 35, Q1).
const REPORT_EMAIL: &str = "laurentd@gmail.com";

/// What a report starts with: headings to write under, and the versions.
/// Nothing else goes in, as reports on GitHub are public.
fn report_body(windows: &str) -> String {
    format!(
        "What I was doing, step by step:\n\n\n\
         What happened:\n\n\n\
         What I expected:\n\n\n\
         My screen reader, if I use one:\n\n\n\
         BlisStudio {}, Windows {windows}\n",
        env!("CARGO_PKG_VERSION")
    )
}

/// The page for a new report on GitHub.
fn report_page(windows: &str) -> String {
    url::Url::parse_with_params(
        "https://github.com/ldefontenay/blisstudio/issues/new",
        [("body", report_body(windows))],
    )
    .map(String::from)
    .unwrap_or_default()
}

const REPORT_SUBJECT: &str = "BlisStudio: a problem or an idea";

/// A new email, for the email program. Spaces go as %20: a plus sign, as in
/// a web address, would be shown as one.
fn report_mailto(windows: &str) -> String {
    format!(
        "mailto:{REPORT_EMAIL}?subject={}&body={}",
        percent(REPORT_SUBJECT),
        percent(&report_body(windows).replace('\n', "\r\n"))
    )
}

/// The same, to paste into an email on a website: the address first.
fn report_copy(windows: &str) -> String {
    format!(
        "To: {REPORT_EMAIL}\nSubject: {REPORT_SUBJECT}\n\n{}",
        report_body(windows)
    )
    .replace('\n', "\r\n")
}

/// Windows' build number, such as "build 26200": 10 and 11 both call
/// themselves 10 in the same place.
fn windows_build() -> String {
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    let mut buf = [0u16; 32];
    let mut len = std::mem::size_of_val(&buf) as u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            windows::core::w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"),
            windows::core::w!("CurrentBuild"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut len),
        )
    };
    if read.is_err() {
        return "version not known".into();
    }
    let n = (len as usize / 2).saturating_sub(1).min(buf.len());
    format!("build {}", String::from_utf16_lossy(&buf[..n]))
}

/// Help, Report a problem.
fn report(hwnd: HWND, app: &App) {
    use message::ReportBy;
    let windows = windows_build();
    let text = format!(
        "Tell the person who makes BlisStudio about a problem, or an idea. There are three ways:\n\nWrite an email opens a new email in your email program, with the address and some headings to write under. Your email address is seen only by the person who makes BlisStudio, who can write back to you.\n\nCopy for an email is for when you read your email on a website. It copies the address, {REPORT_EMAIL}, and the headings, for you to paste into a new email there.\n\nUse GitHub opens a page in your web browser. It needs a GitHub account, which is free, and anyone can read what you write.\n\nBlisStudio fills in only its own version, {}, and your version of Windows, {windows}. Nothing is sent until you send it.",
        env!("CARGO_PKG_VERSION")
    );
    let copied = |said: &str| {
        if copy(hwnd, &report_copy(&windows)) {
            say(hwnd, said);
        } else {
            refused(hwnd, app, "Windows would not copy it. Try again.");
        }
    };
    match message::report_how(hwnd, &text) {
        None => say(hwnd, "No report made."),
        Some(ReportBy::Email) if browse(&report_mailto(&windows)) => {
            say(hwnd, "A new email is opening in your email program.");
        }
        Some(ReportBy::Email) => copied(&format!(
            "Windows has no email program set up, so the address, {REPORT_EMAIL}, and the headings are copied instead. Paste them into a new email."
        )),
        Some(ReportBy::Copy) => copied(&format!(
            "Copied. Paste it into a new email to {REPORT_EMAIL}."
        )),
        Some(ReportBy::GitHub) if browse(&report_page(&windows)) => {
            say(hwnd, "The report page is open in your web browser.");
        }
        Some(ReportBy::GitHub) => {
            refused(hwnd, app, "Windows could not open your web browser.");
        }
    }
}

/// Opens a web address in the default browser. False if Windows could not.
/// From VidFetch's `downloads.rs`.
pub fn browse(url: &str) -> bool {
    let r = unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &HSTRING::from(url),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    r.0 as isize > 32
}

/// Puts `text` on the clipboard. False if Windows would not have it. From
/// VidFetch's `downloads.rs`.
pub fn copy(owner: HWND, text: &str) -> bool {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    let w = wide(text);
    unsafe {
        if OpenClipboard(Some(owner)).is_err() {
            return false;
        }
        let ok = (|| {
            EmptyClipboard().ok()?;
            let g: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2).ok()?;
            let p = GlobalLock(g) as *mut u16;
            if p.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
            let _ = GlobalUnlock(g);
            // CF_UNICODETEXT; the clipboard owns the memory from here.
            SetClipboardData(13, Some(HANDLE(g.0))).ok()?;
            Some(())
        })()
        .is_some();
        let _ = CloseClipboard();
        ok
    }
}

// ---------------------------------------------------------------- control helpers

pub fn set_text(hwnd: HWND, id: i32, text: &str) {
    let t = wide(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
    unsafe {
        let _ = SetDlgItemTextW(hwnd, id, PCWSTR(t.as_ptr()));
    }
    // Leave the caret where it is in the box being typed in.
    let typing = unsafe { GetDlgItem(Some(hwnd), id).is_ok_and(|c| GetFocus() == c) };
    if !typing {
        caret_to_start(hwnd, id);
    }
}

pub fn get_text(hwnd: HWND, id: i32) -> String {
    unsafe {
        let Ok(control) = GetDlgItem(Some(hwnd), id) else {
            return String::new();
        };
        let len = GetWindowTextLengthW(control).max(0) as usize;
        let mut buf = vec![0u16; len + 1];
        let n = GetWindowTextW(control, &mut buf) as usize;
        String::from_utf16_lossy(&buf[..n]).replace("\r\n", "\n")
    }
}

/// Put the caret at the start, so review with the arrow keys begins at the top.
pub fn caret_to_start(hwnd: HWND, id: i32) {
    unsafe {
        if let Ok(edit) = GetDlgItem(Some(hwnd), id) {
            SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(0)));
            SendMessageW(edit, EM_SCROLLCARET, None, None);
        }
    }
}

/// Move focus the way a dialog expects (WM_NEXTDLGCTL), so the dialog manager
/// also moves the default-button highlight. A bare SetFocus leaves it behind.
pub fn focus(hwnd: HWND, id: i32) {
    unsafe {
        if let Ok(control) = GetDlgItem(Some(hwnd), id) {
            SendMessageW(
                hwnd,
                WM_NEXTDLGCTL,
                Some(WPARAM(control.0 as usize)),
                Some(LPARAM(1)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_holds_the_versions_and_nothing_else() {
        let address = report_page("build 26200");
        let url = url::Url::parse(&address).unwrap();
        assert_eq!(url.host_str(), Some("github.com"));
        assert_eq!(url.path(), "/ldefontenay/blisstudio/issues/new");
        let pairs: Vec<_> = url.query_pairs().collect();
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].0, "body");
        let last = pairs[0].1.trim_end().lines().last().unwrap().to_string();
        let version = env!("CARGO_PKG_VERSION");
        assert_eq!(last, format!("BlisStudio {version}, Windows build 26200"));
        assert!(windows_build().starts_with("build "));
        // The email holds the same, spaces and lines as email programs want.
        let mail = report_mailto("build 26200");
        assert!(mail.starts_with("mailto:laurentd@gmail.com?subject=BlisStudio%3A%20a%20problem"));
        assert!(!mail.contains('+') && !mail.contains(' '));
        assert_eq!(mail.matches('&').count(), 1);
        let url = url::Url::parse(&mail).unwrap();
        let body = url.query_pairs().find(|p| p.0 == "body").unwrap().1;
        assert_eq!(body, report_body("build 26200").replace('\n', "\r\n"));
    }

    #[test]
    fn a_part_of_a_discover_list_is_the_same_list() {
        let web = |p: &str| View::Web(p.into(), "x".into());
        assert!(same_list(&web("/search?q=a#songs"), &web("/search?q=a")));
        assert!(!same_list(&web("/search?q=a"), &web("/search?q=b")));
        assert!(!same_list(&View::Mine, &View::Liked));
    }

    #[test]
    fn new_songs_go_above_those_shown() {
        let ids = |s: &str| s.chars().map(String::from).collect::<Vec<_>>();
        assert_eq!(added_above(&ids("abc"), &ids("xyabc")), Some(2));
        assert_eq!(added_above(&ids("abc"), &ids("abcd")), Some(0));
        assert_eq!(added_above(&ids(""), &ids("ab")), Some(0));
        // One gone, or in another order: the list is filled again.
        assert_eq!(added_above(&ids("abc"), &ids("ac")), None);
        assert_eq!(added_above(&ids("abc"), &ids("")), None);
    }

    #[test]
    fn a_branch_keeps_its_name_when_its_count_changes() {
        assert_eq!(
            branch_name("Playlists, 5"),
            branch_name("Playlists, none yet")
        );
        assert_eq!(branch_name("Discover"), "Discover");
    }

    #[test]
    fn reuse_starts_from_the_song() {
        let song = Song {
            title: "Rain".into(),
            lyrics: "[Verse]
la"
            .into(),
            style: "jazz".into(),
            model: "v6".into(),
            ..Song::default()
        };
        let last = crate::create::Request {
            weirdness: Some(40),
            ..Default::default()
        };
        let r = reuse_request(&song, &["v6".into(), "v6-mini".into()], &last);
        assert!(r.custom && !r.instrumental);
        // It has a draft of its own, apart from New song's.
        assert_ne!(r.draft_key(), last.draft_key());
        assert_eq!((r.title.as_str(), r.style.as_str()), ("Rain", "jazz"));
        assert_eq!(r.model.as_deref(), Some("v6"));
        assert_eq!(r.weirdness, Some(40));
        // A model no longer offered falls back to the plan's default; no
        // lyrics, an instrumental.
        let old = Song {
            model: "v3".into(),
            ..Song::default()
        };
        let r = reuse_request(&old, &["v6".into()], &last);
        assert_eq!(r.model, None);
        assert!(r.instrumental);
    }

    #[test]
    fn notifications_read_as_sentences() {
        let none = serde_json::json!({ "items": [], "lines": ["No notifications here yet"] });
        assert_eq!(
            notifications_text(&none),
            (0, "No notifications here yet.".into())
        );
        let some = serde_json::json!({ "items": [
            { "kind": "followed_you", "who": "Ana", "others": 3 },
            { "kind": "liked_your_content", "who": "Bo", "what": "Rain" },
        ], "lines": [] });
        let (n, text) = notifications_text(&some);
        assert_eq!(n, 2);
        assert!(text.contains("Ana and 2 others followed you."), "{text}");
        assert!(text.contains("Bo liked \"Rain\"."), "{text}");
    }

    #[test]
    fn comments_read_with_replies() {
        let found = serde_json::json!([{ "who": "Ana", "handle": "ana", "text": "Lovely", "likes": 2, "at": 65.0,
            "replies": [{ "who": "Bo", "handle": "bo", "text": "Yes", "likes": 0, "at": -1 }], "more_replies": 1 }]);
        let text = comments_text(&found, true);
        assert!(text.contains("suno.com has more"), "{text}");
        assert!(
            text.contains("Ana (@ana), at 1:05 in the song, 2 likes:\nLovely"),
            "{text}"
        );
        assert!(text.contains("Reply from Bo (@bo): Yes"), "{text}");
        assert!(text.contains("1 more reply"), "{text}");
    }

    #[test]
    fn searches_go_into_the_address_safely() {
        assert_eq!(percent("jazz piano"), "jazz%20piano");
        assert_eq!(percent("a&b/c?\"#"), "a%26b%2Fc%3F%22%23");
        assert_eq!(percent("café"), "caf%C3%A9");
    }

    fn block(rc: &str, start: &str) -> String {
        let b = &rc[rc.find(start).unwrap()..];
        b[..b.find("\nEND").unwrap()].to_string()
    }

    fn letter(line: &str) -> Option<char> {
        let q = line.split('"').nth(1)?;
        let at = q.find('&')?;
        q[at + 1..].chars().next().map(|c| c.to_ascii_lowercase())
    }

    /// Menu titles and control labels both answer Alt+letter in the main
    /// window, so no letter may be used twice.
    #[test]
    fn main_window_alt_letters_are_unique() {
        let rc = include_str!("../blisstudio.rc");
        let (main, bar) = (block(rc, "IDD_MAIN DIALOGEX"), block(rc, "IDR_MENU MENU"));
        let mut letters: Vec<char> = main
            .lines()
            .filter(|l| {
                let l = l.trim_start();
                l.starts_with("LTEXT")
                    || l.starts_with("DEFPUSHBUTTON")
                    || l.starts_with("PUSHBUTTON")
            })
            .filter_map(letter)
            .collect();
        // Top-level menus only: indented by exactly four spaces.
        letters.extend(
            bar.lines()
                .filter(|l| l.starts_with("    POPUP"))
                .filter_map(letter),
        );
        assert_eq!(letters.len(), 16, "{letters:?}");
        let mut sorted = letters.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), letters.len(), "{letters:?}");
        // The list's label, set at run time, keeps the template's letter.
        for v in [
            View::Mine,
            View::Playlist("p".into(), "Rock & Roll".into()),
            View::Search("rain".into()),
        ] {
            assert_eq!(
                letter(&format!("\"{}\"", list_label(&v))),
                Some('l'),
                "{v:?}"
            );
        }
    }

    /// Within each menu and submenu, every item's letter is unique.
    #[test]
    fn menu_letters_are_unique_within_each_menu() {
        let rc = include_str!("../blisstudio.rc");
        let bar = block(rc, "IDR_MENU MENU");
        // One list of letters for each depth of menu now open.
        let mut open: Vec<Vec<char>> = Vec::new();
        for line in bar.lines() {
            let depth = line.len() - line.trim_start().len();
            let t = line.trim_start();
            if t == "BEGIN" {
                open.push(Vec::new());
            } else if t == "END" {
                open.pop();
            } else if (t.starts_with("MENUITEM \"") || t.starts_with("POPUP")) && depth > 4 {
                let c = letter(t).unwrap_or_else(|| panic!("no letter: {line}"));
                let menu = open.last_mut().unwrap();
                assert!(!menu.contains(&c), "{c} twice: {line}");
                menu.push(c);
            }
        }
    }

    /// The Play and text windows' letters are unique too.
    #[test]
    fn other_windows_letters_are_unique() {
        let rc = include_str!("../blisstudio.rc");
        for start in [
            "IDD_PROJECTS DIALOGEX",
            "IDD_PLAY DIALOGEX",
            "IDD_MESSAGE DIALOGEX",
            "IDD_ASK DIALOGEX",
            "IDD_NAME DIALOGEX",
            "IDD_CREATE DIALOGEX",
            "IDD_REMIX DIALOGEX",
            "IDD_SOUND DIALOGEX",
            "IDD_SPEECH DIALOGEX",
            "IDD_EDIT_SONG DIALOGEX",
            "IDD_COMMENTS DIALOGEX",
        ] {
            let letters: Vec<char> = block(rc, start).lines().filter_map(letter).collect();
            let mut sorted = letters.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted.len(), letters.len(), "{start}: {letters:?}");
        }
    }

    /// The IDs in ui.rs, listen.rs and namebox.rs are the template's.
    #[test]
    fn ids_match_the_template() {
        let rc = include_str!("../blisstudio.rc");
        let id = |name: &str| -> i32 {
            let line = rc
                .lines()
                .find(|l| l.starts_with(&format!("#define {name} ")))
                .unwrap();
            line.split_whitespace().nth(2).unwrap().parse().unwrap()
        };
        assert_eq!(id("IDD_MAIN"), IDD_MAIN as i32);
        for (name, value) in [
            ("IDC_CLEAR", crate::drafts::IDC_CLEAR),
            ("IDC_LIST_LABEL", IDC_LIST_LABEL),
            ("IDC_STATUS", IDC_STATUS),
            ("IDC_LIST", IDC_LIST),
            ("IDC_PLAY", IDC_PLAY),
            ("IDC_REFRESH", IDC_REFRESH),
            ("IDC_SHOW", IDC_SHOW),
            ("IDC_DOWNLOAD", IDC_DOWNLOAD),
            ("IDM_SIGN_IN", IDM_SIGN_IN),
            ("IDM_SIGN_OUT", IDM_SIGN_OUT),
            ("IDM_SIGN_IN_OWN", IDM_SIGN_IN_OWN),
            ("IDM_EXIT", IDM_EXIT),
            ("IDM_FOLDER", IDM_FOLDER),
            ("IDM_WEB_PLAY", IDM_WEB_PLAY),
            ("IDM_PLAY", IDM_PLAY),
            ("IDM_OPEN_PAGE", IDM_OPEN_PAGE),
            ("IDM_PROJECTS", IDM_PROJECTS),
            ("IDM_STUDIO_OPEN", IDM_STUDIO_OPEN),
            ("IDM_STUDIO", IDM_STUDIO),
            ("IDM_COPY_LINK", IDM_COPY_LINK),
            ("IDM_DOWNLOAD", IDM_DOWNLOAD),
            ("IDM_DETAILS", IDM_DETAILS),
            ("IDM_LIKE", IDM_LIKE),
            ("IDM_CREATE", IDM_CREATE),
            ("IDM_PLAY_NEW", IDM_PLAY_NEW),
            ("IDM_RENAME_GROUP", IDM_RENAME_GROUP),
            ("IDM_DELETE_GROUP", IDM_DELETE_GROUP),
            ("IDM_PUBLIC", IDM_PUBLIC),
            ("IDM_SONG_PUBLIC", IDM_SONG_PUBLIC),
            ("IDM_TRASH_SONG", IDM_TRASH_SONG),
            ("IDM_RESTORE", IDM_RESTORE),
            ("IDM_PURGE", IDM_PURGE),
            ("IDM_COVER", IDM_COVER),
            ("IDM_EXTEND", IDM_EXTEND),
            ("IDM_MASHUP", IDM_MASHUP),
            ("IDM_WORDS", IDM_WORDS),
            ("IDM_WHOLE", IDM_WHOLE),
            ("IDM_UPLOAD", IDM_UPLOAD),
            ("IDM_SOUND", IDM_SOUND),
            ("IDM_STEMS", IDM_STEMS),
            ("IDM_MIDI", IDM_MIDI),
            ("IDM_FROM_MIDI", IDM_FROM_MIDI),
            ("IDM_ANALYSIS", IDM_ANALYSIS),
            ("IDM_ASK", IDM_ASK),
            ("IDM_STEM_FILES", IDM_STEM_FILES),
            ("IDM_CREATOR", IDM_CREATOR),
            ("IDM_FOLLOW", IDM_FOLLOW),
            ("IDM_FIND_ALL", IDM_FIND_ALL),
            ("IDM_NOTIFICATIONS", IDM_NOTIFICATIONS),
            ("IDM_NEWER", IDM_NEWER),
            ("IDM_REPORT", IDM_REPORT),
            ("IDM_EDIT_SONG", IDM_EDIT_SONG),
            ("IDM_REUSE", IDM_REUSE),
            ("IDM_MAKE_VOICE", IDM_MAKE_VOICE),
            ("IDM_VOICES", IDM_VOICES),
            ("IDM_SPEECH", IDM_SPEECH),
            ("IDM_NEW_PLAYLIST", IDM_NEW_PLAYLIST),
            ("IDM_REMOVE", IDM_REMOVE),
            ("IDM_NEW_WORKSPACE", IDM_NEW_WORKSPACE),
            ("IDM_OUT_OF_WORKSPACE", IDM_OUT_OF_WORKSPACE),
            ("IDM_CREDITS", IDM_CREDITS),
            ("IDM_MORE_CREDITS", IDM_MORE_CREDITS),
            ("IDM_REFRESH", IDM_REFRESH),
            ("IDM_FIND", IDM_FIND),
            ("IDM_SOUNDS", IDM_SOUNDS),
            ("IDM_VOLUME_QUIET", IDM_VOLUME_QUIET),
            ("IDM_VOLUME_NORMAL", IDM_VOLUME_NORMAL),
            ("IDM_VOLUME_LOUD", IDM_VOLUME_LOUD),
            ("IDM_PLAY_NEXT", IDM_PLAY_NEXT),
            ("IDM_HELP", IDM_HELP),
            ("IDM_ABOUT", IDM_ABOUT),
            ("IDM_SONG_WINDOW", IDM_SONG_WINDOW),
            ("IDM_SONG_PAUSE", IDM_SONG_PAUSE),
            ("IDM_SONG_STOP", IDM_SONG_STOP),
            ("IDM_SONG_WHAT", IDM_SONG_WHAT),
            ("IDM_SONG_NEXT", IDM_SONG_NEXT),
            ("IDM_SONG_PREVIOUS", IDM_SONG_PREVIOUS),
            ("IDM_SONG_QUIETER", IDM_SONG_QUIETER),
            ("IDM_SONG_LOUDER", IDM_SONG_LOUDER),
        ] {
            assert_eq!(id(name), value, "{name}");
        }
        for name in [
            "IDD_PLAY",
            "IDC_L_WHERE",
            "IDC_L_PLAY",
            "IDC_L_BACK",
            "IDC_L_FORWARD",
            "IDC_L_KEYS",
            "IDC_L_LEAVE",
        ] {
            let src = include_str!("listen.rs");
            assert!(src.contains(&format!("const {name}: ")), "{name}");
            let line = src
                .lines()
                .find(|l| l.starts_with(&format!("const {name}: ")))
                .unwrap();
            let value: i32 = line
                .rsplit(' ')
                .next()
                .unwrap()
                .trim_end_matches(';')
                .parse()
                .unwrap();
            assert_eq!(id(name), value, "{name}");
        }
        for name in ["IDD_NAME", "IDC_N_NAME", "IDC_N_LABEL"] {
            let src = include_str!("namebox.rs");
            let line = src
                .lines()
                .find(|l| l.starts_with(&format!("const {name}: ")))
                .unwrap();
            let value: i32 = line
                .rsplit(' ')
                .next()
                .unwrap()
                .trim_end_matches(';')
                .parse()
                .unwrap();
            assert_eq!(id(name), value, "{name}");
        }
    }

    #[test]
    fn help_addresses_are_percent_encoded() {
        assert_eq!(
            file_url(Path::new(r"C:\Users\Ann Lee\BlisStudio\help.html")),
            "file:///C:/Users/Ann%20Lee/BlisStudio/help.html"
        );
    }

    #[test]
    fn a_song_without_an_address_gets_one() {
        let s = Song {
            id: "abc".into(),
            ..Default::default()
        };
        assert_eq!(page_of(&s), "https://suno.com/song/abc");
    }

    #[test]
    fn lists_say_what_they_hold() {
        assert_eq!(list_said(&View::Mine, 221), "221 songs in your library.");
        assert_eq!(
            list_said(&View::Playlist("p".into(), "Calm".into()), 1),
            "Calm (playlist): 1 song."
        );
        assert_eq!(
            list_said(&View::Search("rain".into()), 0),
            "No songs found for rain."
        );
    }
}
