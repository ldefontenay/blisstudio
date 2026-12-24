//! The main window: a modeless dialog from the IDD_MAIN template, so every
//! control is a real Win32 control that a screen reader already knows.
//!
//! From VidFetch's `ui.rs` (same author, MIT): the message loop, the menu
//! shortcuts, greying menu items as a menu opens, the context menu, the
//! Show tree, the Status box, help, and the control helpers.

use std::collections::{HashSet, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex};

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
const IDM_EXIT: i32 = 2003;
const IDM_FOLDER: i32 = 2004;
const IDM_PLAY: i32 = 2010;
const IDM_OPEN_PAGE: i32 = 2011;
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
    (IDM_EXTEND, "E&xtend this song..."),
    (IDM_MASHUP, "&Mash up this song with another..."),
    (IDM_WORDS, "Edit this song with &words..."),
    (IDM_WHOLE, "Get the w&hole song, after extending"),
    (IDM_STEMS, "Get s&tems, the song's parts..."),
];
/// Delete on a song: out of the playlist shown, or else to the trash. Not
/// in any menu.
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
            } else if let Some(app) = unsafe { self::app(hwnd) } {
                unsafe {
                    let _ = KillTimer(Some(hwnd), SHOW_TIMER);
                }
                show_chosen(hwnd, app);
                focus(hwnd, IDC_LIST);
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
            unsafe {
                SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(id as usize)), None);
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
                if !songs.is_empty() && !listen::is_open() {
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

/// Development only, for checking the Play window with the accessibility
/// probe, which cannot press keys: `BLISSTUDIO_PROBE=play` plays the first
/// song that can be played, once, when the list and the downloads are known.
/// As VidFetch's VF_PROBE.
fn probe_play(hwnd: HWND, app: &mut App) {
    if crate::dev_var("BLISSTUDIO_PROBE").as_deref() != Ok("play") || app.downloaded.is_none() {
        return;
    }
    // SAFETY: removed from this process only, on the window's own thread.
    unsafe { std::env::remove_var("BLISSTUDIO_PROBE") };
    if let Some(i) = app.songs.iter().position(|s| playable(app, s)) {
        unsafe {
            select_only(list(hwnd), i);
            let _ = PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(IDM_PLAY as usize), LPARAM(0));
        }
    }
}

/// What a list holds, as said once it has all arrived.
fn list_said(view: &View, count: usize) -> String {
    let songs = match count {
        1 => "1 song".to_string(),
        n => format!("{n} songs"),
    };
    match (view, count) {
        (View::Mine, 0) => "Your library is empty. Press Ctrl+N to make your first song.".into(),
        (View::Mine, _) => format!("{songs} in your library."),
        (View::Liked, 0) => {
            "You have not liked any songs yet. Ctrl+L likes the chosen song.".into()
        }
        (View::Downloaded, 0) => {
            "None of your songs has been downloaded yet. Ctrl+D downloads the chosen song.".into()
        }
        (View::Search(q), 0) => format!("No songs found for {q}."),
        (View::Search(q), _) => format!("{songs} found for {q}."),
        (v, 0) => format!("{} has no songs.", v.name()),
        (v, _) => format!("{}: {songs}.", v.name()),
    }
}

/// The list's label: which list it is, always with L as its letter.
fn list_label(view: &View) -> String {
    let name = view.name().replace('&', "&&");
    match view {
        View::Mine | View::Liked | View::Downloaded => format!("&List, {name}, newest first:"),
        _ => format!("&List, {name}:"),
    }
}

/// One line of the Show tree: its words, its depth (0 or 1), and the list
/// it shows, as a place in `offered`, or None for a branch.
struct TreeLine {
    words: String,
    depth: u8,
    view: Option<usize>,
}

/// The Show tree's lines: the user's own lists, then a Playlists branch and
/// a Workspaces branch, then the songs last found (milestone 3 test: a tree,
/// so playlists and workspaces are each one step away, found by name).
fn tree_lines(app: &App) -> (Vec<TreeLine>, Vec<View>) {
    let mut offered = vec![View::Mine, View::Liked, View::Downloaded];
    let mut lines: Vec<TreeLine> = ["My songs", "Liked songs", "Downloaded songs"]
        .iter()
        .enumerate()
        .map(|(i, w)| TreeLine {
            words: w.to_string(),
            depth: 0,
            view: Some(i),
        })
        .collect();
    let count = |n: i64| {
        if n == 1 {
            "1 song".to_string()
        } else {
            format!("{n} songs")
        }
    };
    let branch = |what: &str, n: usize| match n {
        0 => format!("{what}, none yet"),
        _ => format!("{what}, {n}"),
    };
    // Discover: other people's music, read from suno.com's own pages
    // (log entry 17, Q3).
    lines.push(TreeLine {
        words: "Discover".into(),
        depth: 0,
        view: None,
    });
    let discover = [
        View::Web("/explore/feed/for-you".into(), "For you".into()),
        View::Web("/explore".into(), "Explore".into()),
        View::Web("following".into(), "Creators you follow".into()),
    ];
    for v in discover.into_iter().chain(app.discovered.iter().cloned()) {
        lines.push(TreeLine {
            words: v.name(),
            depth: 1,
            view: Some(offered.len()),
        });
        offered.push(v.clone());
        // Once read, a list of several kinds has a branch for each, so
        // that songs, creators and playlists are each one step away.
        if let View::Web(path, name) = &v
            && let Some(all) = app.web_cache.get(path)
        {
            let parts: Vec<(&str, &str, usize)> = WEB_PARTS
                .iter()
                .map(|&(part, words)| {
                    (part, words, all.iter().filter(|s| in_part(s, part)).count())
                })
                .filter(|p| p.2 > 0)
                .collect();
            if parts.len() > 1 {
                for (part, words, n) in parts {
                    lines.push(TreeLine {
                        words: format!("{words}, {n}"),
                        depth: 2,
                        view: Some(offered.len()),
                    });
                    offered.push(View::Web(
                        format!("{path}#{part}"),
                        format!("{name}, {}", words.to_lowercase()),
                    ));
                }
            }
        }
    }
    lines.push(TreeLine {
        words: branch("Playlists", app.playlists.len()),
        depth: 0,
        view: None,
    });
    for g in &app.playlists {
        lines.push(TreeLine {
            words: format!("{}, {}", g.name, count(g.count)),
            depth: 1,
            view: Some(offered.len()),
        });
        offered.push(View::Playlist(g.id.clone(), g.name.clone()));
    }
    lines.push(TreeLine {
        words: branch("Workspaces", app.workspaces.len()),
        depth: 0,
        view: None,
    });
    for g in &app.workspaces {
        lines.push(TreeLine {
            words: format!("{}, {}", g.name, count(g.count)),
            depth: 1,
            view: Some(offered.len()),
        });
        offered.push(View::Workspace(g.id.clone(), g.name.clone()));
    }
    lines.push(TreeLine {
        words: "Trash".into(),
        depth: 0,
        view: Some(offered.len()),
    });
    offered.push(View::Trash);
    if let View::Search(q) = &app.view {
        lines.push(TreeLine {
            words: format!("Songs found for {q}"),
            depth: 0,
            view: Some(offered.len()),
        });
        offered.push(app.view.clone());
    }
    (lines, offered)
}

fn tree(hwnd: HWND) -> HWND {
    unsafe { GetDlgItem(Some(hwnd), IDC_SHOW).unwrap_or_default() }
}

/// Fill the Show tree, if anything in it has changed, and choose the list
/// shown. A branch holding that list is opened.
fn fill_show(hwnd: HWND, app: &mut App) {
    let (lines, offered) = tree_lines(app);
    let words: Vec<String> = lines
        .iter()
        .map(|l| format!("{}{}", l.depth, l.words))
        .collect();
    let tv = tree(hwnd);
    let shown = offered.iter().position(|v| *v == app.view).unwrap_or(0);
    // Someone looking through the tree stays where they are when it is
    // brought up to date; it goes to the list shown when that has changed,
    // or when they are elsewhere (log entry 27, item 10).
    let changed = app.tree_view.as_ref() != Some(&app.view);
    let here = (!changed && unsafe { GetFocus() } == tv).then(|| selected_item(tv));
    let on = here
        .and_then(|h| item_view(tv, h))
        .and_then(|i| app.offered.get(i));
    let on_branch = here
        .filter(|&h| h.0 != 0 && item_view(tv, h).is_none())
        .map(|h| branch_name(&item_words(tv, h)).to_string());
    let at = on
        .and_then(|v| offered.iter().position(|o| same_place(o, v)))
        .unwrap_or(shown);
    let is_wanted = |l: &TreeLine| match &on_branch {
        Some(b) => l.view.is_none() && branch_name(&l.words) == b,
        None => l.view == Some(at),
    };
    let mut chosen = None;
    unsafe {
        if words != app.tree_lines {
            // Branches open now stay open.
            let open: Vec<String> = tree_items(tv)
                .into_iter()
                .filter(|&(h, _)| {
                    SendMessageW(
                        tv,
                        TVM_GETITEMSTATE,
                        Some(WPARAM(h.0 as usize)),
                        Some(LPARAM(TVIS_EXPANDED.0 as isize)),
                    )
                    .0 & TVIS_EXPANDED.0 as isize
                        != 0
                })
                .map(|(_, w)| branch_name(&w).to_string())
                .collect();
            SendMessageW(tv, TVM_DELETEITEM, None, Some(LPARAM(TVI_ROOT.0)));
            // The last item at each depth: the parent of the next one down.
            let mut parents = [TVI_ROOT; 3];
            for l in &lines {
                let mut t = wide(&l.words);
                let d = l.depth as usize;
                let insert = TVINSERTSTRUCTW {
                    hParent: if d == 0 { TVI_ROOT } else { parents[d - 1] },
                    hInsertAfter: TVI_LAST,
                    Anonymous: TVINSERTSTRUCTW_0 {
                        item: TVITEMW {
                            mask: TVIF_TEXT | TVIF_PARAM,
                            pszText: PWSTR(t.as_mut_ptr()),
                            lParam: LPARAM(l.view.map_or(-1, |v| v as isize)),
                            ..Default::default()
                        },
                    },
                };
                let h = HTREEITEM(
                    SendMessageW(
                        tv,
                        TVM_INSERTITEMW,
                        None,
                        Some(LPARAM(&insert as *const _ as isize)),
                    )
                    .0,
                );
                if d < parents.len() {
                    parents[d] = h;
                }
                if is_wanted(l) {
                    chosen = Some((h, parents[..d].to_vec()));
                }
            }
            for (h, w) in tree_items(tv) {
                if open.iter().any(|o| o == branch_name(&w)) {
                    SendMessageW(
                        tv,
                        TVM_EXPAND,
                        Some(WPARAM(TVE_EXPAND.0 as usize)),
                        Some(LPARAM(h.0)),
                    );
                }
            }
            // Development only: the tree's lines, for the probe to read.
            if crate::dev_var("BLISSTUDIO_PROBE").is_ok() {
                let _ = std::fs::write(
                    crate::config::local_dir().join("tree.txt"),
                    lines
                        .iter()
                        .map(|l| format!("{}{}", "  ".repeat(l.depth as usize), l.words))
                        .collect::<Vec<_>>()
                        .join(
                            "
",
                        ),
                );
            }
            app.tree_lines = words;
        } else if here.is_none() {
            chosen = tree_items(tv)
                .into_iter()
                .find(|&(h, _)| item_view(tv, h) == Some(at))
                .map(|(h, _)| (h, Vec::new()));
        }
        if let Some((h, above)) = chosen {
            for parent in above {
                SendMessageW(
                    tv,
                    TVM_EXPAND,
                    Some(WPARAM(TVE_EXPAND.0 as usize)),
                    Some(LPARAM(parent.0)),
                );
            }
            if selected_item(tv) != h {
                SendMessageW(
                    tv,
                    TVM_SELECTITEM,
                    Some(WPARAM(TVGN_CARET as usize)),
                    Some(LPARAM(h.0)),
                );
            }
        }
    }
    app.offered = offered;
    app.tree_view = Some(app.view.clone());
    set_text(hwnd, IDC_LIST_LABEL, &list_label(&app.view));
}

/// A tree line's name without the count after it, such as "Playlists" for
/// "Playlists, 5": the count changes, and it is still the same line.
fn branch_name(words: &str) -> &str {
    words.rsplit_once(", ").map_or(words, |(name, _)| name)
}

/// The same line of the tree, even if what it is called has changed.
fn same_place(a: &View, b: &View) -> bool {
    match (a, b) {
        (View::Playlist(a, _), View::Playlist(b, _)) => a == b,
        (View::Workspace(a, _), View::Workspace(b, _)) => a == b,
        (View::Web(a, _), View::Web(b, _)) => a == b,
        _ => a == b,
    }
}

/// Every item in the tree, with its words, top to bottom, branches open
/// or not.
fn tree_items(tv: HWND) -> Vec<(HTREEITEM, String)> {
    let mut out = Vec::new();
    unsafe {
        let next = |h: HTREEITEM, how: u32| {
            HTREEITEM(
                SendMessageW(
                    tv,
                    TVM_GETNEXTITEM,
                    Some(WPARAM(how as usize)),
                    Some(LPARAM(h.0)),
                )
                .0,
            )
        };
        // Depth first, as the tree reads top to bottom.
        let mut stack = vec![next(HTREEITEM::default(), TVGN_ROOT)];
        while let Some(h) = stack.pop() {
            if h.0 == 0 {
                continue;
            }
            out.push((h, item_words(tv, h)));
            stack.push(next(h, TVGN_NEXT));
            stack.push(next(h, TVGN_CHILD));
        }
    }
    out
}

fn item_words(tv: HWND, h: HTREEITEM) -> String {
    let mut buf = [0u16; 512];
    let mut item = TVITEMW {
        mask: TVIF_TEXT,
        hItem: h,
        pszText: PWSTR(buf.as_mut_ptr()),
        cchTextMax: buf.len() as i32,
        ..Default::default()
    };
    unsafe {
        SendMessageW(
            tv,
            TVM_GETITEMW,
            None,
            Some(LPARAM(&mut item as *mut _ as isize)),
        );
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..n])
}

/// The list an item shows, as a place in `offered`; None for a branch.
fn item_view(tv: HWND, h: HTREEITEM) -> Option<usize> {
    if h.0 == 0 {
        return None;
    }
    let mut item = TVITEMW {
        mask: TVIF_PARAM,
        hItem: h,
        ..Default::default()
    };
    unsafe {
        SendMessageW(
            tv,
            TVM_GETITEMW,
            None,
            Some(LPARAM(&mut item as *mut _ as isize)),
        );
    }
    usize::try_from(item.lParam.0).ok()
}

fn selected_item(tv: HWND) -> HTREEITEM {
    unsafe {
        HTREEITEM(SendMessageW(tv, TVM_GETNEXTITEM, Some(WPARAM(TVGN_CARET as usize)), None).0)
    }
}

/// The Show tree has stayed on a list: fetch it, unless it is the one shown.
/// A branch shows nothing by itself.
fn show_chosen(hwnd: HWND, app: &mut App) {
    let tv = tree(hwnd);
    let Some(view) = item_view(tv, selected_item(tv))
        .and_then(|i| app.offered.get(i))
        .cloned()
    else {
        return;
    };
    if view != app.view {
        // Chosen in the tree: a fresh start, with nothing to go back to. A
        // part of the list shown, such as a search's creators, is still
        // that list, so the way back stays (test-milestone-16, step 12).
        if !same_list(&view, &app.view) {
            app.back.clear();
        }
        show_view(hwnd, app, view, false);
    }
}

/// Backspace in the list, or Escape: back to the list this one was opened
/// from, on the row that was chosen there. With nothing to go back to,
/// Backspace goes up to the Show tree, on this list; Escape says nothing.
fn go_back(hwnd: HWND, app: &mut App, escape: bool) {
    let Some(Left { view, row, songs }) = app.back.pop() else {
        if !escape {
            say(hwnd, &format!("{}, in the Show tree.", app.view.name()));
            focus(hwnd, IDC_SHOW);
        }
        return;
    };
    // What was opened on the way is closed, and leaves the tree, as a folder
    // window's search does; chosen in the tree instead, it stays there.
    let left = app.view.clone();
    if !app.back.iter().any(|b| same_list(&b.view, &left)) && !same_list(&view, &left) {
        app.discovered.retain(|v| !same_list(v, &left));
    }
    if let Some(songs) = songs {
        return show_again(hwnd, app, view, row, songs);
    }
    show_view(hwnd, app, view, false);
    if row.is_empty() {
        return;
    }
    match app.songs.iter().position(|s| s.id == row) {
        // Shown at once, from what was kept.
        Some(at) if !app.fetching => select_only(list(hwnd), at),
        // On its way: chosen when it comes.
        _ => app.keep = Some(row),
    }
}

/// A list gone back to, as it was, on the same song: at once, with nothing
/// fetched. F5 fetches it again.
fn show_again(hwnd: HWND, app: &mut App, view: View, row: String, songs: Vec<Song>) {
    app.view = view;
    app.list += 1;
    app.fetching = false;
    app.songs = songs;
    app.keep = Some(row).filter(|r| !r.is_empty());
    app.keep_all.clear();
    fill_list(hwnd, app, true);
    app.keep = None;
    fill_show(hwnd, app);
    say(hwnd, &list_said(&app.view, app.songs.len()));
}

/// Lists to go back to that hold other songs now are fetched again then.
fn left_changed(app: &mut App, which: impl Fn(&View) -> bool) {
    for b in app.back.iter_mut().filter(|b| which(&b.view)) {
        b.songs = None;
    }
}

/// A song has changed, wherever it is kept to go back to.
fn change_left(app: &mut App, id: &str, change: impl Fn(&mut Song)) {
    for b in app.back.iter_mut() {
        for s in b.songs.iter_mut().flatten().filter(|s| s.id == id) {
            change(s);
        }
    }
}

/// The search, creator or playlist opened from Discover that is chosen in
/// the Show tree, or any part of it: these can be taken out of the tree.
fn closable(hwnd: HWND, app: &App) -> Option<View> {
    let tv = tree(hwnd);
    let v = item_view(tv, selected_item(tv)).and_then(|i| app.offered.get(i))?;
    match v {
        View::Search(_) => Some(v.clone()),
        _ => app.discovered.iter().find(|d| same_list(d, v)).cloned(),
    }
}

/// Delete in the Show tree, on a list opened from Discover or a search:
/// out of the tree. Nothing on suno.com changes, so nothing is asked. If it
/// is the list shown, the one before it is shown instead.
fn close_list(hwnd: HWND, app: &mut App, view: View) {
    let shown = same_list(&app.view, &view);
    app.discovered.retain(|v| !same_list(v, &view));
    app.back.retain(|b| !same_list(&b.view, &view));
    say(hwnd, &format!("{} is out of the tree.", view.name()));
    if shown {
        let Left {
            view: before,
            row,
            songs,
        } = app.back.pop().unwrap_or(Left {
            view: View::Mine,
            row: String::new(),
            songs: None,
        });
        if let Some(songs) = songs {
            return show_again(hwnd, app, before, row, songs);
        }
        if !app.signed_in && !matches!(before, View::Web(..)) {
            // Nothing can be fetched: My songs, empty, as before signing in.
            app.view = View::Mine;
            app.list += 1;
            app.fetching = false;
            app.songs.clear();
            fill_list(hwnd, app, true);
            fill_show(hwnd, app);
            return;
        }
        show_view(hwnd, app, before, false);
        if row.is_empty() {
            return;
        }
        match app.songs.iter().position(|s| s.id == row) {
            Some(at) if !app.fetching => select_only(list(hwnd), at),
            _ => app.keep = Some(row),
        }
    } else {
        fill_show(hwnd, app);
    }
}

/// Whether two views are of one list: a part of a Discover list, such as
/// its creators, belongs to it.
fn same_list(a: &View, b: &View) -> bool {
    match (a, b) {
        (View::Web(a, _), View::Web(b, _)) => web_base(a) == web_base(b),
        _ => a == b,
    }
}

/// Fetch and show the songs in `view`.
fn show_view(hwnd: HWND, app: &mut App, view: View, asked: bool) {
    // Discover is read in the internal browser, which has a sign-in of
    // its own, and says if it is not signed in.
    if !matches!(view, View::Web(..)) && needs_sign_in(hwnd, app) {
        return;
    }
    let changed = view != app.view;
    app.view = view.clone();
    app.list += 1;
    app.fetching = true;
    if changed {
        app.keep = None;
        app.keep_all.clear();
        app.songs.clear();
        fill_list(hwnd, app, true);
        fill_show(hwnd, app);
    }
    set_text(
        hwnd,
        IDC_STATUS,
        &format!("Fetching {} from Suno.", view.name().to_lowercase_first()),
    );
    // Discover: read from suno.com's own pages, as Suno gives apps no way
    // to list other people's music. A list already read is shown again at
    // once; F5 reads it afresh.
    if let View::Web(path, name) = &view {
        let base = web_base(path).to_string();
        let name = web_name(&app.offered, &base).unwrap_or_else(|| name.clone());
        if app.web_cache.contains_key(&base) {
            show_web(hwnd, app, &base, false);
            return;
        }
        let path = &base;
        let (path, following) = if path == "following" {
            match app.me.as_ref().filter(|m| !m.handle.is_empty()) {
                Some(me) => (format!("/@{}", me.handle), true),
                None => {
                    app.fetching = false;
                    return refused(
                        hwnd,
                        app,
                        "Suno has not said who you are yet, so your profile cannot be read. Try again in a moment.",
                    );
                }
            }
        } else {
            (path.clone(), false)
        };
        let g = Group {
            id: base.clone(),
            name: name.clone(),
            ..Group::default()
        };
        return act(
            hwnd,
            app,
            Task::Browse {
                more: app
                    .web_more
                    .get(&base)
                    .copied()
                    .unwrap_or(first_rounds(&base)),
                path,
                following,
            },
            &format!("Fetching {name} from suno.com."),
            g,
        );
    }
    // Suno gives apps no way to list the trash: it is read from suno.com.
    if view == View::Trash {
        let g = Group {
            name: "Trash".into(),
            ..Group::default()
        };
        return act(
            hwnd,
            app,
            Task::ListTrash,
            "Fetching the trash from suno.com.",
            g,
        );
    }
    send(
        app,
        Command::Show {
            view,
            list: app.list,
            asked,
        },
    );
}

trait LowerFirst {
    fn to_lowercase_first(&self) -> String;
}

impl LowerFirst for String {
    /// "My songs" as "my songs", but a name is left as it is.
    fn to_lowercase_first(&self) -> String {
        match self.as_str() {
            "My songs" => "your songs".into(),
            "Liked songs" => "the songs you like".into(),
            "Downloaded songs" => "your downloaded songs".into(),
            other => other.to_string(),
        }
    }
}

/// Fill the list from `app.songs`. Afresh: everything again, choosing the
/// songs chosen before. Otherwise what is new is added where it belongs and
/// what has changed is replaced where it is, so focus stays on its song and
/// the songs chosen stay chosen (log entry 27, items 9 and 14).
fn fill_list(hwnd: HWND, app: &mut App, afresh: bool) {
    let lb = list(hwnd);
    let empty = HashSet::new();
    let texts = suno::list_texts(&app.songs, app.downloaded.as_ref().unwrap_or(&empty));
    let ids: Vec<String> = app.songs.iter().map(|s| s.id.clone()).collect();
    unsafe {
        // How many new songs are above those shown.
        let above = (!afresh)
            .then(|| added_above(&app.shown_ids, &ids))
            .flatten();
        let Some(above) = above else {
            return refill(hwnd, app, texts, ids, afresh);
        };
        if above > 0 {
            let caret = chosen_index(hwnd);
            for (i, text) in texts.iter().enumerate().take(above) {
                insert_row(lb, Some(i), text);
            }
            app.shown.splice(0..0, texts[..above].iter().cloned());
            match caret {
                Some(at) => put_caret(lb, at + above),
                None => select_only(lb, 0),
            }
        }
        let shown = app.shown.len();
        for (i, text) in texts.iter().enumerate().take(shown) {
            if app.shown[i] != *text {
                let caret = chosen_index(hwnd);
                let on = SendMessageW(lb, LB_GETSEL, Some(WPARAM(i)), None).0 > 0;
                SendMessageW(lb, LB_DELETESTRING, Some(WPARAM(i)), None);
                insert_row(lb, Some(i), text);
                if on {
                    SendMessageW(lb, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(i as isize)));
                }
                if let Some(at) = caret {
                    put_caret(lb, at);
                }
            }
        }
        let caret = chosen_index(hwnd);
        let mut found = None;
        for (id, text) in ids.iter().zip(&texts).skip(shown) {
            insert_row(lb, None, text);
            let at = SendMessageW(lb, LB_GETCOUNT, None, None).0 - 1;
            // Songs chosen before the refresh that are on a later page.
            if app.keep_all.contains(id) {
                SendMessageW(lb, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(at)));
            }
            if app.keep.as_ref() == Some(id) {
                found = Some(at as usize);
            }
        }
        // Last, as choosing a row moves the focus to it.
        if let Some(at) = found {
            if app.keep_all.is_empty() {
                select_only(lb, at);
            } else {
                put_caret(lb, at);
            }
            app.keep = None;
        } else if let Some(at) = caret {
            put_caret(lb, at);
        }
        if shown == 0 && !ids.is_empty() && caret.is_none() && chosen_index(hwnd).is_none() {
            select_only(lb, 0);
        }
        app.shown = texts;
        app.shown_ids = ids;
    }
}

/// The whole list again, with the songs chosen before still chosen.
fn refill(hwnd: HWND, app: &mut App, texts: Vec<String>, ids: Vec<String>, afresh: bool) {
    let lb = list(hwnd);
    // Not a list fetched again: what is chosen now is what to keep.
    let (all, caret) = if afresh {
        (app.keep_all.clone(), app.keep.clone())
    } else {
        let name = |i: usize| app.shown_ids.get(i).cloned();
        (
            selected_rows(lb).into_iter().filter_map(name).collect(),
            chosen_index(hwnd).and_then(name),
        )
    };
    unsafe {
        SendMessageW(lb, LB_RESETCONTENT, None, None);
        for text in &texts {
            insert_row(lb, None, text);
        }
        if !ids.is_empty() {
            let at = caret
                .and_then(|c| ids.iter().position(|id| *id == c))
                .unwrap_or(0);
            select_only(lb, at);
            for (i, _) in ids.iter().enumerate().filter(|(_, id)| all.contains(*id)) {
                SendMessageW(lb, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(i as isize)));
            }
            // Several chosen, and the one with the focus not among them.
            if all.len() > 1 && !all.contains(&ids[at]) {
                SendMessageW(lb, LB_SETSEL, Some(WPARAM(0)), Some(LPARAM(at as isize)));
            }
            put_caret(lb, at);
        }
    }
    app.shown = texts;
    app.shown_ids = ids;
}

/// How many of `now` come before all of `before`, which are otherwise still
/// there in the same order, with any more after them. None if not so.
fn added_above(before: &[String], now: &[String]) -> Option<usize> {
    let Some(first) = before.first() else {
        return Some(0);
    };
    let at = now.iter().position(|id| id == first)?;
    now[at..].starts_with(before).then_some(at)
}

/// A line in the list box, before row `at`, or last.
unsafe fn insert_row(lb: HWND, at: Option<usize>, text: &str) {
    let t = wide(text);
    let at = at.unwrap_or(usize::MAX);
    unsafe {
        SendMessageW(
            lb,
            LB_INSERTSTRING,
            Some(WPARAM(at)),
            Some(LPARAM(t.as_ptr() as isize)),
        );
    }
}

/// The focus on row `at`, whatever is chosen: nothing is sent if it is
/// there already, so nothing is read out again.
unsafe fn put_caret(lb: HWND, at: usize) {
    unsafe {
        if SendMessageW(lb, LB_GETCARETINDEX, None, None).0 != at as isize {
            SendMessageW(lb, LB_SETCARETINDEX, Some(WPARAM(at)), Some(LPARAM(0)));
        }
    }
}

fn list(hwnd: HWND) -> HWND {
    unsafe { GetDlgItem(Some(hwnd), IDC_LIST).unwrap_or_default() }
}

/// The song with the focus in the list. The list allows several songs to
/// be chosen (Shift with the arrows, Ctrl+Space, Ctrl+A); what acts on one
/// song acts on this one.
fn chosen_index(hwnd: HWND) -> Option<usize> {
    let lb = list(hwnd);
    unsafe {
        if SendMessageW(lb, LB_GETCOUNT, None, None).0 <= 0 {
            return None;
        }
        usize::try_from(SendMessageW(lb, LB_GETCARETINDEX, None, None).0).ok()
    }
}

/// The rows chosen in the list box, in order.
fn selected_rows(lb: HWND) -> Vec<usize> {
    let n = unsafe { SendMessageW(lb, LB_GETSELCOUNT, None, None).0 };
    if n <= 0 {
        return Vec::new();
    }
    let mut items = vec![0i32; n as usize];
    unsafe {
        SendMessageW(
            lb,
            LB_GETSELITEMS,
            Some(WPARAM(n as usize)),
            Some(LPARAM(items.as_mut_ptr() as isize)),
        );
    }
    items
        .into_iter()
        .filter_map(|i| usize::try_from(i).ok())
        .collect()
}

/// Every song chosen in the list, in order; the focused one if none is.
fn chosen_all(hwnd: HWND, app: &App) -> Vec<usize> {
    let mut out = selected_rows(list(hwnd));
    out.retain(|&i| i < app.songs.len());
    if out.is_empty()
        && let Some(i) = chosen_index(hwnd).filter(|&i| i < app.songs.len())
    {
        out.push(i);
    }
    out
}

/// The songs chosen, copied from the list, so that a question or a window
/// can come between choosing them and acting on them.
fn chosen_songs(hwnd: HWND, app: &App) -> Vec<Song> {
    chosen_all(hwnd, app)
        .into_iter()
        .map(|i| app.songs[i].clone())
        .collect()
}

/// `i` alone chosen, with the focus, as LB_SETCURSEL would on a list that
/// allows only one.
fn select_only(lb: HWND, i: usize) {
    unsafe {
        SendMessageW(lb, LB_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        SendMessageW(lb, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(i as isize)));
        SendMessageW(lb, LB_SETANCHORINDEX, Some(WPARAM(i)), None);
        SendMessageW(lb, LB_SETCARETINDEX, Some(WPARAM(i)), Some(LPARAM(0)));
    }
}

/// How many songs are chosen, in words.
fn chosen_words(hwnd: HWND, app: &App) -> String {
    match chosen_all(hwnd, app).len() {
        1 => "1 song chosen.".to_string(),
        n => format!("{n} songs chosen."),
    }
}

/// Ctrl+Space in the list: the focused song chosen or not, as well as the
/// others.
fn toggle_chosen(hwnd: HWND, app: &App) {
    let lb = list(hwnd);
    let Some(i) = chosen_index(hwnd) else {
        return;
    };
    let on = unsafe { SendMessageW(lb, LB_GETSEL, Some(WPARAM(i)), None).0 } > 0;
    unsafe {
        SendMessageW(
            lb,
            LB_SETSEL,
            Some(WPARAM(usize::from(!on))),
            Some(LPARAM(i as isize)),
        );
        SendMessageW(lb, LB_SETCARETINDEX, Some(WPARAM(i)), Some(LPARAM(0)));
    }
    let what = if on { "Not chosen." } else { "Chosen." };
    say(hwnd, &format!("{what} {}", chosen_words(hwnd, app)));
}

/// The kind of a row: 0 a song, 1 a creator, 2 a playlist, 3 an album,
/// 4 a genre.
fn kind_of(song: &Song) -> usize {
    match song.status.as_str() {
        "creator" => 1,
        "public-playlist" => 2,
        "album" => 3,
        "genre" => 4,
        _ => 0,
    }
}

/// A Discover list holding more than one kind, where Ctrl+Up and Ctrl+Down
/// jump between them (log entry 20, Q1).
fn mixed(app: &App) -> bool {
    matches!(app.view, View::Web(..))
        && app.songs.first().is_some_and(|f| {
            let k = kind_of(f);
            app.songs.iter().any(|s| !more_row(s) && kind_of(s) != k)
        })
}

/// Ctrl+Down: to the first row of the next kind, such as from the songs to
/// the first creator; Ctrl+Up: to the first row of this kind, or of the
/// kind before. The kind and how many are said.
fn jump_kind(hwnd: HWND, app: &App, down: bool) {
    const WORDS: [(&str, &str); 5] = [
        ("song", "Songs"),
        ("creator", "Creators"),
        ("playlist", "Playlists"),
        ("album", "Albums"),
        ("genre", "Genres"),
    ];
    let Some(mut i) = chosen_index(hwnd).filter(|&i| i < app.songs.len()) else {
        return;
    };
    // The last row, which fetches more, belongs to the kind before it.
    if more_row(&app.songs[i]) {
        let Some(j) = i.checked_sub(1) else {
            return;
        };
        i = j;
    }
    let k = kind_of(&app.songs[i]);
    let start = |mut j: usize| {
        let k = kind_of(&app.songs[j]);
        while j > 0 && kind_of(&app.songs[j - 1]) == k {
            j -= 1;
        }
        j
    };
    let to = if down {
        (i + 1..app.songs.len()).find(|&j| !more_row(&app.songs[j]) && kind_of(&app.songs[j]) != k)
    } else {
        let s = start(i);
        if s < i {
            Some(s)
        } else if s > 0 {
            Some(start(s - 1))
        } else {
            None
        }
    };
    let Some(to) = to else {
        let (one, _) = WORDS[k];
        return say(
            hwnd,
            &if down {
                format!("No more after these {one}s.")
            } else {
                format!("These {one}s come first.")
            },
        );
    };
    select_only(list(hwnd), to);
    let kind = kind_of(&app.songs[to]);
    let n = app.songs[to..]
        .iter()
        .take_while(|s| kind_of(s) == kind)
        .count();
    let (one, many) = WORDS[kind];
    say(
        hwnd,
        &if n == 1 {
            format!("{many}: 1 {one}.")
        } else {
            format!("{many}: {n} {one}s.")
        },
    );
}

/// Ctrl+Up or Ctrl+Down in the list: on to the next song without changing
/// what is chosen, saying it and whether it is chosen.
fn move_caret(hwnd: HWND, app: &App, down: bool) {
    let lb = list(hwnd);
    let Some(i) = chosen_index(hwnd) else {
        return;
    };
    let n = app.shown.len();
    let to = if down {
        (i + 1).min(n.saturating_sub(1))
    } else {
        i.saturating_sub(1)
    };
    unsafe {
        SendMessageW(lb, LB_SETCARETINDEX, Some(WPARAM(to)), Some(LPARAM(0)));
    }
    let on = unsafe { SendMessageW(lb, LB_GETSEL, Some(WPARAM(to)), None).0 } > 0;
    let text = app.shown.get(to).cloned().unwrap_or_default();
    let state = if on { "chosen" } else { "not chosen" };
    say(hwnd, &format!("{text}, {state}."));
}

/// Ctrl+A in the list: every song chosen.
fn choose_all(hwnd: HWND) {
    let lb = list(hwnd);
    unsafe {
        SendMessageW(lb, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(-1)));
        // Said after the screen reader has had its say about the list.
        SetTimer(Some(hwnd), CHOSEN_TIMER, CHOSEN_MS, None);
    }
}

fn chosen(hwnd: HWND, app: &App) -> Option<&Song> {
    chosen_index(hwnd).and_then(|i| app.songs.get(i))
}

/// The song's page on suno.com: the address Suno gave, or one made from its ID.
fn page_of(song: &Song) -> String {
    if song.song_url.starts_with("https://") {
        song.song_url.clone()
    } else {
        format!("https://suno.com/song/{}", song.id)
    }
}

/// Whether the song plays in BlisStudio: every song, when songs play
/// through Suno's website; otherwise those downloaded once.
fn playable(app: &App, song: &Song) -> bool {
    !not_a_song(song) && (app.cfg.play_through_website || downloaded(app, song))
}

/// Whether the song was downloaded once, and so plays in BlisStudio's own
/// player. Before that is known, every song is tried, and the Play window
/// says if it cannot.
fn downloaded(app: &App, song: &Song) -> bool {
    app.downloaded.as_ref().is_none_or(|d| d.contains(&song.id))
}

/// Commands from the menus, the buttons and their shortcuts. Every one says
/// what it did, even when it could not.
fn command(hwnd: HWND, app: &mut App, id: i32) {
    // In Discover, what works only on the user's own songs says so.
    if matches!(app.view, View::Web(..))
        && [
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
        IDM_SIGN_IN => sign_in(hwnd, app),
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
                if crate::drafts::any() {
                    "Sign out of Suno? BlisStudio will forget your sign-in, and you will need to sign in again to use it. It will also forget the drafts of what you typed and have not sent."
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
                        "Sounds on."
                    } else {
                        "Sounds off."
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
                    " Sounds are off, so you will not hear them until you turn them on."
                };
                say(hwnd, &format!("Sound volume {}.{off}", name.to_lowercase()));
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
                        "At the end of a song, the next one that can be played here starts."
                    } else {
                        "At the end of a song, playing stops."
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

/// The playlist or workspace chosen in the Show tree, or else the one shown:
/// true for a playlist.
fn group_target(hwnd: HWND, app: &App) -> Option<(bool, Group)> {
    let tv = tree(hwnd);
    let picked = item_view(tv, selected_item(tv)).and_then(|i| app.offered.get(i));
    let view = match picked {
        Some(v @ (View::Playlist(..) | View::Workspace(..))) => v,
        // In the tree, on something else: not the one shown, which is not
        // what is under the keys.
        _ if unsafe { GetFocus() } == tv => return None,
        _ => &app.view,
    };
    let find = |groups: &[Group], id: &str, name: &str| {
        groups
            .iter()
            .find(|g| g.id == id)
            .cloned()
            .unwrap_or(Group {
                id: id.to_string(),
                name: name.to_string(),
                ..Group::default()
            })
    };
    match view {
        View::Playlist(id, name) => Some((true, find(&app.playlists, id, name))),
        View::Workspace(id, name) => Some((false, find(&app.workspaces, id, name))),
        _ => None,
    }
}

/// The Library items, worded for the playlist or workspace they act on, and
/// whether each applies.
/// `close`: a list the Show tree is on that can be taken out of it instead.
fn group_items(target: Option<&(bool, Group)>, close: Option<&View>) -> [(i32, String, bool); 3] {
    if let Some(v) = close {
        let mut items = group_items(None, None);
        items[1] = (
            IDM_DELETE_GROUP,
            format!(
                "&Take {} out of the tree\tDelete",
                v.name().replace('&', "&&")
            ),
            true,
        );
        return items;
    }
    match target {
        Some((playlist, g)) => {
            let what = if *playlist { "playlist" } else { "workspace" };
            let name = g.name.replace('&', "&&");
            let public = if *playlist && g.public {
                format!("Make playlist {name} &private")
            } else if *playlist {
                format!("Make playlist {name} &public")
            } else {
                "Make this playlist &public".to_string()
            };
            [
                (
                    IDM_RENAME_GROUP,
                    format!("&Rename {what} {name}...\tF2"),
                    true,
                ),
                (
                    IDM_DELETE_GROUP,
                    format!("&Delete {what} {name}...\tDelete"),
                    true,
                ),
                (IDM_PUBLIC, public, *playlist),
            ]
        }
        None => [
            (
                IDM_RENAME_GROUP,
                "&Rename this playlist or workspace...\tF2".into(),
                false,
            ),
            (
                IDM_DELETE_GROUP,
                "&Delete this playlist or workspace...\tDelete".into(),
                false,
            ),
            (IDM_PUBLIC, "Make this playlist &public".into(), false),
        ],
    }
}

const NO_GROUP: &str = "This is not a playlist or a workspace. Choose one in the Show tree first: they are in its Playlists and Workspaces branches.";

fn what(playlist: bool) -> &'static str {
    if playlist { "playlist" } else { "workspace" }
}

/// Renames the playlist or workspace, on suno.com's own page, as Suno lets
/// apps do it only there (log entry 6).
fn rename_group(hwnd: HWND, app: &mut App) {
    let Some((playlist, g)) = group_target(hwnd, app) else {
        return refused(hwnd, app, NO_GROUP);
    };
    if needs_sign_in(hwnd, app) {
        return;
    }
    let what = what(playlist);
    let Some(name) = crate::namebox::ask(
        hwnd,
        &format!("Rename {what} - BlisStudio"),
        &format!("&New name for the {what} {}:", g.name.replace('&', "&&")),
        &g.name,
        check_group_name,
    ) else {
        return say(hwnd, "Nothing renamed.");
    };
    let name = name.trim().to_string();
    if name == g.name {
        return say(hwnd, &format!("The {what} is already called {name}."));
    }
    let task = if playlist {
        Task::RenamePlaylist {
            id: g.id.clone(),
            name: name.clone(),
        }
    } else {
        Task::RenameWorkspace {
            id: g.id.clone(),
            old: g.name.clone(),
            name: name.clone(),
        }
    };
    let doing = format!("Renaming the {what} {} to {name}, on suno.com.", g.name);
    act(hwnd, app, task, &doing, g);
}

/// Moves the playlist or workspace to the trash on suno.com, after asking.
fn delete_group(hwnd: HWND, app: &mut App) {
    let Some((playlist, g)) = group_target(hwnd, app) else {
        return refused(hwnd, app, NO_GROUP);
    };
    if needs_sign_in(hwnd, app) {
        return;
    }
    let what = what(playlist);
    let songs = if playlist {
        "Its songs stay in your library."
    } else {
        "Its songs may go to the trash with it, as Suno decides; they can be recovered there too."
    };
    let question = format!(
        "Delete the {what} {}? It goes to the trash on suno.com, where it can be recovered. {songs}",
        g.name
    );
    if !message::ask(hwnd, &question, "&Delete", "&Keep it", false) {
        return say(hwnd, "Nothing deleted.");
    }
    let task = if playlist {
        Task::DeletePlaylist { id: g.id.clone() }
    } else {
        Task::DeleteWorkspace {
            id: g.id.clone(),
            old: g.name.clone(),
        }
    };
    let doing = format!("Deleting the {what} {}, on suno.com.", g.name);
    act(hwnd, app, task, &doing, g);
}

/// Makes the playlist public, after asking, or private again.
fn publish_group(hwnd: HWND, app: &mut App) {
    let Some((playlist, g)) = group_target(hwnd, app) else {
        return refused(hwnd, app, NO_GROUP);
    };
    if !playlist {
        return refused(
            hwnd,
            app,
            "Only a playlist can be made public. Workspaces are always private to you.",
        );
    }
    if needs_sign_in(hwnd, app) {
        return;
    }
    let public = !g.public;
    if public
        && !message::ask(
            hwnd,
            &format!(
                "Make the playlist {} public? Anyone will be able to find it and play it on suno.com.",
                g.name
            ),
            "Make &public",
            "&Keep it private",
            false,
        )
    {
        return say(hwnd, "The playlist stays private.");
    }
    let task = Task::Visibility {
        id: g.id.clone(),
        public,
    };
    let doing = format!(
        "Making the playlist {} {}, on suno.com.",
        g.name,
        if public { "public" } else { "private" }
    );
    act(hwnd, app, task, &doing, g);
}

/// Starts a change on suno.com's own page, out of sight. One runs at a
/// time; others wait their turn, so several songs can be moved to the trash
/// one after another.
fn act(hwnd: HWND, app: &mut App, task: Task, doing: &str, g: Group) {
    let playing = crate::web::playing();
    if app.acting.is_some() || playing {
        // A list to read replaces any other still waiting: only the one
        // last chosen is wanted.
        if task.lists() {
            app.queue.retain(|(t, _, _)| !t.lists());
        }
        app.queue.push_back((task, g, doing.to_string()));
        if app.acting.is_none() {
            return say(
                hwnd,
                &format!(
                    "The internal browser is playing a song. Once the Play window closes: {doing}"
                ),
            );
        }
        return say(
            hwnd,
            &format!("Waiting for the change under way to finish. Then: {doing}"),
        );
    }
    match crate::web::act(hwnd, task.clone()) {
        Ok(()) => {
            app.acting = Some((task, g));
            // One of several asked for at once: said once, before them.
            if !doing.is_empty() {
                say(hwnd, doing);
            }
        }
        Err(e) => {
            if task.lists() {
                app.fetching = false;
            }
            refused(hwnd, app, &e);
        }
    }
}

/// What a change acts on, in words.
fn noun(task: &Task) -> &'static str {
    match task {
        Task::Browse { .. } => "page",
        Task::Follow { .. } => "creator",
        Task::RenameWorkspace { .. } | Task::DeleteWorkspace { .. } => "workspace",
        Task::TrashSong { .. } | Task::RestoreSong { .. } | Task::ListTrash => "song",
        Task::Purge {
            playlist: false, ..
        } => "song",
        _ => "playlist",
    }
}

/// A change on suno.com is over: said, and the lists brought up to date.
/// The next change waiting then starts.
fn acted(hwnd: HWND, app: &mut App, ok: bool) {
    let Some((task, g)) = app.acting.take() else {
        return;
    };
    let why = crate::web::outcome();
    let found = crate::web::found();
    let what = noun(&task);
    if !ok && why == crate::web::INTERRUPTED && task.reads() {
        // The browser was needed, as to play a song: read again after it,
        // unless another list has been asked for since.
        if !(task.lists() && app.queue.iter().any(|(t, _, _)| t.lists())) {
            app.queue.push_front((task, g, String::new()));
        }
        return next_task(hwnd, app);
    }
    if !ok {
        let first = match &task {
            Task::RenamePlaylist { .. } | Task::RenameWorkspace { .. } => {
                format!("Could not rename the {what} {}.", g.name)
            }
            Task::DeletePlaylist { .. } | Task::DeleteWorkspace { .. } => {
                format!("Could not delete the {what} {}.", g.name)
            }
            Task::Visibility { public, .. } => format!(
                "Could not make the playlist {} {}.",
                g.name,
                if *public { "public" } else { "private" }
            ),
            Task::TrashSong { .. } => format!("Could not move {} to the trash.", g.name),
            Task::ListTrash => "Could not fetch the trash.".to_string(),
            Task::RestoreSong { .. } | Task::RecoverPlaylist { .. } => {
                format!("Could not restore {}.", g.name)
            }
            Task::Purge { .. } => format!("Could not delete {} permanently.", g.name),
            Task::Browse { .. } => format!("Could not fetch {}.", g.name),
            Task::Comments { .. } => format!("Could not read the comments on {}.", g.name),
            Task::Notifications => "Could not read your notifications.".to_string(),
            Task::PostComment { .. } => format!("Could not post your comment on {}.", g.name),
            Task::Follow { on: true, .. } => format!("Could not follow {}.", g.name),
            Task::Follow { on: false, .. } => format!("Could not unfollow {}.", g.name),
        };
        let reason = match why.as_str() {
            "offline" => "suno.com could not be reached. Check your internet connection, then try again.".to_string(),
            "signed-out" => "BlisStudio's internal browser is not signed in to suno.com. Choose Sign in to Suno, in the File menu, then try again.".to_string(),
            "no-page" | "too-long" => "suno.com did not show its page in time. Try again in a moment.".to_string(),
            "not-in-trash" => "suno.com's trash no longer holds it. F5 fetches the trash again.".to_string(),
            crate::web::INTERRUPTED => "It was stopped part way, as signing in needed the internal browser, so it may or may not have been made. F5 shows how things are now.".to_string(),
            "already" if matches!(task, Task::Follow { on: false, .. }) => "suno.com says you do not follow them.".to_string(),
            "already" => "suno.com says you follow them already.".to_string(),
            "no-item" if matches!(task, Task::Browse { following: true, .. }) => "Your profile on suno.com showed no list of the creators you follow. If you follow none yet, Songs by this creator, then Follow this creator, adds one.".to_string(),
            "no-item" if matches!(task, Task::Comments { .. }) => "Its page on suno.com showed no comments. It may have none yet, or be private.".to_string(),
            "no-item" if matches!(task, Task::PostComment { .. }) => "Its page on suno.com showed no comment box. Its creator may have turned comments off. Your words are kept for next time.".to_string(),
            "no-request" if matches!(task, Task::PostComment { .. }) => "suno.com's page took your words but sent nothing to suno.com, so nothing was posted. Your words are kept for next time. Song, Open on suno.com, opens its page, where you can comment.".to_string(),
            w if w.starts_with("page-said:") => format!("suno.com said: \"{}\". Your words are kept for next time.", &w[10..]),
            "not-typed" if matches!(task, Task::PostComment { .. }) => "BlisStudio could not type your words into suno.com's comment box, so nothing was posted. Your words are kept for next time.".to_string(),
            "unconfirmed" if matches!(task, Task::PostComment { .. }) => "suno.com did not show that it took your comment. Read the comments again to see whether it is there; your words are kept for next time, in case it is not.".to_string(),
            w if w.starts_with("too-long-comment:") => format!("suno.com takes comments of up to {} characters. Your words are kept for next time: make them shorter.", &w[17..]),
            w if w.starts_with("refused:") => format!("suno.com refused it (status {}). Your words are kept for next time.", &w[8..]),
            "no-item" if matches!(task, Task::Follow { .. }) => "Their page on suno.com showed no Follow button. It may be your own page.".to_string(),
            "no-item" if matches!(task, Task::TrashSong { .. }) => "suno.com offered no Move to trash for it. Only your own songs can be moved to the trash.".to_string(),
            w if w.starts_with("asked:") => format!("suno.com asked: \"{}\". BlisStudio answered it, but the song did not leave the trash. F5 shows how things are now.", &w[6..]),
            "no-item" if matches!(task, Task::Purge { .. }) => "suno.com's trash page offered no Delete permanently for it. It can be deleted on suno.com itself; Song, Open on suno.com, opens its page.".to_string(),
            _ => format!("suno.com's page did not do what BlisStudio expected, so the change may not have been made. Suno may have changed its site. F5 shows how things are now, and the {what} can be changed on suno.com itself."),
        };
        if task.lists() {
            app.fetching = false;
        }
        if matches!(
            task,
            Task::RenamePlaylist { .. }
                | Task::RenameWorkspace { .. }
                | Task::DeletePlaylist { .. }
                | Task::DeleteWorkspace { .. }
                | Task::Visibility { .. }
        ) {
            send(app, Command::Groups);
        }
        refused(hwnd, app, &format!("{first} {reason}"));
        return next_task(hwnd, app);
    }
    let mut gone = false;
    let mut groups = true;
    let said = match &task {
        Task::RenamePlaylist { id, name } | Task::RenameWorkspace { id, name, .. } => {
            let groups = if what == "playlist" {
                &mut app.playlists
            } else {
                &mut app.workspaces
            };
            if let Some(x) = groups.iter_mut().find(|x| &x.id == id) {
                x.name = name.clone();
            }
            if let View::Playlist(v, n) | View::Workspace(v, n) = &mut app.view
                && v == id
            {
                *n = name.clone();
            }
            format!("Renamed the {what} {} to {name}.", g.name)
        }
        Task::DeletePlaylist { id } | Task::DeleteWorkspace { id, .. } => {
            app.playlists.retain(|x| &x.id != id);
            app.workspaces.retain(|x| &x.id != id);
            gone = matches!(&app.view, View::Playlist(v, _) | View::Workspace(v, _) if v == id);
            format!(
                "Deleted the {what} {}. It is in the Trash, in the Show tree, where it can be restored.",
                g.name
            )
        }
        Task::Visibility { id, public } => {
            if let Some(x) = app.playlists.iter_mut().find(|x| &x.id == id) {
                x.public = *public;
            }
            let now = if *public { "public" } else { "private" };
            if why == "already" {
                format!("The playlist {} was already {now}.", g.name)
            } else if *public {
                format!(
                    "The playlist {} is now public: anyone can find it on suno.com.",
                    g.name
                )
            } else {
                format!("The playlist {} is now private.", g.name)
            }
        }
        Task::TrashSong { id } => {
            groups = false;
            for b in app.back.iter_mut() {
                if let Some(songs) = &mut b.songs {
                    songs.retain(|s| s.id != *id);
                }
            }
            remove_row(hwnd, app, id);
            format!(
                "Moved {} to the trash. The Trash, in the Show tree, can restore it.",
                g.name
            )
        }
        Task::RestoreSong { id, .. } => {
            groups = false;
            left_changed(app, |_| true);
            remove_row(hwnd, app, id);
            format!("Restored {} to your library.", g.name)
        }
        Task::RecoverPlaylist { id } => {
            remove_row(hwnd, app, id);
            format!("Restored the playlist {}.", g.name)
        }
        Task::Purge { id, playlist } => {
            groups = false;
            remove_row(hwnd, app, id);
            if *playlist {
                format!("Deleted the playlist {} permanently.", g.name)
            } else {
                format!("Deleted {} permanently.", g.name)
            }
        }
        Task::ListTrash => {
            trash_arrived(hwnd, app, &found, why == "partial");
            return next_task(hwnd, app);
        }
        Task::Browse { .. } => {
            browse_arrived(hwnd, app, &found, &g.id);
            return next_task(hwnd, app);
        }
        Task::Comments { id, .. } => {
            play(app, Sound::Finished);
            let text = comments_text(&found, why == "more");
            let count = found.as_array().map_or(0, Vec::len);
            say(hwnd, &format!("{count} comments on {}.", g.name));
            let write = std::mem::take(&mut app.write_next);
            let posted = crate::comments::show(
                listen::window().unwrap_or(hwnd),
                id,
                &format!("Comments on {} - BlisStudio", g.name),
                &text,
                write,
            );
            match posted {
                Some(words) => {
                    let name = g.name.clone();
                    act(
                        hwnd,
                        app,
                        Task::PostComment {
                            id: id.clone(),
                            text: words,
                        },
                        &format!("Posting your comment on {name}, on suno.com."),
                        g,
                    );
                }
                None => return next_task(hwnd, app),
            }
            return;
        }
        Task::Notifications => {
            play(app, Sound::Finished);
            let (count, text) = notifications_text(&found);
            say(
                hwnd,
                &match count {
                    0 => "No notifications.".to_string(),
                    1 => "1 notification.".to_string(),
                    n => format!("{n} notifications."),
                },
            );
            message::report(listen::window().unwrap_or(hwnd), "Notifications", &text);
            return next_task(hwnd, app);
        }
        Task::PostComment { id, .. } => {
            crate::drafts::used(&crate::comments::draft_key(id));
            play(app, Sound::Finished);
            let name = g.name.clone();
            // Read again, so the user hears it among the others.
            act(
                hwnd,
                app,
                Task::Comments {
                    id: id.clone(),
                    more: 0,
                },
                &format!("Posted your comment on {name}. Reading the comments again."),
                g,
            );
            return;
        }
        Task::Follow { handle, on } => {
            groups = false;
            // Read afresh next time, and marked where kept.
            app.web_cache.remove("following");
            for s in app.web_cache.values_mut().flatten() {
                if s.status == "creator" && s.id == *handle {
                    s.liked = *on;
                }
            }
            for s in app.songs.iter_mut() {
                if s.status == "creator" && s.id == *handle {
                    s.liked = *on;
                }
            }
            fill_list(hwnd, app, false);
            if *on {
                format!(
                    "You now follow {}. Creators you follow, under Discover, lists them.",
                    g.name
                )
            } else {
                format!("You no longer follow {}.", g.name)
            }
        }
    };
    play(app, Sound::Done);
    if gone {
        show_view(hwnd, app, View::Mine, false);
    }
    fill_show(hwnd, app);
    say(hwnd, &said);
    if groups {
        send(app, Command::Groups);
    }
    next_task(hwnd, app);
}

/// Several changes, asked for at once: queued, each saying nothing as it
/// starts, as what they are was said before them.
fn act_many(hwnd: HWND, app: &mut App, items: Vec<(Task, Group, String)>) {
    app.queue.extend(items);
    if app.acting.is_none() {
        next_task(hwnd, app);
    }
}

/// The next change waiting, if any, starts, once the internal browser is
/// free. While a song plays through it they wait, and this is called again
/// when the Play window closes, or a sign-in ends.
fn next_task(hwnd: HWND, app: &mut App) {
    while app.acting.is_none()
        && crate::web::free()
        && let Some((task, g, doing)) = app.queue.pop_front()
    {
        // One that cannot start says why; the one after it is then tried.
        act(hwnd, app, task, &doing, g);
    }
}

/// A Discover page has been read: shown, if it is still the list wanted.
fn browse_arrived(hwnd: HWND, app: &mut App, found: &serde_json::Value, base: &str) {
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let num = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0);
    let all: Vec<Song> = found
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| {
            let id = text(&x["id"]);
            if id.is_empty() {
                return None;
            }
            let handle = text(&x["handle"]);
            Some(match x["kind"].as_str() {
                Some("creator") => Song {
                    song_url: format!("https://suno.com/@{id}"),
                    title: text(&x["title"]),
                    status: "creator".into(),
                    handle: handle.clone(),
                    creator: text(&x["title"]),
                    // Followers and songs, for the row's words.
                    play_count: num(&x["followers"]) as i64,
                    like_count: num(&x["count"]) as i64,
                    liked: x["following"].as_bool().unwrap_or(false),
                    id,
                    ..Song::default()
                },
                Some("album") => Song {
                    song_url: format!("https://suno.com/album/{id}"),
                    title: text(&x["title"]),
                    status: "album".into(),
                    handle,
                    creator: text(&x["creator"]),
                    like_count: num(&x["count"]) as i64,
                    duration: num(&x["seconds"]),
                    id,
                    ..Song::default()
                },
                Some("genre") => Song {
                    song_url: format!("https://suno.com/genre/{}", percent(&id.to_lowercase())),
                    title: text(&x["title"]),
                    status: "genre".into(),
                    id,
                    ..Song::default()
                },
                Some("playlist") => Song {
                    song_url: format!("https://suno.com/playlist/{id}"),
                    title: text(&x["title"]),
                    status: "public-playlist".into(),
                    handle,
                    creator: text(&x["creator"]),
                    like_count: num(&x["count"]) as i64,
                    id,
                    ..Song::default()
                },
                _ => Song {
                    song_url: format!("https://suno.com/song/{id}"),
                    title: text(&x["title"]),
                    style: text(&x["style"]),
                    duration: num(&x["seconds"]),
                    play_count: num(&x["plays"]) as i64,
                    like_count: num(&x["likes"]) as i64,
                    liked: x["liked"].as_bool().unwrap_or(false),
                    lyrics: text(&x["lyrics"]),
                    created_at: text(&x["created"]),
                    // Someone's song, even if the page did not say whose.
                    handle: if handle.is_empty() {
                        "unknown".into()
                    } else {
                        handle
                    },
                    creator: text(&x["creator"]),
                    status: "complete".into(),
                    id,
                    ..Song::default()
                },
            })
        })
        .collect();
    // An album's page does not say whose its songs are: its row did.
    let mut all = all;
    if let Some(id) = base.strip_prefix("/album/")
        && let Some(album) = app
            .web_cache
            .values()
            .flatten()
            .find(|s| s.status == "album" && s.id == id)
            .cloned()
    {
        for s in all.iter_mut().filter(|s| s.handle == "unknown") {
            s.handle = album.handle.clone();
            s.creator = album.creator.clone();
        }
    }
    app.web_cache.insert(base.to_string(), all);
    let wanted = matches!(&app.view, View::Web(p, _) if web_base(p) == base);
    if wanted {
        show_web(hwnd, app, base, true);
    } else {
        // Read for a list since left: kept, for when it is chosen.
        fill_show(hwnd, app);
    }
}

/// The parts of a Discover list, as branches under it in the tree: the
/// part's name in the view's path, after "#", and its words.
const WEB_PARTS: [(&str, &str); 5] = [
    ("songs", "Songs"),
    ("creators", "Creators"),
    ("playlists", "Playlists"),
    ("albums", "Albums"),
    ("genres", "Genres"),
];

/// Whether a row of Discover belongs in a part.
fn in_part(song: &Song, part: &str) -> bool {
    match part {
        "creators" => song.status == "creator",
        "playlists" => song.status == "public-playlist",
        "albums" => song.status == "album",
        "genres" => song.status == "genre",
        _ => !not_a_song(song),
    }
}

/// A Discover view's page, without the part after "#".
fn web_base(path: &str) -> &str {
    path.split('#').next().unwrap_or(path)
}

/// The name of the Discover list whose page is `base`.
fn web_name(offered: &[View], base: &str) -> Option<String> {
    offered.iter().find_map(|v| match v {
        View::Web(p, n) if p == base => Some(n.clone()),
        _ => None,
    })
}

/// The Discover list shown, from what has been read: all of it, or the
/// part its tree item names. Said in a few words; `arrived` when it has
/// just come from suno.com, with the earcon.
fn show_web(hwnd: HWND, app: &mut App, base: &str, arrived: bool) {
    let Some(all) = app.web_cache.get(base) else {
        return;
    };
    let part = match &app.view {
        View::Web(p, _) => p.split_once('#').map(|(_, part)| part.to_string()),
        _ => None,
    };
    app.fetching = false;
    app.songs = match &part {
        Some(part) => all.iter().filter(|s| in_part(s, part)).cloned().collect(),
        None => all.clone(),
    };
    // A last row that fetches more, as Ctrl+M does (test-milestone-10,
    // step 10: "more intuitive than ctrl+m, especially for new users").
    if base != "following" && !app.songs.is_empty() && part.as_deref().is_none_or(|p| p == "songs")
    {
        app.songs.push(Song {
            id: format!("more:{base}"),
            title: "More from this page".into(),
            status: "more".into(),
            ..Song::default()
        });
    }
    fill_show(hwnd, app);
    fill_list(hwnd, app, true);
    let count = |n: usize, one: &str, many: &str| match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    };
    const KINDS: [(&str, &str); 5] = [
        ("song", "songs"),
        ("creator", "creators"),
        ("playlist", "playlists"),
        ("album", "albums"),
        ("genre", "genres"),
    ];
    let mut parts = Vec::new();
    for (k, (one, many)) in KINDS.iter().enumerate() {
        let n = app.songs.iter().filter(|s| kind_of(s) == k).count();
        if n > 0 {
            parts.push(count(n, one, many));
        }
    }
    let name = web_name(&app.offered, base).unwrap_or_else(|| app.view.name());
    let said = if parts.is_empty() {
        format!("{name}: nothing found.")
    } else {
        format!("{name}: {}.", parts.join(", "))
    };
    let mut said = said;
    if arrived && let Some((_, had)) = app.more_from.take_if(|(p, _)| p == base) {
        let now = app.web_cache.get(base).map_or(0, Vec::len);
        said = if now > had {
            format!("{} more. {said}", now - had)
        } else {
            format!("suno.com sent no more. {said}")
        };
    }
    if arrived {
        play(app, Sound::Finished);
    }
    say(hwnd, &said);
}

/// A row of Discover that is not a song: a creator or a playlist, or the
/// last row, which fetches more.
fn not_a_song(song: &Song) -> bool {
    matches!(
        song.status.as_str(),
        "creator" | "public-playlist" | "album" | "genre" | "more"
    )
}

/// The last row of a Discover list, which fetches more.
fn more_row(song: &Song) -> bool {
    song.status == "more"
}

/// Someone else's song, or a creator or playlist, in Discover.
fn others(song: &Song) -> bool {
    !song.handle.is_empty() || not_a_song(song)
}

/// Remembers the list shown and the row chosen in it, for Backspace and
/// Escape to go back to.
fn leave_trail(hwnd: HWND, app: &mut App) {
    let row = chosen(hwnd, app).map(|s| s.id.clone()).unwrap_or_default();
    // A Discover list is kept in `web_cache` already.
    let songs = (!app.fetching && !matches!(app.view, View::Web(..))).then(|| app.songs.clone());
    app.back.push(Left {
        view: app.view.clone(),
        row,
        songs,
    });
    if app.back.len() > 30 {
        app.back.remove(0);
    }
}

/// A search, creator or playlist opened from Discover: added under Discover
/// in the tree, and shown.
fn open_discovered(hwnd: HWND, app: &mut App, view: View) {
    if app.view != view {
        leave_trail(hwnd, app);
    }
    app.discovered.retain(|v| *v != view);
    app.discovered.push(view.clone());
    if app.discovered.len() > 12 {
        app.discovered.remove(0);
    }
    show_view(hwnd, app, view, true);
}

/// The creator of the chosen song, or the chosen creator: their handle
/// and name.
fn creator_of(song: &Song) -> Option<(String, String)> {
    let handle = if song.status == "creator" {
        song.id.clone()
    } else {
        song.handle.clone()
    };
    if handle.is_empty() || handle == "unknown" {
        return None;
    }
    let name = if song.creator.is_empty() {
        handle.clone()
    } else {
        song.creator.clone()
    };
    Some((handle, name))
}

/// Song, Songs by this creator: their songs, from their page.
fn creator_songs(hwnd: HWND, app: &mut App) {
    let Some(song) = chosen(hwnd, app).cloned() else {
        return no_song(hwnd, app);
    };
    let Some((handle, name)) = creator_of(&song) else {
        return refused(
            hwnd,
            app,
            "This is one of your own songs, or suno.com did not say whose it is. Songs by this creator works on songs in Discover.",
        );
    };
    open_discovered(
        hwnd,
        app,
        View::Web(format!("/@{handle}?page=songs"), format!("Songs by {name}")),
    );
}

/// Song, Follow this creator: on their page, as the user would.
fn follow(hwnd: HWND, app: &mut App, on: bool) {
    let Some(song) = chosen(hwnd, app).cloned() else {
        return no_song(hwnd, app);
    };
    let Some((handle, name)) = creator_of(&song) else {
        return refused(
            hwnd,
            app,
            "This is one of your own songs, or suno.com did not say whose it is. Follow and Unfollow work on other people's songs and on creators.",
        );
    };
    if needs_sign_in(hwnd, app) {
        return;
    }
    let g = Group {
        name: name.clone(),
        ..Group::default()
    };
    let doing = if on {
        format!("Following {name}, on suno.com.")
    } else {
        format!("Unfollowing {name}, on suno.com.")
    };
    act(hwnd, app, Task::Follow { handle, on }, &doing, g);
}

/// View, More songs from this page: the Discover page read again, scrolled
/// further, for more of its songs, such as a creator's older ones. The row
/// chosen stays chosen.
fn more_songs(hwnd: HWND, app: &mut App) {
    let View::Web(path, _) = &app.view else {
        return refused(
            hwnd,
            app,
            "More songs works in Discover, such as on a creator's songs. Your own lists already hold all their songs.",
        );
    };
    if app.fetching {
        return say(
            hwnd,
            "Already fetching. It will be said when the list has arrived.",
        );
    }
    let base = web_base(path).to_string();
    if base == "following" {
        return refused(hwnd, app, "Creators you follow already lists them all.");
    }
    let rounds = app
        .web_more
        .get(&base)
        .copied()
        .unwrap_or(first_rounds(&base))
        + 5;
    app.web_more.insert(base.clone(), rounds);
    let had = app.web_cache.get(&base).map_or(app.songs.len(), Vec::len);
    app.more_from = Some((base.clone(), had));
    app.web_cache.remove(&base);
    // On the last row, the row before it is kept, so Down Arrow goes on
    // into what came.
    app.keep = match chosen_index(hwnd) {
        Some(i) if app.songs.get(i).is_some_and(more_row) => {
            i.checked_sub(1).map(|j| app.songs[j].id.clone())
        }
        Some(i) => app.songs.get(i).map(|s| s.id.clone()),
        None => None,
    };
    // The same list: what is shown stays until the rest has come.
    show_view(hwnd, app, app.view.clone(), true);
}

/// The song a comment is read or written on: a real song, not a creator
/// or a playlist row, nor one in the trash.
fn comment_song(hwnd: HWND, app: &mut App) -> Option<Song> {
    let Some(song) = chosen(hwnd, app).cloned() else {
        no_song(hwnd, app);
        return None;
    };
    if not_a_song(&song) || app.view == View::Trash {
        refused(
            hwnd,
            app,
            "Comments are on songs. Choose a song, not a creator, a playlist or something in the trash.",
        );
        return None;
    }
    Some(song)
}

/// Song, Comments on this song, Read the comments: read from the song's
/// page on suno.com, most liked first, and shown in a window to read with
/// the arrows (log entry 20, Q2).
fn comments(hwnd: HWND, app: &mut App) {
    let Some(song) = comment_song(hwnd, app) else {
        return;
    };
    let name = suno::title_of(&song);
    let g = Group {
        id: song.id.clone(),
        name: name.clone(),
        ..Group::default()
    };
    act(
        hwnd,
        app,
        Task::Comments {
            id: song.id,
            more: 4,
        },
        &format!("Fetching the comments on {name} from suno.com."),
        g,
    );
}

/// Song, Comments on this song, Write a comment: the comments window, as
/// for reading, with focus in its box to write in.
fn write_comment(hwnd: HWND, app: &mut App) {
    if comment_song(hwnd, app).is_none() {
        return;
    }
    app.write_next = true;
    comments(hwnd, app);
}

/// Song, Edit the song's text: fetched first, as the list may not hold its
/// lyrics, then shown to change.
fn edit_song(hwnd: HWND, app: &mut App) {
    let Some(song) = chosen(hwnd, app).cloned() else {
        return no_song(hwnd, app);
    };
    if not_a_song(&song) || app.view == View::Trash {
        return refused(
            hwnd,
            app,
            "Only your own songs can be edited, and not in the trash. Restore it first.",
        );
    }
    if needs_sign_in(hwnd, app) {
        return;
    }
    set_text(
        hwnd,
        IDC_STATUS,
        &format!("Fetching the text of {}.", suno::title_of(&song)),
    );
    send(app, Command::EditSong { id: song.id });
}

/// Account, Notifications: read from suno.com's notifications page, and
/// shown in a window to read with the arrows.
fn notifications(hwnd: HWND, app: &mut App) {
    if needs_sign_in(hwnd, app) {
        return;
    }
    act(
        hwnd,
        app,
        Task::Notifications,
        "Fetching your notifications from suno.com.",
        Group {
            id: "notifications".into(),
            name: "Notifications".into(),
            ..Group::default()
        },
    );
}

/// The notifications read from suno.com, as text: who did what, and when.
/// With none understood, the page's own lines.
fn notifications_text(found: &serde_json::Value) -> (usize, String) {
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().trim().to_string();
    let items = found["items"].as_array().cloned().unwrap_or_default();
    let lines: Vec<String> = found["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .map(text)
        .filter(|l| !l.is_empty())
        .collect();
    if items.is_empty() {
        if lines.is_empty()
            || lines
                .iter()
                .any(|l| l.to_lowercase().starts_with("no notifications"))
        {
            return (0, "No notifications here yet.".into());
        }
        return (lines.len(), lines.join("\n"));
    }
    let mut out = vec![match items.len() {
        1 => "1 notification, newest first.".to_string(),
        n => format!("{n} notifications, newest first."),
    }];
    for n in &items {
        let kind = text(&n["kind"]).to_lowercase();
        let who = text(&n["who"]);
        let what = text(&n["what"]);
        let others = n["others"].as_i64().unwrap_or(0);
        let mut line = if who.is_empty() {
            "Someone".to_string()
        } else {
            who
        };
        if others > 1 {
            line.push_str(&format!(" and {} others", others - 1));
        }
        let quoted = if what.is_empty() {
            "your song".to_string()
        } else {
            format!("\"{what}\"")
        };
        line.push(' ');
        line.push_str(&if kind.contains("follow") {
            "followed you".to_string()
        } else if kind.contains("comment") || kind.contains("repl") {
            format!("commented on {quoted}")
        } else if kind.contains("like") {
            format!("liked {quoted}")
        } else if kind.contains("save") || kind.contains("playlist") {
            format!("saved {quoted}")
        } else if kind.contains("remix") || kind.contains("cover") {
            format!("remixed {quoted}")
        } else if kind.contains("publish") || kind.contains("release") {
            format!("released {quoted}")
        } else if kind.is_empty() {
            quoted
        } else {
            format!("{}: {quoted}", kind.replace('_', " "))
        });
        let d = suno::date(&text(&n["when"]));
        if !d.is_empty() {
            line.push_str(&format!(", {d}"));
        }
        line.push('.');
        let said = text(&n["text"]);
        if !said.is_empty() && said != what {
            line.push_str(&format!(" \"{said}\""));
        }
        out.push(line);
    }
    if !lines.is_empty() {
        out.push(String::new());
        out.push("As suno.com's page words them:".into());
        out.extend(lines);
    }
    (items.len(), out.join("\n"))
}

/// The comments read from a song's page, as text to read line by line:
/// who, when, where in the song, how many likes, then the words, and the
/// replies under each.
fn comments_text(found: &serde_json::Value, more: bool) -> String {
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().trim().to_string();
    let head = |c: &serde_json::Value| {
        let who = text(&c["who"]);
        let handle = text(&c["handle"]);
        let mut parts = vec![if handle.is_empty() || handle == who {
            who
        } else {
            format!("{who} (@{handle})")
        }];
        let d = suno::date(&text(&c["when"]));
        if !d.is_empty() {
            parts.push(d);
        }
        if let Some(at) = c["at"].as_f64().filter(|a| *a >= 0.0) {
            let s = at as u64;
            parts.push(format!("at {}:{:02} in the song", s / 60, s % 60));
        }
        match c["likes"].as_i64().unwrap_or(0) {
            0 => {}
            1 => parts.push("1 like".into()),
            n => parts.push(format!("{n} likes")),
        }
        parts.join(", ")
    };
    let all = found.as_array().cloned().unwrap_or_default();
    if all.is_empty() {
        return "No comments yet.".into();
    }
    let mut out = vec![format!(
        "{} comments, most liked first.{}",
        all.len(),
        if more {
            " suno.com has more than these."
        } else {
            ""
        }
    )];
    for c in &all {
        out.push(String::new());
        out.push(format!("{}:", head(c)));
        out.push(text(&c["text"]));
        for r in c["replies"].as_array().into_iter().flatten() {
            out.push(format!("    Reply from {}: {}", head(r), text(&r["text"])));
        }
        match c["more_replies"].as_i64().unwrap_or(0) {
            0 => {}
            1 => out.push("    1 more reply, on suno.com.".into()),
            n => out.push(format!("    {n} more replies, on suno.com.")),
        }
    }
    out.join("\n")
}

/// How many times a Discover page is scrolled at first: a creator's songs
/// come 20 at a time, so about a hundred.
fn first_rounds(base: &str) -> u32 {
    if base.starts_with("/@") { 4 } else { 2 }
}

/// View, Find on suno.com: songs, creators and playlists by anyone.
fn find_all(hwnd: HWND, app: &mut App) {
    if needs_sign_in(hwnd, app) {
        return;
    }
    fn check(words: &str) -> Option<String> {
        match words.trim().chars().count() {
            0 => Some(
                "Type what to find, such as a style, a mood or a creator's name, then press Enter."
                    .into(),
            ),
            n if n > 200 => Some(format!(
                "That is {n} characters; make it shorter than 200, then press Enter."
            )),
            _ => None,
        }
    }
    let asked = crate::namebox::ask(
        hwnd,
        "Find on suno.com - BlisStudio",
        "&Find songs, creators and playlists by anyone, such as jazz piano:",
        "",
        check,
    );
    focus(hwnd, IDC_LIST);
    let Some(words) = asked.map(|w| w.trim().to_string()) else {
        return say(hwnd, "Nothing found, as nothing was asked.");
    };
    let path = format!("/search?q={}", percent(&words));
    open_discovered(
        hwnd,
        app,
        View::Web(path, format!("Found on suno.com: {words}")),
    );
}

/// Words for a page's address: letters, digits and "-_.~" as they are,
/// everything else as %XX of its UTF-8.
fn percent(words: &str) -> String {
    let mut out = String::new();
    for b in words.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// What is in the trash has been read from suno.com: shown, if the Trash is
/// still the list wanted.
fn trash_arrived(hwnd: HWND, app: &mut App, found: &serde_json::Value, partial: bool) {
    app.fetching = false;
    if app.view != View::Trash {
        return;
    }
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    app.songs = found
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| {
            let playlist = x["kind"] == "playlist";
            let id = text(&x["id"]);
            Song {
                song_url: if playlist {
                    format!("https://suno.com/playlist/{id}")
                } else {
                    String::new()
                },
                id,
                title: text(&x["title"]),
                style: text(&x["style"]),
                status: if playlist {
                    "playlist".into()
                } else {
                    String::new()
                },
                ..Song::default()
            }
        })
        .filter(|s| !s.id.is_empty())
        .collect();
    fill_list(hwnd, app, true);
    let songs = app.songs.iter().filter(|s| s.status != "playlist").count();
    let playlists = app.songs.len() - songs;
    let count = |n: usize, one: &str, many: &str| match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    };
    let said = match (songs, playlists) {
        (0, 0) => "The trash is empty.".to_string(),
        (s, 0) => format!("Trash: {}.", count(s, "song", "songs")),
        (0, p) => format!("Trash: {}.", count(p, "playlist", "playlists")),
        (s, p) => format!(
            "Trash: {} and {}.",
            count(s, "song", "songs"),
            count(p, "playlist", "playlists")
        ),
    };
    play(app, Sound::Finished);
    let more = if partial {
        " suno.com may hold more than these, as it stopped sending them. F5 fetches the trash again."
    } else {
        ""
    };
    say(
        hwnd,
        &format!("{said}{more} Song, Restore from the trash, puts one back."),
    );
}

/// A song or playlist has left the list: its line goes. Focus stays on the
/// song it is on, wherever that now is, or goes to the next if it was this
/// one; the other songs chosen stay chosen.
fn remove_row(hwnd: HWND, app: &mut App, id: &str) {
    let Some(at) = app.songs.iter().position(|s| s.id == id) else {
        return;
    };
    app.songs.remove(at);
    if app.shown_ids.get(at).map(String::as_str) != Some(id) {
        return fill_list(hwnd, app, false);
    }
    app.shown.remove(at);
    app.shown_ids.remove(at);
    let lb = list(hwnd);
    let caret = chosen_index(hwnd).unwrap_or(0);
    unsafe {
        SendMessageW(lb, LB_DELETESTRING, Some(WPARAM(at)), None);
    }
    if app.songs.is_empty() {
        return;
    }
    let to = if at < caret { caret - 1 } else { caret }.min(app.songs.len() - 1);
    if selected_rows(lb).is_empty() {
        select_only(lb, to);
    } else {
        unsafe { put_caret(lb, to) };
    }
}

/// The publish item's words for the song: what choosing it does.
fn public_words(song: &Song) -> &'static str {
    if song.visibility == "public" {
        "Make private, &unpublish"
    } else {
        "Make p&ublic..."
    }
}

/// A playlist in the trash, shown in the Trash among songs.
fn trashed_playlist(song: &Song) -> bool {
    song.status == "playlist"
}

const IN_TRASH: &str = "This is in the trash. Song, Restore from the trash, puts it back first.";

/// Publishes the song with the focus, after asking, or makes it private
/// again, and only that one, as it reaches other people: through Suno's connection for apps.
fn publish_song(hwnd: HWND, app: &mut App) {
    let Some(song) = chosen(hwnd, app).cloned() else {
        return no_song(hwnd, app);
    };
    if app.view == View::Trash {
        return refused(hwnd, app, IN_TRASH);
    }
    if others(&song) {
        return refused(
            hwnd,
            app,
            "Only your own songs can be made public or private.",
        );
    }
    let public = song.visibility != "public";
    let title = suno::title_of(&song);
    if public
        && !message::ask(
            hwnd,
            &format!(
                "Publish {title}? Anyone will be able to find it on your profile and in search on suno.com."
            ),
            "&Publish",
            "&Keep it private",
            false,
        )
    {
        return say(hwnd, &format!("{title} stays private."));
    }
    // The song asked about, whatever else is chosen.
    if !needs_sign_in(hwnd, app) {
        change_one(app, Change::Visibility(public), song, Vec::new());
    }
}

/// Moves the chosen songs to the trash on suno.com, after asking. They are
/// taken from the list before the question: it may change meanwhile.
fn trash_song(hwnd: HWND, app: &mut App) {
    let all = chosen_songs(hwnd, app);
    let Some(song) = all.first().cloned() else {
        return no_song(hwnd, app);
    };
    if app.view == View::Trash {
        return refused(
            hwnd,
            app,
            "This is already in the trash. Song, Restore from the trash, puts it back.",
        );
    }
    if needs_sign_in(hwnd, app) {
        return;
    }
    if all.len() > 1 {
        let n = all.len();
        if !message::ask(
            hwnd,
            &format!(
                "Move these {n} songs to the trash on suno.com? The Trash, in the Show tree, can restore them."
            ),
            "&Move to trash",
            "&Keep them",
            true,
        ) {
            return say(hwnd, "Nothing moved to the trash.");
        }
        say(
            hwnd,
            &format!(
                "Moving {n} songs to the trash, on suno.com, one after another. You will hear as each goes."
            ),
        );
        let items: Vec<(Task, Group, String)> = all
            .iter()
            .map(|s| {
                (
                    Task::TrashSong { id: s.id.clone() },
                    Group {
                        id: s.id.clone(),
                        name: suno::title_of(s),
                        ..Group::default()
                    },
                    String::new(),
                )
            })
            .collect();
        return act_many(hwnd, app, items);
    }
    let title = suno::title_of(&song);
    if !message::ask(
        hwnd,
        &format!(
            "Move {title} to the trash on suno.com? The Trash, in the Show tree, can restore it."
        ),
        "&Move to trash",
        "&Keep it",
        true,
    ) {
        return say(hwnd, "Nothing moved to the trash.");
    }
    let doing = format!("Moving {title} to the trash, on suno.com.");
    let g = Group {
        id: song.id.clone(),
        name: title,
        ..Group::default()
    };
    act(hwnd, app, Task::TrashSong { id: song.id }, &doing, g);
}

/// Puts the chosen song or playlist back from the trash.
fn restore(hwnd: HWND, app: &mut App) {
    let all = chosen_all(hwnd, app);
    let Some(&first) = all.first() else {
        return no_song(hwnd, app);
    };
    let song = app.songs[first].clone();
    if app.view != View::Trash {
        return refused(
            hwnd,
            app,
            "This is not in the trash. Choose Trash in the Show tree to see what is.",
        );
    }
    if all.len() > 1 {
        say(
            hwnd,
            &format!(
                "Restoring {} from the trash, on suno.com, one after another. You will hear as each comes back.",
                all.len()
            ),
        );
        let items: Vec<(Task, Group, String)> = all
            .iter()
            .map(|&i| {
                let s = &app.songs[i];
                let task = if trashed_playlist(s) {
                    Task::RecoverPlaylist { id: s.id.clone() }
                } else {
                    Task::RestoreSong {
                        id: s.id.clone(),
                        title: s.title.clone(),
                    }
                };
                (
                    task,
                    Group {
                        id: s.id.clone(),
                        name: suno::title_of(s),
                        ..Group::default()
                    },
                    String::new(),
                )
            })
            .collect();
        return act_many(hwnd, app, items);
    }
    let title = suno::title_of(&song);
    let (task, doing) = if trashed_playlist(&song) {
        (
            Task::RecoverPlaylist {
                id: song.id.clone(),
            },
            format!("Restoring the playlist {title}, on suno.com."),
        )
    } else {
        (
            Task::RestoreSong {
                id: song.id.clone(),
                title: song.title.clone(),
            },
            format!("Restoring {title}, on suno.com."),
        )
    };
    let g = Group {
        id: song.id,
        name: title,
        ..Group::default()
    };
    act(hwnd, app, task, &doing, g);
}

/// Deletes the chosen song or playlist in the trash for good, after asking,
/// with Keep it as the default.
fn purge(hwnd: HWND, app: &mut App) {
    let Some(song) = chosen(hwnd, app).cloned() else {
        return no_song(hwnd, app);
    };
    // As it cannot be undone, one song at a time: the one with the focus.
    if chosen_all(hwnd, app).len() > 1 {
        return refused(
            hwnd,
            app,
            "Delete permanently works on one song at a time, as it cannot be undone. Press Ctrl+Space or an arrow key to choose one song, then try again.",
        );
    }
    if app.view != View::Trash {
        return refused(
            hwnd,
            app,
            "Only what is in the trash can be deleted permanently. Song, Move to trash, puts a song there first.",
        );
    }
    if needs_sign_in(hwnd, app) {
        return;
    }
    let title = suno::title_of(&song);
    let playlist = trashed_playlist(&song);
    if playlist {
        // Its trash page has no Delete permanently for playlists, and its
        // menu offers only Recover playlist (milestone 4d test).
        return refused(
            hwnd,
            app,
            &format!(
                "suno.com cannot delete a playlist permanently, only songs. {title} stays in the trash, where Song, Restore from the trash, can put it back."
            ),
        );
    }
    let what = if playlist {
        format!("the playlist {title}")
    } else {
        title.clone()
    };
    if !message::ask(
        hwnd,
        &format!("Delete {what} permanently? It cannot be restored afterwards."),
        "&Delete permanently",
        "&Keep it",
        false,
    ) {
        return say(hwnd, &format!("{title} stays in the trash."));
    }
    let doing = format!("Deleting {what} permanently, on suno.com.");
    let g = Group {
        id: song.id.clone(),
        name: title,
        ..Group::default()
    };
    act(
        hwnd,
        app,
        Task::Purge {
            id: song.id,
            playlist,
        },
        &doing,
        g,
    );
}

/// The Show tree's context menu: the Library items, for the playlist or
/// workspace chosen.
fn tree_menu(hwnd: HWND, app: &mut App, at: LPARAM) {
    let tv = tree(hwnd);
    let (x, y) = (
        (at.0 & 0xFFFF) as i16 as i32,
        ((at.0 >> 16) & 0xFFFF) as i16 as i32,
    );
    let mut point = POINT { x, y };
    unsafe {
        if (x, y) == (-1, -1) {
            // From the keyboard: under the chosen item. TVM_GETITEMRECT is
            // given the item in the rectangle's place.
            let mut r = RECT::default();
            *(&mut r as *mut RECT as *mut isize) = selected_item(tv).0;
            SendMessageW(
                tv,
                TVM_GETITEMRECT,
                Some(WPARAM(1)),
                Some(LPARAM(&mut r as *mut RECT as isize)),
            );
            point = POINT {
                x: r.left + 8,
                y: r.bottom,
            };
            let _ = ClientToScreen(tv, &mut point);
        } else {
            // A right click chooses the item under it first.
            let mut hit = TVHITTESTINFO {
                pt: point,
                ..Default::default()
            };
            let _ = ScreenToClient(tv, &mut hit.pt);
            let h = SendMessageW(
                tv,
                TVM_HITTEST,
                None,
                Some(LPARAM(&mut hit as *mut TVHITTESTINFO as isize)),
            )
            .0;
            if h != 0 {
                SendMessageW(
                    tv,
                    TVM_SELECTITEM,
                    Some(WPARAM(TVGN_CARET as usize)),
                    Some(LPARAM(h)),
                );
            }
        }
    }
    let target = group_target(hwnd, app);
    let close = closable(hwnd, app);
    if target.is_none() && close.is_none() {
        return refused(hwnd, app, NO_GROUP);
    }
    let id = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        for (id, text, applies) in group_items(target.as_ref(), close.as_ref()) {
            // Only what applies: a context menu is made for the moment.
            if applies {
                let t = wide(&text);
                let _ = AppendMenuW(menu, MF_STRING, id as usize, PCWSTR(t.as_ptr()));
            }
        }
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            None,
            hwnd,
            None,
        )
        .0;
        let _ = DestroyMenu(menu);
        id
    };
    if id != 0 {
        command(hwnd, app, id);
    }
}

/// A name Suno will take for a playlist or workspace, or what is wrong.
fn check_group_name(name: &str) -> Option<String> {
    match name.trim().chars().count() {
        0 => Some("Type a name, then press Enter.".into()),
        n if n > 100 => Some(format!(
            "That is {n} characters; Suno takes names of up to 100. Make it shorter, then press Enter."
        )),
        _ => None,
    }
}

/// Asks the worker to make `change` to the chosen songs.
fn change(hwnd: HWND, app: &mut App, change: Change) {
    let songs = chosen_songs(hwnd, app);
    if songs.is_empty() {
        return no_song(hwnd, app);
    }
    change_these(hwnd, app, change, songs);
}

/// Asks the worker to make `change` to `songs`, leaving out any row that is
/// not a song, such as a creator.
fn change_these(hwnd: HWND, app: &mut App, change: Change, mut songs: Vec<Song>) {
    songs.retain(|s| !not_a_song(s));
    if songs.is_empty() {
        return refused(
            hwnd,
            app,
            "This is not a song, so it cannot go into a playlist or workspace. Choose a song first.",
        );
    }
    if needs_sign_in(hwnd, app) {
        return;
    }
    if songs.len() > 1 {
        say(hwnd, &format!("Changing {} songs.", songs.len()));
    }
    // A new playlist or workspace is made once, with every song put in it.
    if matches!(change, Change::NewPlaylist(_) | Change::NewWorkspace(_)) {
        let song = songs.remove(0);
        let also = songs
            .iter()
            .map(|s| (s.id.clone(), suno::title_of(s)))
            .collect();
        return change_one(app, change, song, also);
    }
    for song in songs {
        change_one(app, change.clone(), song, Vec::new());
    }
}

/// Sends one song's change to the worker.
fn change_one(app: &mut App, change: Change, song: Song, also: Vec<(String, String)>) {
    // Out of the playlist or workspace shown, the song leaves the list.
    let leaves = matches!(
        (&change, &app.view),
        (Change::RemoveFromPlaylist(_) | Change::OutOfWorkspace(_), _)
            | (
                Change::MoveToWorkspace(_) | Change::NewWorkspace(_),
                View::Workspace(..)
            )
    );
    if !matches!(change, Change::Visibility(_)) {
        left_changed(app, |v| {
            matches!(v, View::Playlist(..) | View::Workspace(..))
        });
    }
    send(
        app,
        Command::Change {
            change,
            title: suno::title_of(&song),
            id: song.id,
            list: app.list,
            leaves,
            also,
        },
    );
}

/// Fills a submenu with `groups`, numbered from `base`, then a separator and
/// the item that makes a new one. The one shown now (`skip`) is left out.
fn fill_groups(
    menu: HMENU,
    groups: &[Group],
    skip: Option<&str>,
    base: i32,
    new: (i32, &str),
) -> Vec<Group> {
    let offered: Vec<Group> = groups
        .iter()
        .filter(|g| Some(g.id.as_str()) != skip)
        .take(MOST_IN_MENU as usize)
        .cloned()
        .collect();
    unsafe {
        while GetMenuItemCount(Some(menu)) > 0 {
            let _ = DeleteMenu(menu, 0, MF_BYPOSITION);
        }
        for (i, g) in offered.iter().enumerate() {
            // An ampersand in a name is a letter key in a menu; doubled, it
            // is just an ampersand.
            let t = wide(&g.name.replace('&', "&&"));
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                (base + i as i32) as usize,
                PCWSTR(t.as_ptr()),
            );
        }
        if !offered.is_empty() {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        }
        let t = wide(new.1);
        let _ = AppendMenuW(menu, MF_STRING, new.0 as usize, PCWSTR(t.as_ptr()));
    }
    offered
}

/// The submenu of `menu` that holds command `id`, at any depth below it.
fn submenu_with(menu: HMENU, id: i32) -> Option<HMENU> {
    unsafe {
        for i in 0..GetMenuItemCount(Some(menu)).max(0) {
            let sub = GetSubMenu(menu, i);
            if sub.is_invalid() {
                continue;
            }
            if (0..GetMenuItemCount(Some(sub))).any(|j| GetMenuItemID(sub, j) == id as u32) {
                return Some(sub);
            }
            if let Some(found) = submenu_with(sub, id) {
                return Some(found);
            }
        }
    }
    None
}

/// The Add to playlist and Move to workspace submenus, filled afresh.
fn fill_group_menus(app: &mut App, playlists: HMENU, workspaces: HMENU) {
    let shown_playlist = match &app.view {
        View::Playlist(id, _) => Some(id.clone()),
        _ => None,
    };
    let shown_workspace = match &app.view {
        View::Workspace(id, _) => Some(id.clone()),
        _ => None,
    };
    app.menu_playlists = fill_groups(
        playlists,
        &app.playlists,
        shown_playlist.as_deref(),
        IDM_PLAYLISTS,
        (IDM_NEW_PLAYLIST, "&New playlist..."),
    );
    app.menu_workspaces = fill_groups(
        workspaces,
        &app.workspaces,
        shown_workspace.as_deref(),
        IDM_WORKSPACES,
        (IDM_NEW_WORKSPACE, "&New workspace..."),
    );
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
        start_sign_in(app);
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
    if crate::web::sign_in_suno(hwnd, url).is_ok() {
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

/// Development only, for trying out the website player unsigned and unheard
/// (with BLISSTUDIO_SILENT): `BLISSTUDIO_PROBE=website:<id>` opens the Play
/// window on that song, through suno.com, as BlisStudio starts.
///
/// `BLISSTUDIO_PROBE=sign-in` starts Suno's own sign-in instead, in the
/// internal browser, to see where focus lands in it.
fn probe_website(hwnd: HWND, app: &mut App) {
    // `voices`: the Your voices window, with made-up voices; nothing opens.
    if crate::dev_var("BLISSTUDIO_PROBE").is_ok_and(|v| v == "voices") {
        let made_up = |id: &str, name: &str, owned: bool| crate::voices::Voice {
            id: id.into(),
            name: name.into(),
            description: "A made-up voice.".into(),
            owned,
            public: !owned,
        };
        let pick = crate::voices::show(
            hwnd,
            &[
                made_up("v1", "Probe voice", true),
                made_up("v2", "Loved voice", false),
            ],
        );
        return say(hwnd, &format!("The probe chose {pick:?}; nothing opened."));
    }
    // `web-check`: whether the internal browser is signed in to suno.com,
    // said as streaming being turned on is. `forget`: the browser forgets
    // suno.com, as Sign out does; check it with `web-check` after.
    if let Ok(v) = crate::dev_var("BLISSTUDIO_PROBE")
        && (v == "web-check" || v == "forget")
    {
        app.cfg.play_through_website = true;
        if v == "forget" {
            return match crate::web::forget_suno(hwnd) {
                Ok(()) => say(hwnd, "The probe: the internal browser forgot suno.com."),
                Err(why) => say(hwnd, &why),
            };
        }
        if let Err(why) = crate::web::check(hwnd) {
            say(hwnd, &why);
        }
        return;
    }
    if crate::dev_var("BLISSTUDIO_PROBE").is_ok_and(|v| v == "sign-in") {
        return command(hwnd, app, IDM_SIGN_IN);
    }
    // `browse:<path>`: a Discover page, such as /explore, read without
    // BlisStudio's own sign-in, as Discover reads it.
    if let Ok(v) = crate::dev_var("BLISSTUDIO_PROBE")
        && let Some(path) = v.strip_prefix("browse:")
    {
        let view = View::Web(path.to_string(), "Probe page".into());
        app.discovered.push(view.clone());
        app.view = view;
        app.list += 1;
        app.fetching = true;
        fill_show(hwnd, app);
        let g = Group {
            id: path.to_string(),
            name: "Probe page".into(),
            ..Group::default()
        };
        return act(
            hwnd,
            app,
            Task::Browse {
                path: path.trim_start_matches("following:").to_string(),
                more: 2,
                following: path.starts_with("following:"),
            },
            "Fetching the probe page from suno.com.",
            g,
        );
    }
    // `act:<kind>:<id>:<old name>:<new name>`: one change on suno.com's own
    // page, as the Library menu makes it, without asking and without
    // BlisStudio's own sign-in. Kinds: rename-playlist, rename-workspace,
    // delete-playlist, delete-workspace, public, private. It changes the
    // user's account: development only.
    if let Ok(v) = crate::dev_var("BLISSTUDIO_PROBE")
        && let Some(rest) = v.strip_prefix("act:")
    {
        let parts: Vec<&str> = rest.splitn(4, ':').collect();
        let [kind, id, old, new] =
            [0, 1, 2, 3].map(|i| parts.get(i).copied().unwrap_or("").to_string());
        let task = match kind.as_str() {
            "rename-playlist" => Task::RenamePlaylist {
                id: id.clone(),
                name: new,
            },
            "rename-workspace" => Task::RenameWorkspace {
                id: id.clone(),
                old: old.clone(),
                name: new,
            },
            "delete-playlist" => Task::DeletePlaylist { id: id.clone() },
            "delete-workspace" => Task::DeleteWorkspace {
                id: id.clone(),
                old: old.clone(),
            },
            "trash" => {
                app.view = View::Trash;
                Task::ListTrash
            }
            "trash-song" => Task::TrashSong { id: id.clone() },
            "notifications" => Task::Notifications,
            // Only as a dry run: the words are typed, and nothing posted.
            "post-comment" if crate::dev_var("BLISSTUDIO_PROBE_DRY").is_ok() => Task::PostComment {
                id: id.clone(),
                text: new,
            },
            // Reads only: nothing is posted.
            "comments" => Task::Comments {
                id: id.clone(),
                more: 2,
            },
            "restore-song" => Task::RestoreSong {
                id: id.clone(),
                title: old.clone(),
            },
            "public" | "private" => Task::Visibility {
                id: id.clone(),
                public: kind == "public",
            },
            _ => return say(hwnd, "Unknown act probe."),
        };
        let g = Group {
            id,
            name: old,
            public: kind == "private",
            ..Group::default()
        };
        return act(hwnd, app, task, "Acting, for the probe.", g);
    }
    // `list`: made-up songs in the list, signed out, so that the probe can
    // try choosing several. Nothing is sent.
    if crate::dev_var("BLISSTUDIO_PROBE").is_ok_and(|v| v == "list") {
        app.songs = (1..=6)
            .map(|i| Song {
                id: format!("p{i}"),
                title: format!("Probe song {i}"),
                status: "complete".into(),
                duration: 30.0,
                ..Song::default()
            })
            .collect();
        fill_list(hwnd, app, true);
        focus(hwnd, IDC_LIST);
        return;
    }
    // `stems`: the Get stems window, sending nothing.
    if crate::dev_var("BLISSTUDIO_PROBE").is_ok_and(|v| v == "stems") {
        let _ = crate::extras::ask_stems(hwnd, "The probe's song", false, Some(true), Some(100));
        return;
    }
    // `stems-credit`: the question when stems need download credits,
    // answered by nobody: nothing is sent whatever the answer.
    if crate::dev_var("BLISSTUDIO_PROBE").is_ok_and(|v| v == "stems-credit") {
        let n = crate::message::choose(
            hwnd,
            "Download the 4 stems of The probe's song? Suno counts stems as downloads, and 4 of them need a download credit each. These are download credits, not song credits: you have 25.

There are two ways. Download The probe's song itself first, for 1 download credit, into your download folder: then all its stems are free. Or spend 4 download credits on the stems alone.",
            "&Download the song, 1 credit",
            "&Stems alone, 4 credits",
            "&Not now",
        );
        return say(hwnd, &format!("The probe's answer: {n}. Nothing sent."));
    }
    // `edit-song`: the Edit the song's text window, sending nothing.
    if crate::dev_var("BLISSTUDIO_PROBE").is_ok_and(|v| v == "edit-song") {
        let c = crate::songedit::ask(
            hwnd,
            "p1",
            "The probe's song",
            "[Verse]\nRain on the roof\nRain in my head",
        );
        return say(hwnd, &format!("The probe's changes: {c:?}. Nothing sent."));
    }
    // `stem-files`: Download the stems into a folder, sending nothing.
    if crate::dev_var("BLISSTUDIO_PROBE").is_ok_and(|v| v == "stem-files") {
        let _ = crate::extras::ask_stem_files(hwnd, "The probe's song", 4, true);
        return;
    }
    // `sound` or `speech`: their windows, sending nothing.
    if crate::dev_var("BLISSTUDIO_PROBE").is_ok_and(|v| v == "sound") {
        let _ = crate::extras::ask_effect(hwnd, Default::default(), Some(100));
        return;
    }
    if crate::dev_var("BLISSTUDIO_PROBE").is_ok_and(|v| v == "speech") {
        let voices = [Group {
            id: "v1".into(),
            name: "Probe voice".into(),
            ..Group::default()
        }];
        let _ = crate::extras::ask_speech(
            hwnd,
            Default::default(),
            &voices,
            &app.workspaces,
            None,
            Some(100),
        );
        return;
    }
    // `upload`: the Open window for audio, sending nothing.
    if crate::dev_var("BLISSTUDIO_PROBE").is_ok_and(|v| v == "upload") {
        let chosen = pick_audio(hwnd);
        return say(hwnd, &format!("The probe chose {chosen:?}; nothing sent."));
    }
    // `create` or `create-custom`: the Create window, sending nothing.
    if let Ok(v) = crate::dev_var("BLISSTUDIO_PROBE")
        && v.starts_with("create")
    {
        let start = crate::create::Request {
            custom: v == "create-custom",
            ..Default::default()
        };
        let _ = crate::create::ask(hwnd, &start, &probe_offer(), &app.workspaces, Some(100));
        return;
    }
    // `remix-cover`, `remix-extend`, `remix-mashup` or `remix-words`: the
    // Remix window for a made-up song, sending nothing.
    if let Some(kind) = crate::dev_var("BLISSTUDIO_PROBE")
        .ok()
        .and_then(|v| v.strip_prefix("remix-").map(str::to_string))
    {
        use crate::remix::{Kind, Remix, Source};
        let kind = match kind.as_str() {
            "extend" => Kind::Extend,
            "mashup" => Kind::Mashup,
            "words" => Kind::Words,
            _ => Kind::Cover,
        };
        let song = |id: &str, name: &str| Source {
            id: id.into(),
            name: name.into(),
            duration: 150.0,
            style: "warm jazz".into(),
        };
        let start = Remix {
            kind,
            source: song("p1", "The probe's song"),
            keep_lyrics: true,
            style: "warm jazz".into(),
            ..Default::default()
        };
        let others = [song("p2", "Another song"), song("p3", "A third song")];
        let _ = crate::remix::ask(
            hwnd,
            start,
            &others,
            &probe_offer(),
            &app.workspaces,
            Some(100),
        );
        return;
    }
    let Some(id) = crate::dev_var("BLISSTUDIO_PROBE")
        .ok()
        .and_then(|v| v.strip_prefix("website:").map(str::to_string))
    else {
        return;
    };
    // Ctrl+E opens the Extend window, for the probe to read; Create there
    // would spend credits.
    let extend = app.worker.clone().map(|w| {
        let song = Song {
            id: id.clone(),
            title: "The probe's song".into(),
            duration: 30.0,
            status: "complete".into(),
            ..Song::default()
        };
        extend_from_here(
            &w,
            &song,
            "The probe's song",
            std::rc::Rc::new(std::cell::RefCell::new(app.last_remix.clone())),
            probe_offer(),
            app.workspaces.clone(),
            Some(100),
        )
    });
    let mut listen = Listen {
        track: Track {
            id: id.clone(),
            source: Source::Website(id),
            name: "the probe's song".into(),
            has_next: false,
            has_previous: false,
            download: None,
            extend,
            like: None,
            bin: None,
            fresh: None,
            about: None,
        },
        // Every song starts at normal speed (milestone 2c test).
        speed: 1.0,
        play_next: false,
        step: None,
    };
    listen::show(hwnd, &mut listen);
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

/// Enter: the Play window for a song that can be played here; any other
/// opens on suno.com, without asking (CLAUDE.md, constraint 6).
/// Create, New song: the Create window, then the worker makes the songs.
fn create_song(hwnd: HWND, app: &mut App) {
    if needs_sign_in(hwnd, app) {
        return;
    }
    let start = app.last_request.clone();
    create_from(hwnd, app, start);
}

/// Create, Your voices: the list, then a voice's page on suno.com, or the
/// page for making a new one.
fn your_voices(hwnd: HWND, app: &mut App, list: &[crate::voices::Voice]) {
    let n = list.len();
    set_text(
        hwnd,
        IDC_STATUS,
        &match n {
            0 => "You have no voices yet.".to_string(),
            1 => "You have 1 voice.".to_string(),
            n => format!("You have {n} voices."),
        },
    );
    let pick = crate::voices::show(hwnd, list);
    focus(hwnd, IDC_LIST);
    match pick {
        Some(crate::voices::Pick::Open(v)) => match crate::voices::page(&v) {
            Some(url) if browse(&url) => {
                app.voices_stale = true;
                say(
                    hwnd,
                    &format!(
                        "Opening {} on suno.com in your browser. There, its Public switch makes it public or private, Favorite this Voice loves it, Create with Voice makes a song in it, and More actions offers Edit, Share and Move to trash.",
                        v.name
                    ),
                );
            }
            Some(_) => refused(hwnd, app, "Windows could not open your browser."),
            None => refused(
                hwnd,
                app,
                "Suno gave this voice an ID BlisStudio does not understand.",
            ),
        },
        Some(crate::voices::Pick::New) => command(hwnd, app, IDM_MAKE_VOICE),
        None => say(hwnd, "Closed your voices."),
    }
}

/// A made-up offer for the probes, with a voice and a custom model of
/// each, so their boxes can be checked.
fn probe_offer() -> crate::create::Offer {
    let made_up = |id: &str, name: &str| Group {
        id: id.into(),
        name: name.into(),
        ..Group::default()
    };
    crate::create::Offer {
        models: vec!["v6".into()],
        custom: vec![made_up("m1", "Probe model")],
        voices: vec![made_up("v1", "Probe voice")],
        home: None,
    }
}

/// What the Model and voice boxes offer.
fn offer(app: &App) -> crate::create::Offer {
    crate::create::Offer {
        models: app
            .usage
            .as_ref()
            .map(|u| u.models.clone())
            .unwrap_or_default(),
        custom: app.custom_models.clone(),
        voices: app.voices.clone(),
        home: home(app),
    }
}

/// The workspace shown, if one is: where new songs are wanted, most likely.
fn home(app: &App) -> Option<Group> {
    match &app.view {
        View::Workspace(id, name) => Some(Group {
            id: id.clone(),
            name: name.clone(),
            ..Group::default()
        }),
        _ => None,
    }
}

/// A window was closed without sending: `said`, and whether what was typed
/// in it is kept.
fn closed_unsent(hwnd: HWND, said: &str, draft: &str) {
    if crate::drafts::has(draft) {
        say(
            hwnd,
            &format!("{said} What you typed is kept for next time."),
        );
    } else {
        say(hwnd, said);
    }
}

/// The Create window, starting from `start`, then the worker makes the
/// songs. Nothing is spent until the user presses Create in it.
fn create_from(hwnd: HWND, app: &mut App, mut start: crate::create::Request) {
    let offer = offer(app);
    // A workspace shown now is where new songs are wanted, most likely.
    if let View::Workspace(id, name) = &app.view {
        start.workspace = Some(Group {
            id: id.clone(),
            name: name.clone(),
            ..Group::default()
        });
    }
    let credits = app.usage.as_ref().map(|u| u.credits);
    let key = start.draft_key();
    let asked = crate::create::ask(hwnd, &start, &offer, &app.workspaces, credits);
    focus(hwnd, IDC_LIST);
    match asked {
        Some(r) => {
            // The settings stay for the next song; the words are in the
            // draft, until these are made (test-milestone-16, step 19).
            app.last_request = crate::create::Request {
                again: None,
                ..r.without_words()
            };
            let draft = crate::drafts::ticket(&key);
            send(
                app,
                Command::Create {
                    request: Box::new(r),
                    draft,
                },
            );
        }
        None => {
            if crate::drafts::cleared() && start.again.is_none() {
                app.last_request = Default::default();
            }
            closed_unsent(hwnd, "No song created.", &key);
        }
    }
}

/// Create, Make this song again, with changes: the Create window, filled
/// in with the song's own title, lyrics, style and model, to change and
/// send. suno.com calls it "reuse prompt", which blind users found hard
/// there (log entry 23).
fn reuse(hwnd: HWND, app: &mut App) {
    let Some(i) = remix_source(hwnd, app) else {
        return;
    };
    let song = app.songs[i].clone();
    if needs_sign_in(hwnd, app) {
        return;
    }
    // Someone else's: Suno lets apps read only the user's own, so what
    // suno.com's page said is used.
    if others(&song) {
        return reuse_song(hwnd, app, &song);
    }
    set_text(
        hwnd,
        IDC_STATUS,
        &format!("Fetching the words and style of {}.", suno::title_of(&song)),
    );
    send(app, Command::Reuse { id: song.id });
}

/// The request to start from, to make `song` again.
fn reuse_request(
    song: &Song,
    models: &[String],
    last: &crate::create::Request,
) -> crate::create::Request {
    let lyrics = song.lyrics.trim().to_string();
    crate::create::Request {
        custom: true,
        title: song.title.trim().to_string(),
        instrumental: lyrics.is_empty(),
        lyrics,
        style: song.style.trim().to_string(),
        description: song.description.trim().to_string(),
        model: models.iter().find(|m| **m == song.model).cloned(),
        workspace: None,
        again: Some(song.id.clone()),
        ..last.clone()
    }
}

/// The Create window, filled in from `song`.
fn reuse_song(hwnd: HWND, app: &mut App, song: &Song) {
    let models = app
        .usage
        .as_ref()
        .map(|u| u.models.clone())
        .unwrap_or_default();
    let start = reuse_request(song, &models, &app.last_request);
    set_text(
        hwnd,
        IDC_STATUS,
        &format!(
            "Making {} again: its title, lyrics and style are filled in. Change what you like, then press Create.",
            suno::title_of(song)
        ),
    );
    create_from(hwnd, app, start);
}

/// The chosen song, if it can be made into another: refused, and None, if
/// it cannot.
fn remix_source(hwnd: HWND, app: &mut App) -> Option<usize> {
    let Some(i) = chosen_index(hwnd).filter(|&i| i < app.songs.len()) else {
        no_song(hwnd, app);
        return None;
    };
    if app.view == View::Trash {
        refused(hwnd, app, IN_TRASH);
        return None;
    }
    if not_a_song(&app.songs[i]) {
        refused(
            hwnd,
            app,
            "This is a creator or a playlist, not a song. Press Enter to see their songs, then choose one.",
        );
        return None;
    }
    if needs_sign_in(hwnd, app) {
        return None;
    }
    let song = &app.songs[i];
    let title = suno::title_of(song);
    let why = match song.status.as_str() {
        "submitted" | "queued" | "streaming" => Some(format!(
            "{title} is still being made. Suno can make something from it once it is finished."
        )),
        "error" => Some(format!(
            "Suno could not make {title}, so nothing can be made from it."
        )),
        _ => None,
    };
    if let Some(why) = why {
        refused(hwnd, app, &why);
        return None;
    }
    Some(i)
}

/// Create, Cover, Extend, Mash up or Edit with words: the Remix window for
/// the chosen song, then the worker makes the songs.
fn remix(hwnd: HWND, app: &mut App, kind: crate::remix::Kind) {
    use crate::remix::{Kind, Source};
    let Some(i) = remix_source(hwnd, app) else {
        return;
    };
    let names = song_names(&app.songs);
    let source = |j: usize| Source {
        id: app.songs[j].id.clone(),
        name: names[j].clone(),
        duration: app.songs[j].duration,
        style: app.songs[j].style.clone(),
    };
    let me = source(i);
    // Songs it can be mashed up with: the others here that are finished.
    let others: Vec<Source> = (0..app.songs.len())
        .filter(|&j| {
            j != i
                && !trashed_playlist(&app.songs[j])
                && !matches!(
                    app.songs[j].status.as_str(),
                    "submitted" | "queued" | "streaming" | "error"
                )
        })
        .map(source)
        .collect();
    if kind == Kind::Mashup && others.is_empty() {
        return refused(
            hwnd,
            app,
            "A mashup needs a second song, from this same list. Show a list with more songs, such as My songs, then try again.",
        );
    }
    let mut start = app.last_remix.carried();
    start.kind = kind;
    // The song's own style, to change or keep.
    if matches!(kind, Kind::Cover | Kind::Extend) {
        start.style = me.style.clone();
    }
    if matches!(kind, Kind::Cover | Kind::Mashup) && app.last_remix.source.id.is_empty() {
        // The first time: the song keeps its words, as on suno.com.
        start.keep_lyrics = true;
    }
    start.source = me;
    if let View::Workspace(id, name) = &app.view {
        start.workspace = Some(Group {
            id: id.clone(),
            name: name.clone(),
            ..Group::default()
        });
    }
    let offer = offer(app);
    let credits = app.usage.as_ref().map(|u| u.credits);
    let key = start.draft_key();
    let asked = crate::remix::ask(hwnd, start, &others, &offer, &app.workspaces, credits);
    focus(hwnd, IDC_LIST);
    match asked {
        Some(r) => {
            app.last_remix = r.clone();
            let draft = crate::drafts::ticket(&key);
            send(
                app,
                Command::Remix {
                    remix: Box::new(r),
                    draft,
                },
            );
        }
        None => {
            if crate::drafts::cleared() {
                app.last_remix = Default::default();
            }
            closed_unsent(hwnd, "Nothing made.", &key);
        }
    }
}

/// Create, Get the whole song: an extension joined with all it continues.
/// It is free, so nothing is asked.
fn whole_song(hwnd: HWND, app: &mut App) {
    let Some(i) = remix_source(hwnd, app) else {
        return;
    };
    let name = song_names(&app.songs).swap_remove(i);
    let id = app.songs[i].id.clone();
    send(app, Command::WholeSong { id, name });
}

/// Song, About the music: tempo, key, sections and what Suno hears.
fn about_music(hwnd: HWND, app: &mut App) {
    let Some(i) = remix_source(hwnd, app) else {
        return;
    };
    let name = song_names(&app.songs).swap_remove(i);
    let id = app.songs[i].id.clone();
    send(app, Command::Analysis { id, name });
}

/// Song, Ask Suno about this song: a question, answered by Suno's music
/// agent, which listens to the song.
fn ask_about(hwnd: HWND, app: &mut App) {
    let Some(i) = remix_source(hwnd, app) else {
        return;
    };
    let name = song_names(&app.songs).swap_remove(i);
    let id = app.songs[i].id.clone();
    let asked = question(hwnd, &name);
    focus(hwnd, IDC_LIST);
    match asked {
        Some(question) => send(app, Command::Ask { id, name, question }),
        None => say(hwnd, "Nothing asked."),
    }
}

/// The question for Ask Suno about this song, from a box over `owner`.
fn question(owner: HWND, name: &str) -> Option<String> {
    fn check(q: &str) -> Option<String> {
        match q.trim().chars().count() {
            0 => Some(
                "Type a question first, such as: what instruments are playing? Then press Enter."
                    .into(),
            ),
            n if n > 2000 => Some(format!(
                "Suno takes a question of up to 2000 letters, and this has {n}. Shorten it, then press Enter."
            )),
            _ => None,
        }
    }
    crate::namebox::ask(
        owner,
        &format!("Ask Suno about {name} - BlisStudio"),
        "&Question, such as: what instruments are playing, or how does the chorus build?",
        "",
        check,
    )
    .map(|q| q.trim().to_string())
}

/// Create, Get stems: the chosen song split into its parts, each a song.
fn stems(hwnd: HWND, app: &mut App) {
    let Some(i) = remix_source(hwnd, app) else {
        return;
    };
    let name = song_names(&app.songs).swap_remove(i);
    let id = app.songs[i].id.clone();
    let credits = app.usage.as_ref().map(|u| u.credits);
    let asked =
        crate::extras::ask_stems(hwnd, &name, app.last_twelve, app.last_stem_fetch, credits);
    focus(hwnd, IDC_LIST);
    match asked {
        Some((twelve, fetch)) => {
            app.last_twelve = twelve;
            app.last_stem_fetch = fetch;
            let folder = app.cfg.download_folder.clone();
            send(
                app,
                Command::Stems {
                    id,
                    name,
                    twelve,
                    fetch,
                    folder,
                },
            );
        }
        None => say(hwnd, "Nothing made."),
    }
}

/// Song, Download the stems into a folder: the stems BlisStudio made of the
/// chosen song, together in a folder, for a music program.
fn stem_files(hwnd: HWND, app: &mut App) {
    let Some(song) = chosen(hwnd, app).cloned() else {
        return no_song(hwnd, app);
    };
    if needs_sign_in(hwnd, app) {
        return;
    }
    let Some(set) = crate::stems::of(&song.id) else {
        let title = suno::title_of(&song);
        return refused(
            hwnd,
            app,
            &format!(
                "BlisStudio has not made stems of {title}. Create, Get stems makes them. Stems made on suno.com are in My songs, as songs."
            ),
        );
    };
    let wav = app.last_stem_fetch.unwrap_or(true);
    let asked = crate::extras::ask_stem_files(hwnd, &set.name, set.stems.len(), wav);
    focus(hwnd, IDC_LIST);
    match asked {
        Some(wav) => {
            app.last_stem_fetch = Some(wav);
            let folder = app.cfg.download_folder.clone();
            send(
                app,
                Command::StemFiles {
                    set,
                    wav,
                    folder,
                    spend: crate::worker::StemSpend::Nothing,
                },
            );
        }
        None => say(hwnd, "Nothing downloaded."),
    }
}

/// Song, Save as a MIDI file: Suno transcribes the song's notes, for 10 song
/// credits, once; the file goes to the download folder.
fn midi(hwnd: HWND, app: &mut App) {
    let Some(i) = remix_source(hwnd, app) else {
        return;
    };
    let name = song_names(&app.songs).swap_remove(i);
    let id = app.songs[i].id.clone();
    let text = format!(
        "Save {name} as a MIDI file, its notes for music software? Suno transcribes it for 10 song credits, or for nothing if it was transcribed before. Suno does this only on its Premier plan, and says so on others."
    );
    let go = message::ask(hwnd, &text, "&Transcribe", "&Not now", false);
    focus(hwnd, IDC_LIST);
    if !go {
        return say(hwnd, "Nothing transcribed.");
    }
    let folder = std::path::PathBuf::from(&app.cfg.download_folder);
    send(app, Command::Midi { id, name, folder });
}

/// Create, New song from a MIDI file: a .mid file chosen, an optional
/// description, then Suno writes a song that plays it.
fn from_midi(hwnd: HWND, app: &mut App) {
    if needs_sign_in(hwnd, app) {
        return;
    }
    let chosen = pick_file(
        hwnd,
        "New song from a MIDI file - BlisStudio",
        "&Choose",
        ("MIDI files", "*.mid;*.midi"),
    );
    focus(hwnd, IDC_LIST);
    let Some(path) = chosen else {
        return say(hwnd, "Nothing made.");
    };
    let label = "&Describe the song, such as a synthwave track that plays my melody, or leave it blank for Suno to decide. Suno makes two songs, from your song credits:";
    let Some(description) = crate::namebox::ask(
        hwnd,
        "New song from a MIDI file - BlisStudio",
        label,
        "",
        |_| None,
    ) else {
        focus(hwnd, IDC_LIST);
        return say(hwnd, "Nothing made.");
    };
    focus(hwnd, IDC_LIST);
    send(app, Command::FromMidi { path, description });
}

/// Create, Sound effect: two short sounds from a description.
fn effect(hwnd: HWND, app: &mut App) {
    if needs_sign_in(hwnd, app) {
        return;
    }
    let credits = app.usage.as_ref().map(|u| u.credits);
    let asked = crate::extras::ask_effect(hwnd, app.last_effect.clone(), credits);
    focus(hwnd, IDC_LIST);
    match asked {
        Some(e) => {
            app.last_effect = crate::extras::Effect {
                description: String::new(),
                title: String::new(),
                ..e.clone()
            };
            let draft = crate::drafts::ticket(crate::extras::EFFECT_DRAFT);
            send(
                app,
                Command::Effect {
                    effect: Box::new(e),
                    draft,
                },
            );
        }
        None => {
            if crate::drafts::cleared() {
                app.last_effect = Default::default();
            }
            closed_unsent(hwnd, "Nothing made.", crate::extras::EFFECT_DRAFT);
        }
    }
}

/// Create, Speech: spoken words, in a voice.
fn speech(hwnd: HWND, app: &mut App) {
    if needs_sign_in(hwnd, app) {
        return;
    }
    let credits = app.usage.as_ref().map(|u| u.credits);
    let mut start = app.last_speech.carried();
    if start.workspace.is_none()
        && let View::Workspace(id, name) = &app.view
    {
        start.workspace = Some(Group {
            id: id.clone(),
            name: name.clone(),
            ..Group::default()
        });
    }
    let asked = crate::extras::ask_speech(
        hwnd,
        start,
        &app.voices,
        &app.workspaces,
        home(app),
        credits,
    );
    focus(hwnd, IDC_LIST);
    match asked {
        Some(s) => {
            app.last_speech = s.clone();
            let draft = crate::drafts::ticket(crate::extras::SPEECH_DRAFT);
            send(
                app,
                Command::Speech {
                    speech: Box::new(s),
                    draft,
                },
            );
        }
        None => {
            if crate::drafts::cleared() {
                app.last_speech = Default::default();
            } else if crate::drafts::emptied() {
                app.last_speech.style.clear();
                app.last_speech.avoid.clear();
            }
            closed_unsent(hwnd, "Nothing made.", crate::extras::SPEECH_DRAFT);
        }
    }
}

/// Create, Upload your own audio: a file chosen, then sent to Suno, where it
/// becomes a song like any other, to cover, extend or mash up.
fn upload(hwnd: HWND, app: &mut App) {
    if needs_sign_in(hwnd, app) {
        return;
    }
    let chosen = pick_audio(hwnd);
    focus(hwnd, IDC_LIST);
    let Some(path) = chosen else {
        return say(hwnd, "Nothing sent.");
    };
    let title = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "your audio".into());
    send(app, Command::Upload { path, title });
}

/// Windows' own Open window, for an audio file: its path, or None if
/// cancelled.
fn pick_audio(owner: HWND) -> Option<std::path::PathBuf> {
    pick_file(
        owner,
        "Upload your own audio - BlisStudio",
        "&Upload",
        (
            "Audio files",
            "*.mp3;*.wav;*.m4a;*.aac;*.flac;*.ogg;*.opus;*.webm;*.wma;*.aif;*.aiff",
        ),
    )
}

/// Windows' own Open window, titled `title`, with `button` for Open and
/// `kind` (a name and its patterns) as the first type: the path chosen, or
/// None if cancelled.
fn pick_file(
    owner: HWND,
    title: &str,
    button: &str,
    kind: (&str, &str),
) -> Option<std::path::PathBuf> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
    };
    let names = [wide(kind.0), wide(kind.1), wide("All files"), wide("*.*")];
    let types = [
        COMDLG_FILTERSPEC {
            pszName: PCWSTR(names[0].as_ptr()),
            pszSpec: PCWSTR(names[1].as_ptr()),
        },
        COMDLG_FILTERSPEC {
            pszName: PCWSTR(names[2].as_ptr()),
            pszSpec: PCWSTR(names[3].as_ptr()),
        },
    ];
    unsafe {
        let d: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetFileTypes(&types).ok()?;
        d.SetTitle(&HSTRING::from(title)).ok()?;
        d.SetOkButtonLabel(&HSTRING::from(button)).ok()?;
        let options = d.GetOptions().ok()?;
        d.SetOptions(options | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)
            .ok()?;
        d.Show(Some(owner)).ok()?;
        let item = d.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        path.map(std::path::PathBuf::from)
    }
}

/// The songs that can be heard.
fn ready_of(songs: &[Song]) -> Vec<Song> {
    songs
        .iter()
        .filter(|s| matches!(s.status.as_str(), "streaming" | "complete"))
        .cloned()
        .collect()
}

/// What is said of new songs: which are ready, and any that failed, or why
/// none could be made.
fn made_words(songs: &[Song], what: &str) -> (Sound, String) {
    let ready = ready_of(songs);
    // Suno's reason, such as "Prompt likely malformed" for speech whose
    // words Suno was to write (log entry 16).
    let why = songs
        .iter()
        .map(|s| s.error.trim())
        .find(|e| !e.is_empty())
        .map(|e| {
            if e.contains("not found") {
                " Suno dropped them. A song from a MIDI file is dropped when its notes match a known work, which Suno checks for; nothing is charged for that.".to_string()
            } else {
                format!(" Suno said: {e}. Try again with other words.")
            }
        });
    if ready.is_empty() {
        let why = why.unwrap_or_else(|| {
            " Suno may be taking too long: Refresh, with F5, shows them if they come later.".into()
        });
        return (Sound::Refused, format!("Suno could not make {what}.{why}"));
    }
    let names = song_names(&ready);
    let list = match names.as_slice() {
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        // Twelve stems make 24 songs: their names would take a minute to hear.
        more if more.len() > 4 => format!("{what}, {} in all, from {}", more.len(), more[0]),
        more => more.join(", "),
    };
    let failed = songs.iter().filter(|s| s.status == "error").count();
    let failed = match failed {
        0 => String::new(),
        n => format!(" {n} of the {} could not be made.", songs.len()),
    };
    (Sound::SongReady, format!("Ready: {list}.{failed}"))
}

/// New songs have been made: an earcon, what is ready, the list brought up
/// to date, and, with Play new songs when ready, the first played. `told`:
/// their arrival was said already, while another window was open.
fn created(hwnd: HWND, app: &mut App, songs: Vec<Song>, what: &str, told: bool) {
    let ready = ready_of(&songs);
    let (sound, said) = made_words(&songs, what);
    if ready.is_empty() {
        if !told {
            play(app, sound);
            say(hwnd, &said);
        }
        return;
    }
    if !told {
        play(app, sound);
    }
    // A line already in the list, put there while the song was being made,
    // now says it is ready (milestone 5 test).
    let mut changed = false;
    for s in &ready {
        if let Some(old) = app.songs.iter_mut().find(|o| o.id == s.id) {
            *old = s.clone();
            changed = true;
        }
    }
    if changed {
        fill_list(hwnd, app, false);
    }
    let can_play = playable(app, &ready[0]);
    let how = if listen::is_open() {
        "They are at the top of My songs."
    } else if can_play && app.cfg.play_new_songs {
        "Playing the first."
    } else if can_play {
        "They are at the top of My songs."
    } else {
        "They are at the top of My songs, where Enter opens them on suno.com, or Options, Stream songs using internal browser, plays them here."
    };
    if !told {
        say(hwnd, &format!("{said} {how}"));
    }
    // My songs, left for another list, holds them too when gone back to.
    left_changed(app, |v| *v == View::Mine);
    // Put at the top of My songs at once: Suno's own list may not hold
    // them yet, so fetching it afresh showed nothing new (milestone 4 test).
    if app.view == View::Mine {
        let fresh: Vec<Song> = ready
            .iter()
            .filter(|s| !app.songs.iter().any(|o| o.id == s.id))
            .cloned()
            .collect();
        if !fresh.is_empty() {
            app.songs.splice(0..0, fresh);
            fill_list(hwnd, app, false);
        }
    }
    send(app, Command::Groups);
    if can_play && app.cfg.play_new_songs {
        app.play_new = ready;
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_PLAY_NEW, WPARAM(0), LPARAM(0));
        }
    }
}

fn play_chosen(hwnd: HWND, app: &mut App) {
    let Some(i) = chosen_index(hwnd).filter(|&i| i < app.songs.len()) else {
        return no_song(hwnd, app);
    };
    let song = app.songs[i].clone();
    if more_row(&song) {
        return more_songs(hwnd, app);
    }
    if trashed_playlist(&song) {
        return refused(hwnd, app, IN_TRASH);
    }
    // In Discover, a creator opens their songs, and a playlist its own.
    if song.status == "creator" {
        return creator_songs(hwnd, app);
    }
    if song.status == "public-playlist" {
        let name = format!("{} (playlist)", suno::title_of(&song));
        return open_discovered(hwnd, app, View::Web(format!("/playlist/{}", song.id), name));
    }
    if song.status == "album" {
        let name = format!("{} (album)", suno::title_of(&song));
        return open_discovered(hwnd, app, View::Web(format!("/album/{}", song.id), name));
    }
    if song.status == "genre" {
        let name = format!("{} (genre)", suno::title_of(&song));
        let path = format!("/genre/{}", percent(&song.id.to_lowercase()));
        return open_discovered(hwnd, app, View::Web(path, name));
    }
    if !playable(app, &song) || !app.signed_in {
        return open_page(hwnd, app, &song, true);
    }
    play_songs(hwnd, app.songs.clone(), i, true);
}

/// The Play window on `songs[i]`, with the others before and after it. With
/// `in_list`, they are the list's, and the list follows what plays. It opens
/// in a moment, by a message of its own, when nothing holds `App`.
fn play_songs(hwnd: HWND, songs: Vec<Song>, i: usize, in_list: bool) {
    TO_PLAY.with(|t| *t.borrow_mut() = Some((songs, i, in_list)));
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_PLAY_SONGS, WPARAM(0), LPARAM(0));
    }
}

/// Opens the Play window on what play_songs left. `App` is let go before it
/// shows, and taken up again once it closes.
fn play_window(hwnd: HWND) {
    let Some((songs, i, in_list)) = TO_PLAY.with(|t| t.borrow_mut().take()) else {
        return;
    };
    if front(hwnd) != Front::Free {
        return;
    }
    let Some(app) = (unsafe { app(hwnd) }) else {
        return;
    };
    let Some(worker) = app.worker.clone() else {
        return;
    };
    // What the Play window needs, copied, so it never reaches into the
    // window's own state while it is open.
    let can_play: Vec<bool> = songs.iter().map(|s| playable(app, s)).collect();
    let here: Vec<bool> = songs.iter().map(|s| downloaded(app, s)).collect();
    let names = song_names(&songs);
    let folder = app.cfg.download_folder.clone();
    let lb = list(hwnd);
    // For Ctrl+E: what the Extend window needs, and the settings it leaves,
    // brought back to the main window when the Play window closes.
    let last_remix = std::rc::Rc::new(std::cell::RefCell::new(app.last_remix.clone()));
    let models = offer(app);
    let credits = app.usage.as_ref().map(|u| u.credits);
    let workspaces = app.workspaces.clone();
    let play_next = app.cfg.play_next;
    // Marked for the trash with Delete, by place: moved there once the Play
    // window closes, as suno.com's page is playing until then.
    let marked: std::rc::Rc<std::cell::RefCell<Vec<usize>>> = Default::default();
    let trashed = app.view == View::Trash;
    let track_at = {
        let marked = marked.clone();
        let liked: std::rc::Rc<std::cell::RefCell<Vec<bool>>> = std::rc::Rc::new(
            std::cell::RefCell::new(songs.iter().map(|s| s.liked).collect()),
        );
        let worker = worker.clone();
        let songs = songs.clone();
        let can_play = can_play.clone();
        let names = names.clone();
        let last_remix = last_remix.clone();
        move |i: usize| {
            let mut t = track(
                &worker, &songs[i], &names[i], &folder, &can_play, here[i], i,
            );
            t.extend = Some(extend_from_here(
                &worker,
                &songs[i],
                &names[i],
                last_remix.clone(),
                models.clone(),
                workspaces.clone(),
                credits,
            ));
            let (like_worker, id, title) = (worker.clone(), songs[i].id.clone(), names[i].clone());
            let liked = liked.clone();
            t.like = Some(Box::new(move || {
                let on = !liked.borrow()[i];
                liked.borrow_mut()[i] = on;
                like_worker.send(
                    Command::Like {
                        id: id.clone(),
                        title: title.clone(),
                        on,
                    },
                    Cancel::new(),
                );
                String::new()
            }));
            if !trashed && !others(&songs[i]) {
                let (marked, name) = (marked.clone(), names[i].clone());
                t.bin = Some(Box::new(move || mark(&mut marked.borrow_mut(), i, &name)));
            }
            // The next one's link fetched meanwhile, so it too starts at once.
            if let Some(j) = (i + 1..songs.len()).find(|&j| can_play[j])
                && here[j]
            {
                worker.send(
                    Command::Prefetch {
                        id: songs[j].id.clone(),
                    },
                    Cancel::new(),
                );
            }
            t
        }
    };
    let binned: Vec<(String, String)> = songs
        .iter()
        .zip(&names)
        .map(|(s, n)| (s.id.clone(), n.clone()))
        .collect();
    let first = track_at(i);
    let mut at = i;
    let mut step = move |next: bool| {
        let found = if next {
            (at + 1..songs.len()).find(|&j| can_play[j])
        } else {
            (0..at).rev().find(|&j| can_play[j])
        }?;
        at = found;
        // The list follows, so the song playing is the one chosen.
        if in_list {
            select_only(lb, found);
        }
        Some(track_at(found))
    };
    let mut listen = Listen {
        track: first,
        // Every song starts at normal speed (milestone 2c test).
        speed: 1.0,
        play_next,
        step: Some(&mut step),
    };
    listen::show(hwnd, &mut listen);
    drop(listen);
    let Some(app) = (unsafe { self::app(hwnd) }) else {
        return;
    };
    app.last_remix = last_remix.borrow().clone();
    // Kept for next time, as Windows keeps it for downloaded songs.
    let volume = crate::web::VOLUME.load(std::sync::atomic::Ordering::Relaxed);
    if volume != app.cfg.stream_volume {
        app.cfg.stream_volume = volume;
        save(hwnd, app);
    }
    focus(hwnd, IDC_LIST);
    trash_marked(
        hwnd,
        app,
        marked.borrow().iter().map(|&i| binned[i].clone()).collect(),
    );
    next_task(hwnd, app);
}

/// Delete in the Play window: marks song `i` for the trash, or takes the
/// mark off; what to say.
fn mark(marked: &mut Vec<usize>, i: usize, name: &str) -> String {
    if let Some(at) = marked.iter().position(|&m| m == i) {
        marked.remove(at);
        return format!("{name} stays.");
    }
    marked.push(i);
    format!("{name} goes to the trash when you close this window. Delete again keeps it.")
}

/// The songs marked in the Play window, by ID and name, go to the trash.
fn trash_marked(hwnd: HWND, app: &mut App, songs: Vec<(String, String)>) {
    let words = match songs.as_slice() {
        [] => return,
        [(_, name)] => name.clone(),
        all => format!("{} songs", all.len()),
    };
    say(
        hwnd,
        &format!(
            "Moving {words} to the trash, on suno.com. The Trash, in the Show tree, can restore what goes there."
        ),
    );
    let items = songs
        .into_iter()
        .map(|(id, name)| {
            (
                Task::TrashSong { id: id.clone() },
                Group {
                    id,
                    name,
                    ..Group::default()
                },
                String::new(),
            )
        })
        .collect();
    act_many(hwnd, app, items);
}

/// Ctrl+E in the Play window: the Extend window for `song`, from the time
/// given, then the worker makes the songs.
fn extend_from_here(
    worker: &Worker,
    song: &Song,
    name: &str,
    last: std::rc::Rc<std::cell::RefCell<crate::remix::Remix>>,
    models: crate::create::Offer,
    workspaces: Vec<Group>,
    credits: Option<i64>,
) -> Box<dyn FnMut(HWND, f64) -> String> {
    use crate::remix::{Kind, Source};
    let worker = worker.clone();
    let source = Source {
        id: song.id.clone(),
        name: name.to_string(),
        duration: song.duration,
        style: song.style.clone(),
    };
    let status = song.status.clone();
    Box::new(move |owner: HWND, at: f64| {
        if matches!(status.as_str(), "submitted" | "queued" | "streaming") {
            return format!(
                "{} is still being made. Suno can extend it once it is finished.",
                source.name
            );
        }
        let mut start = last.borrow().carried();
        start.kind = Kind::Extend;
        start.style = source.style.clone();
        start.source = source.clone();
        start.at = Some(at.max(0.4));
        let key = start.draft_key();
        match crate::remix::ask(owner, start, &[], &models, &workspaces, credits) {
            Some(r) => {
                *last.borrow_mut() = r.clone();
                let draft = crate::drafts::ticket(&key);
                worker.send(
                    Command::Remix {
                        remix: Box::new(r),
                        draft,
                    },
                    Cancel::new(),
                );
                String::new()
            }
            None if crate::drafts::cleared() => {
                *last.borrow_mut() = Default::default();
                "Nothing made. Play or pause carries on.".to_string()
            }
            None if crate::drafts::has(&key) => {
                "Nothing made. What you typed is kept for next time. Play or pause carries on."
                    .to_string()
            }
            None => "Nothing made. Play or pause carries on.".to_string(),
        }
    })
}

/// Each song's name as the Play window says it: its title, with "v1" or
/// "v2" when the songs beside it share it, as in the list.
fn song_names(songs: &[Song]) -> Vec<String> {
    suno::versions(songs)
        .into_iter()
        .zip(songs)
        .map(|(v, s)| match v {
            Some(v) => format!("{} v{v}", suno::title_of(s)),
            None => suno::title_of(s),
        })
        .collect()
}

/// Asks the worker for a link to play, answered on the channel returned.
/// `fresh`: a new one, as the last failed.
fn ask_link(
    worker: &Worker,
    id: &str,
    fresh: bool,
) -> std::sync::mpsc::Receiver<Result<String, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    worker.send(
        Command::Link {
            id: id.to_string(),
            fresh,
            reply: tx,
        },
        Cancel::new(),
    );
    rx
}

fn track(
    worker: &Worker,
    song: &Song,
    name: &str,
    folder: &Path,
    can_play: &[bool],
    here: bool,
    i: usize,
) -> Track {
    let fresh_worker = worker.clone();
    let fresh_id = song.id.clone();
    let down_worker = worker.clone();
    let down_song = song.clone();
    let about_worker = worker.clone();
    let about_id = song.id.clone();
    let about_name = name.to_string();
    let folder = folder.to_path_buf();
    let title = suno::title_of(song);
    let down_name = name.to_string();
    // Downloaded once, it plays in BlisStudio's own player; otherwise
    // through suno.com's, and a link to it can never be renewed.
    let (source, fresh) = if let Some(file) = here.then(|| crate::copies::find(&song.id)).flatten()
    {
        // Downloaded here: the file plays, at once, without the internet.
        (Source::Ready(file.to_string_lossy().into_owned()), None)
    } else if here {
        let renew: crate::listen::Fresh =
            Box::new(move || ask_link(&fresh_worker, &fresh_id, true));
        (
            Source::Coming(ask_link(worker, &song.id, false)),
            Some(renew),
        )
    } else {
        (Source::Website(song.id.clone()), None)
    };
    // The timed lyrics, for L in the Play window: asked for once a song.
    if crate::listen::lines_wanted(&song.id) {
        worker.send(
            Command::Lines {
                id: song.id.clone(),
            },
            Cancel::new(),
        );
    }
    Track {
        id: song.id.clone(),
        source,
        extend: None,
        like: None,
        bin: None,
        name: name.to_string(),
        has_next: can_play.iter().skip(i + 1).any(|&p| p),
        has_previous: can_play.iter().take(i).any(|&p| p),
        // Downloaded once, it downloads again at no cost; otherwise the
        // main window asks first, as Ctrl+D there does.
        download: Some(Box::new(move || {
            down_worker.send(
                Command::Download {
                    songs: vec![(down_song.clone(), down_name.clone())],
                    folder: folder.clone(),
                    spend: false,
                },
                Cancel::new(),
            );
            format!("Downloading {title}.")
        })),
        fresh,
        // The song menu's About the music and Ask Suno, from the Play
        // window, as the main window can't be reached while it is open
        // (milestone 7 test).
        about: song
            .handle
            .is_empty()
            .then(|| -> Box<dyn FnMut(HWND, bool) -> String> {
                Box::new(move |owner, ask| {
                    let (id, name) = (about_id.clone(), about_name.clone());
                    let command = if ask {
                        match question(owner, &name) {
                            Some(question) => Command::Ask { id, name, question },
                            None => return "Nothing asked.".into(),
                        }
                    } else {
                        Command::Analysis { id, name }
                    };
                    about_worker.send(command, Cancel::new());
                    String::new()
                })
            }),
    }
}

/// Ctrl+D: download, asking first if a credit would be spent. The worker
/// finds out, without spending, and the window asks (event NeedsCredit).
fn download(hwnd: HWND, app: &App, songs: Vec<(Song, String)>) {
    if let [(song, _)] = songs.as_slice() {
        set_text(
            hwnd,
            IDC_STATUS,
            &format!("Asking Suno for {}.", suno::title_of(song)),
        );
    }
    send(
        app,
        Command::Download {
            songs,
            folder: app.cfg.download_folder.clone(),
            spend: false,
        },
    );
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

fn sign_in(hwnd: HWND, app: &mut App) {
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
    start_sign_in(app);
}

/// Suno's sign-in, without asking first.
fn start_sign_in(app: &mut App) {
    if app.signing_in.is_some() {
        return;
    }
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

fn context_menu(hwnd: HWND, app: &mut App, at: LPARAM) {
    let lb = list(hwnd);
    let (x, y) = (
        (at.0 & 0xFFFF) as i16 as i32,
        ((at.0 >> 16) & 0xFFFF) as i16 as i32,
    );
    let mut point = POINT { x, y };
    unsafe {
        if (x, y) == (-1, -1) {
            // From the keyboard: at the chosen song, or the list's corner.
            let i = SendMessageW(lb, LB_GETCARETINDEX, None, None).0.max(0) as usize;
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
            // A right click chooses the song under it first.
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
                select_only(lb, (hit & 0xFFFF) as usize);
            }
        }
    }
    let Some(song) = chosen(hwnd, app).cloned() else {
        return no_song(hwnd, app);
    };
    let song = &song;
    let play_words = if playable(app, song) {
        "&Play\tEnter"
    } else {
        "&Play on suno.com\tEnter"
    };
    let like_words = if song.liked {
        "Un&like\tCtrl+L"
    } else {
        "&Like\tCtrl+L"
    };
    let public_words = public_words(song);
    // Only what works on this row (log entry 27, item 16): someone else's
    // song, or a creator or playlist, has other things to offer.
    let theirs = others(song);
    let row_only = not_a_song(song);
    let only_more = more_row(song);
    let by = creator_of(song).is_some();
    let play_words = match song.status.as_str() {
        "creator" => "&List their songs\tEnter",
        "public-playlist" | "album" => "&List its songs\tEnter",
        "genre" => "&List what is in it\tEnter",
        "more" => "&Fetch more\tEnter",
        _ => play_words,
    };
    let items = [
        (IDM_PLAY, play_words),
        (IDM_DOWNLOAD, "&Download...\tCtrl+D"),
        (IDM_DETAILS, "Song d&etails\tAlt+Enter"),
        (IDM_EDIT_SONG, "Edit the song's te&xt...\tF2"),
        (IDM_LIKE, like_words),
        (IDM_SONG_PUBLIC, public_words),
        (IDM_COMMENTS, "Comme&nts\tCtrl+Shift+C"),
        (IDM_CREATOR, "Son&gs by this creator"),
        (IDM_FOLLOW, "&Follow this creator"),
        (IDM_UNFOLLOW, "&Unfollow this creator"),
        (-3, "Rem&ix"),
        (0, ""),
        (-1, "&Add to playlist"),
        (IDM_REMOVE, "&Remove from this playlist\tDelete"),
        (-2, "Move to &workspace"),
        (IDM_OUT_OF_WORKSPACE, "&Take out of this workspace"),
        (IDM_TRASH_SONG, "Move to tras&h...\tDelete"),
        (IDM_RESTORE, "Re&store from the trash"),
        (IDM_PURGE, "Delete per&manently...\tDelete"),
        (0, ""),
        (IDM_OPEN_PAGE, "&Open on suno.com"),
        (IDM_COPY_LINK, "&Copy link"),
    ];
    let in_playlist = matches!(app.view, View::Playlist(..));
    let in_workspace = matches!(app.view, View::Workspace(..));
    let in_trash = app.view == View::Trash;
    let is_playlist = trashed_playlist(song);
    let id = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let (Ok(playlists), Ok(workspaces)) = (CreatePopupMenu(), CreatePopupMenu()) else {
            let _ = DestroyMenu(menu);
            return;
        };
        fill_group_menus(app, playlists, workspaces);
        for (id, text) in items {
            let t = wide(text);
            match id {
                IDM_PLAY if row_only => {
                    let _ = AppendMenuW(menu, MF_STRING, id as usize, PCWSTR(t.as_ptr()));
                }
                _ if only_more => {}
                0 => {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                }
                IDM_CREATOR | IDM_FOLLOW | IDM_UNFOLLOW if !by || in_trash => {}
                // Enter does this on a creator.
                IDM_CREATOR if song.status == "creator" => {}
                IDM_FOLLOW if row_only && song.liked => {}
                IDM_UNFOLLOW if row_only && !song.liked => {}
                IDM_COMMENTS if in_trash => {}
                IDM_DETAILS | IDM_LIKE | IDM_COMMENTS | -3..=-1 if row_only => {}
                IDM_DOWNLOAD | IDM_EDIT_SONG | IDM_SONG_PUBLIC | IDM_TRASH_SONG | -2 if theirs => {}
                IDM_EDIT_SONG if in_trash => {}
                -3..=-1 if in_trash => {}
                -3 => {
                    if let Ok(sub) = CreatePopupMenu() {
                        for (rid, words) in REMIX_ITEMS {
                            if theirs && [IDM_WORDS, IDM_WHOLE, IDM_STEMS].contains(&rid) {
                                continue;
                            }
                            let w = wide(words);
                            let _ = AppendMenuW(sub, MF_STRING, rid as usize, PCWSTR(w.as_ptr()));
                        }
                        let _ = AppendMenuW(menu, MF_POPUP, sub.0 as usize, PCWSTR(t.as_ptr()));
                    }
                }
                -1 | -2 => {
                    let sub = if id == -1 { playlists } else { workspaces };
                    let _ = AppendMenuW(menu, MF_POPUP, sub.0 as usize, PCWSTR(t.as_ptr()));
                }
                // Only what applies to this list: a context menu is made
                // for the moment, unlike the menu bar.
                IDM_REMOVE if !in_playlist => {}
                IDM_OUT_OF_WORKSPACE if !in_workspace => {}
                // In the trash, a song can be heard and restored; a
                // playlist there can only be restored.
                IDM_RESTORE | IDM_PURGE if !in_trash => {}
                IDM_RESTORE | IDM_PURGE => {
                    let _ = AppendMenuW(menu, MF_STRING, id as usize, PCWSTR(t.as_ptr()));
                }
                IDM_PLAY | IDM_DETAILS | IDM_OPEN_PAGE | IDM_COPY_LINK
                    if in_trash && is_playlist => {}
                IDM_DOWNLOAD | IDM_LIKE | IDM_SONG_PUBLIC | IDM_TRASH_SONG if in_trash => {}
                _ => {
                    let _ = AppendMenuW(menu, MF_STRING, id as usize, PCWSTR(t.as_ptr()));
                }
            }
        }
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            None,
            hwnd,
            None,
        )
        .0;
        let _ = DestroyMenu(menu);
        id
    };
    if id != 0 {
        command(hwnd, app, id);
    }
}

/// As any menu opens: grey what cannot apply, tick what is on, and word Like
/// for the chosen song. Every item is in the menu bar, so the whole bar is set
/// each time.
fn init_menu(hwnd: HWND, app: &mut App) {
    let bar = unsafe { GetMenu(hwnd) };
    if let (Some(p), Some(w)) = (
        submenu_with(bar, IDM_NEW_PLAYLIST),
        submenu_with(bar, IDM_NEW_WORKSPACE),
    ) {
        fill_group_menus(app, p, w);
    }
    let enable = |id: i32, on: bool| unsafe {
        let _ = EnableMenuItem(
            bar,
            id as u32,
            MF_BYCOMMAND | if on { MF_ENABLED } else { MF_GRAYED },
        );
    };
    let song = chosen(hwnd, app);
    let signed = app.signed_in;
    let in_trash = app.view == View::Trash;
    // A song that can be heard; in the trash, a playlist cannot.
    let heard = song.is_some_and(|s| !trashed_playlist(s));
    // A song that can be changed: not one in the trash.
    let a_song = song.is_some_and(|s| !not_a_song(s)) && !in_trash;
    let usable = a_song && signed;
    enable(IDM_SIGN_OUT, signed);
    enable(IDM_PLAY, heard);
    let has_page = heard && !song.is_some_and(more_row);
    enable(IDM_OPEN_PAGE, has_page);
    enable(IDM_COPY_LINK, has_page);
    enable(IDM_DOWNLOAD, usable);
    enable(IDM_MIDI, usable);
    enable(IDM_ANALYSIS, usable);
    enable(IDM_ASK, usable);
    let discover = matches!(app.view, View::Web(..)) || song.is_some_and(others);
    let creator = song.is_some_and(|s| creator_of(s).is_some());
    enable(IDM_CREATOR, creator);
    enable(IDM_FOLLOW, creator && signed);
    enable(IDM_UNFOLLOW, creator && signed);
    enable(IDM_COMMENTS, a_song);
    enable(IDM_WRITE_COMMENT, a_song && signed);
    enable(
        IDM_MORE,
        matches!(&app.view, View::Web(p, _) if web_base(p) != "following"),
    );
    enable(
        IDM_STEM_FILES,
        usable && song.is_some_and(|s| crate::stems::of(&s.id).is_some()),
    );
    enable(
        IDM_DETAILS,
        heard && signed && !song.is_some_and(not_a_song),
    );
    enable(
        IDM_EDIT_SONG,
        usable && !discover && song.is_some_and(|s| !not_a_song(s)),
    );
    enable(IDM_NEW_PLAYLIST, usable);
    enable(IDM_NEW_WORKSPACE, usable);
    enable(IDM_TRASH_SONG, usable);
    enable(IDM_RESTORE, song.is_some() && signed && in_trash);
    enable(IDM_PURGE, song.is_some() && signed && in_trash);
    for (id, _) in REMIX_ITEMS {
        enable(id, usable);
    }
    // What works only on the user's own songs.
    for id in [
        IDM_DOWNLOAD,
        IDM_MIDI,
        IDM_ANALYSIS,
        IDM_ASK,
        IDM_NEW_WORKSPACE,
        IDM_TRASH_SONG,
        IDM_STEM_FILES,
        IDM_WORDS,
        IDM_WHOLE,
        IDM_STEMS,
    ] {
        if discover {
            enable(id, false);
        }
    }
    let usable_own = usable && !discover;
    unsafe {
        let t = wide(song.map_or("Make p&ublic...", public_words));
        let _ = ModifyMenuW(
            bar,
            IDM_SONG_PUBLIC as u32,
            MF_BYCOMMAND | MF_STRING | if usable_own { MF_ENABLED } else { MF_GRAYED },
            IDM_SONG_PUBLIC as usize,
            PCWSTR(t.as_ptr()),
        );
    }
    enable(
        IDM_REMOVE,
        song.is_some() && signed && matches!(app.view, View::Playlist(..)),
    );
    enable(
        IDM_OUT_OF_WORKSPACE,
        song.is_some() && signed && matches!(app.view, View::Workspace(..)),
    );
    for i in 0..app.menu_playlists.len() as i32 {
        enable(IDM_PLAYLISTS + i, usable);
    }
    for i in 0..app.menu_workspaces.len() as i32 {
        enable(IDM_WORKSPACES + i, usable);
    }
    enable(IDM_CREDITS, signed);
    enable(IDM_MORE_CREDITS, signed);
    enable(IDM_NOTIFICATIONS, signed);
    enable(IDM_REFRESH, signed);
    enable(IDM_FIND, signed);
    enable(IDM_CREATE, signed);
    enable(IDM_UPLOAD, signed);
    enable(IDM_FROM_MIDI, signed);
    enable(IDM_SOUND, signed);
    enable(IDM_SPEECH, signed);
    enable(IDM_MAKE_VOICE, signed);
    enable(IDM_VOICES, signed);
    let like = if song.is_some_and(|s| s.liked) {
        "Un&like\tCtrl+L"
    } else {
        "&Like\tCtrl+L"
    };
    let check = |id: i32, on: bool| unsafe {
        let _ = CheckMenuItem(
            bar,
            id as u32,
            (MF_BYCOMMAND | if on { MF_CHECKED } else { MF_UNCHECKED }).0,
        );
    };
    unsafe {
        let t = wide(like);
        let _ = ModifyMenuW(
            bar,
            IDM_LIKE as u32,
            MF_BYCOMMAND | MF_STRING | if usable { MF_ENABLED } else { MF_GRAYED },
            IDM_LIKE as usize,
            PCWSTR(t.as_ptr()),
        );
        let at = config::VOLUMES
            .iter()
            .position(|v| v.0 == app.cfg.sound_volume)
            .unwrap_or(0) as u32;
        let _ = CheckMenuRadioItem(
            bar,
            IDM_VOLUME_QUIET as u32,
            IDM_VOLUME_LOUD as u32,
            IDM_VOLUME_QUIET as u32 + at,
            MF_BYCOMMAND.0,
        );
    }
    let target = group_target(hwnd, app);
    let close = closable(hwnd, app);
    for (id, text, applies) in group_items(target.as_ref(), close.as_ref()) {
        let t = wide(&text);
        unsafe {
            let _ = ModifyMenuW(
                bar,
                id as u32,
                MF_BYCOMMAND
                    | MF_STRING
                    | if applies && signed {
                        MF_ENABLED
                    } else {
                        MF_GRAYED
                    },
                id as usize,
                PCWSTR(t.as_ptr()),
            );
        }
    }
    check(IDM_SOUNDS, app.cfg.sounds);
    check(IDM_PLAY_NEXT, app.cfg.play_next);
    check(IDM_PLAY_NEW, app.cfg.play_new_songs);
    check(IDM_WEB_PLAY, app.cfg.play_through_website);
}

/// The main window's shortcuts. F1 is the dialog's own, as WM_HELP, and
/// Alt+Enter is caught in the message loop.
fn shortcut(key: u16, on_list: bool, on_tree: bool) -> Option<i32> {
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    if down(VK_CONTROL) && down(VK_SHIFT) && !down(VK_MENU) && key == u16::from(b'F') {
        return Some(IDM_FIND_ALL);
    }
    if down(VK_CONTROL) && down(VK_SHIFT) && !down(VK_MENU) && key == u16::from(b'C') {
        return Some(IDM_COMMENTS);
    }
    if down(VK_CONTROL) && down(VK_SHIFT) && !down(VK_MENU) && key == u16::from(b'N') {
        return Some(IDM_NOTIFICATIONS);
    }
    if down(VK_MENU) || down(VK_SHIFT) {
        return None;
    }
    if on_list && down(VK_CONTROL) {
        if key == 0x20 {
            return Some(IDM_TOGGLE_CHOSEN);
        }
        // A list box moves the choice with Ctrl and an arrow, as without:
        // these move without changing what is chosen.
        if key == 0x26 {
            return Some(IDM_CARET_UP);
        }
        if key == 0x28 {
            return Some(IDM_CARET_DOWN);
        }
        if key == u16::from(b'A') {
            return Some(IDM_CHOOSE_ALL);
        }
    }
    if down(VK_CONTROL) && key == u16::from(b'M') {
        return Some(IDM_MORE);
    }
    if !down(VK_CONTROL) {
        return match key {
            k if k == VK_F5.0 => Some(IDM_REFRESH),
            0x08 if on_list => Some(IDM_BACK),
            // Delete on a song takes it out of the playlist; in the Show
            // tree, it deletes the playlist or workspace, after asking.
            k if k == VK_DELETE.0 && on_list => Some(IDM_DELETE_KEY),
            k if k == VK_DELETE.0 && on_tree => Some(IDM_DELETE_GROUP),
            k if k == VK_F2.0 && on_tree => Some(IDM_RENAME_GROUP),
            k if k == VK_F2.0 && on_list => Some(IDM_EDIT_SONG),
            _ => None,
        };
    }
    match key as u8 {
        b'I' => Some(IDM_CREDITS),
        b'D' => Some(IDM_DOWNLOAD),
        b'L' => Some(IDM_LIKE),
        b'F' => Some(IDM_FIND),
        b'N' => Some(IDM_CREATE),
        b'G' => Some(IDM_DOING),
        _ => None,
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
fn say(hwnd: HWND, text: &str) {
    set_text(hwnd, IDC_STATUS, text);
    crate::announce::say(listen::window().unwrap_or(hwnd), text);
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
        assert_eq!(letters.len(), 14, "{letters:?}");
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
            ("IDM_EXIT", IDM_EXIT),
            ("IDM_FOLDER", IDM_FOLDER),
            ("IDM_WEB_PLAY", IDM_WEB_PLAY),
            ("IDM_PLAY", IDM_PLAY),
            ("IDM_OPEN_PAGE", IDM_OPEN_PAGE),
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
