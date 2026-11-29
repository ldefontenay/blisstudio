//! The main window: a modeless dialog from the IDD_MAIN template, so every
//! control is a real Win32 control that a screen reader already knows.
//!
//! From VidFetch's `ui.rs` (same author, MIT): the message loop, the menu
//! shortcuts, greying menu items as a menu opens, the context menu, the
//! Status box, help, and the control helpers.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_F5, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR};

use crate::cancel::Cancel;
use crate::config::{self, Config};
use crate::message;
use crate::sound::{self, Sound};
use crate::suno::{Me, Song, Usage};
use crate::wide;
use crate::worker::{Command, UiEvent, WM_APP_EVENTS, Worker};

const IDD_MAIN: u16 = 100;
const IDC_STATUS: i32 = 1004;
const IDC_LIST: i32 = 1005;
const IDC_PLAY: i32 = 1006;
const IDC_REFRESH: i32 = 1007;

const IDM_SIGN_IN: i32 = 2001;
const IDM_SIGN_OUT: i32 = 2002;
const IDM_EXIT: i32 = 2003;
const IDM_PLAY: i32 = 2010;
const IDM_OPEN_PAGE: i32 = 2011;
const IDM_COPY_LINK: i32 = 2012;
const IDM_CREDITS: i32 = 2020;
const IDM_MORE_CREDITS: i32 = 2021;
const IDM_REFRESH: i32 = 2030;
const IDM_SOUNDS: i32 = 2040;
const IDM_VOLUME_QUIET: i32 = 2041;
const IDM_VOLUME_NORMAL: i32 = 2042;
const IDM_VOLUME_LOUD: i32 = 2043;
const IDM_HELP: i32 = 2050;
const IDM_ABOUT: i32 = 2051;

const EM_SETSEL: u32 = 0x00B1;
const EM_SCROLLCARET: u32 = 0x00B7;
const EN_SETFOCUS: u32 = 0x0100;
const LBN_DBLCLK: u32 = 2;

/// Posted at start, after the window is shown: the welcome, or a note about
/// the settings file, then sign-in.
const WM_START: u32 = WM_APP + 13;

const WELCOME: &str = "Welcome to BlisStudio, an accessible interface for Suno, the music maker.

BlisStudio works with your own Suno account. It talks to Suno through Suno's official connection for apps, so it never needs your password: you sign in on Suno's own page, in your browser, and Suno lets BlisStudio in.

This first version lists your songs, newest first. Enter on a song opens its page on suno.com in your browser, where it can be played. Playing inside BlisStudio, downloading and making songs come in the versions that follow.

The menus hold every command, with its shortcut. Press Alt to reach them. F1 opens the guide.

Press Enter to close this note.";

const ABOUT: &str = "BlisStudio, version {VERSION}.

An accessible interface for Suno, with a screen reader first. It talks to Suno only through Suno's official MCP server.

BlisStudio is free and open source, under the MIT licence. Its sign-in comes from NoteFetch, and through it from plaud-cli by Lee Gonzales, also under the MIT licence. Its windows and announcements come from VidFetch.

Suno is a trademark of Suno, Inc. BlisStudio is not made or endorsed by Suno.";

struct App {
    cfg: Config,
    welcome: bool,
    problems: Vec<String>,
    worker: Option<Worker>,
    events: Arc<Mutex<VecDeque<UiEvent>>>,
    songs: Vec<Song>,
    /// What the list shows now, one line per song.
    shown: Vec<String>,
    /// The song to choose again when the list is filled afresh.
    keep: Option<String>,
    me: Option<Me>,
    usage: Option<Usage>,
    signed_in: bool,
    fetching: bool,
    /// Set while signing in, so Escape can cancel it.
    signing_in: Option<Cancel>,
}

pub fn run(cfg: Config, problems: Vec<String>, welcome: bool) {
    let app = Box::new(App {
        cfg,
        welcome,
        problems,
        worker: None,
        events: Arc::default(),
        songs: Vec::new(),
        shown: Vec::new(),
        keep: None,
        me: None,
        usage: None,
        signed_in: crate::auth::has_sign_in(),
        fetching: false,
        signing_in: None,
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
        // The menus' shortcuts, for this window only: the other windows are
        // modal and run their own loops.
        if msg.message == WM_KEYDOWN
            && let Some(id) = shortcut(msg.wParam.0 as u16)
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
                    let ready = if app.signed_in {
                        "Connecting to Suno."
                    } else {
                        "Not signed in to Suno. Choose Sign in from the File menu."
                    };
                    set_text(hwnd, IDC_STATUS, ready);
                    focus(hwnd, IDC_LIST);
                    if app.signed_in {
                        send(app, Command::Start);
                    }
                }
                let _ = PostMessageW(Some(hwnd), WM_START, WPARAM(0), LPARAM(0));
                0 // zero: we set the focus ourselves
            }
            WM_START => {
                if let Some(app) = app(hwnd) {
                    start(hwnd, app);
                }
                1
            }
            WM_APP_EVENTS => {
                let Some(app) = app(hwnd) else { return 1 };
                loop {
                    let next = app.events.lock().ok().and_then(|mut q| q.pop_front());
                    let Some(event) = next else { break };
                    event_arrived(hwnd, app, event);
                }
                1
            }
            WM_COMMAND => {
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                let Some(app) = app(hwnd) else { return 0 };
                match (id, code) {
                    (IDC_STATUS, EN_SETFOCUS) => caret_to_start(hwnd, IDC_STATUS),
                    (IDC_LIST, LBN_DBLCLK) => command(hwnd, app, IDM_PLAY),
                    (IDC_LIST | IDC_STATUS, _) => return 0,
                    // The buttons do what their menu items do. Enter is Play
                    // anywhere it is the default.
                    (IDC_PLAY, _) => command(hwnd, app, IDM_PLAY),
                    (id, _) if id == IDOK.0 => command(hwnd, app, IDM_PLAY),
                    (IDC_REFRESH, _) => command(hwnd, app, IDM_REFRESH),
                    (id, _) if id == IDCANCEL.0 => escape(hwnd, app),
                    // Menus and shortcuts: code 0 or 1, no control.
                    (id, 0 | 1) if lparam.0 == 0 => command(hwnd, app, id),
                    _ => return 0,
                }
                1
            }
            // Shift+F10, the Applications key or a right click on the list.
            WM_CONTEXTMENU => {
                if wparam.0 != list(hwnd).0 as usize {
                    return 0;
                }
                if let Some(app) = app(hwnd) {
                    context_menu(hwnd, app, lparam);
                }
                1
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
                "To list your songs, BlisStudio needs you to sign in to Suno. Your browser will open on Suno's sign-in page. Sign in now?",
                "&Sign in",
                "&Not now",
                true,
            )
        {
            command(hwnd, app, IDM_SIGN_IN);
        }
    }
    focus(hwnd, IDC_LIST);
}

fn event_arrived(hwnd: HWND, app: &mut App, event: UiEvent) {
    match event {
        UiEvent::Say(text, s) => {
            if let Some(s) = s {
                play(app, s);
            }
            say(hwnd, &text);
        }
        UiEvent::Note(text) => set_text(hwnd, IDC_STATUS, &text),
        UiEvent::Fetching => app.fetching = true,
        UiEvent::SignInEnded => app.signing_in = None,
        UiEvent::SignedIn(me) => {
            app.signed_in = true;
            app.me = Some(me);
        }
        UiEvent::SignedOut => {
            app.signed_in = false;
            app.me = None;
            app.usage = None;
            app.songs.clear();
            fill_list(hwnd, app, true);
        }
        UiEvent::SignInNeeded(expired) => {
            app.signed_in = false;
            let text = if expired {
                "Your Suno sign-in has expired. Sign in again now? Your browser will open on Suno's sign-in page."
            } else {
                "You are not signed in to Suno. Sign in now? Your browser will open on Suno's sign-in page."
            };
            if app.signing_in.is_none() && message::ask(hwnd, text, "&Sign in", "&Not now", true) {
                command(hwnd, app, IDM_SIGN_IN);
            }
        }
        UiEvent::Usage(u) => app.usage = Some(u),
        UiEvent::Songs { songs, first } => {
            if first {
                app.keep = chosen(hwnd, app).map(|s| s.id.clone()).or(app.keep.take());
                app.songs = songs;
            } else {
                app.songs.extend(songs);
            }
            fill_list(hwnd, app, first);
        }
        UiEvent::LibraryDone { count, asked, more } => {
            app.fetching = false;
            let mut text = match count {
                0 => "Your library is empty. Songs you make on suno.com appear here.".to_string(),
                1 => "1 song in your library.".to_string(),
                n => format!("{n} songs in your library."),
            };
            if more {
                text.push_str(" Only the newest are listed; the rest are on suno.com.");
            }
            if let Some(me) = app.me.as_ref().filter(|_| !asked) {
                let name = if me.display_name.is_empty() {
                    &me.handle
                } else {
                    &me.display_name
                };
                if !name.is_empty() {
                    text = format!("Signed in as {name}. {text}");
                }
            }
            if asked {
                play(app, Sound::Finished);
            }
            say(hwnd, &text);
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

/// Fill the list from `app.songs`. Afresh: everything again, choosing the
/// song chosen before; otherwise only the songs not yet shown are added, so
/// focus stays where it is.
fn fill_list(hwnd: HWND, app: &mut App, afresh: bool) {
    let lb = list(hwnd);
    unsafe {
        let texts = crate::suno::list_texts(&app.songs);
        if afresh {
            SendMessageW(lb, LB_RESETCONTENT, None, None);
            app.shown.clear();
        }
        let shown = app.shown.len();
        let chosen_now = SendMessageW(lb, LB_GETCURSEL, None, None).0;
        for (i, text) in texts.iter().enumerate().take(shown) {
            if app.shown[i] != *text {
                let t = wide(text);
                SendMessageW(lb, LB_DELETESTRING, Some(WPARAM(i)), None);
                SendMessageW(
                    lb,
                    LB_INSERTSTRING,
                    Some(WPARAM(i)),
                    Some(LPARAM(t.as_ptr() as isize)),
                );
                if chosen_now == i as isize {
                    SendMessageW(lb, LB_SETCURSEL, Some(WPARAM(i)), None);
                }
            }
        }
        for text in texts.iter().skip(shown) {
            let t = wide(text);
            SendMessageW(lb, LB_ADDSTRING, None, Some(LPARAM(t.as_ptr() as isize)));
        }
        app.shown = texts;
        if afresh && !app.songs.is_empty() {
            let at = app
                .keep
                .as_ref()
                .and_then(|id| app.songs.iter().position(|s| &s.id == id))
                .unwrap_or(0);
            SendMessageW(lb, LB_SETCURSEL, Some(WPARAM(at)), None);
        } else if !afresh
            && let Some(id) = &app.keep
            && let Some(at) = app.songs.iter().position(|s| &s.id == id)
            && at >= shown
        {
            // The song chosen before the refresh is on a later page.
            SendMessageW(lb, LB_SETCURSEL, Some(WPARAM(at)), None);
            app.keep = None;
        }
    }
}

fn list(hwnd: HWND) -> HWND {
    unsafe { GetDlgItem(Some(hwnd), IDC_LIST).unwrap_or_default() }
}

fn chosen(hwnd: HWND, app: &App) -> Option<&Song> {
    let i = unsafe { SendMessageW(list(hwnd), LB_GETCURSEL, None, None).0 };
    usize::try_from(i).ok().and_then(|i| app.songs.get(i))
}

/// The song's page on suno.com: the address Suno gave, or one made from its ID.
fn page_of(song: &Song) -> String {
    if song.song_url.starts_with("https://") {
        song.song_url.clone()
    } else {
        format!("https://suno.com/song/{}", song.id)
    }
}

fn title_of(song: &Song) -> &str {
    if song.title.is_empty() {
        "the untitled song"
    } else {
        &song.title
    }
}

/// Commands from the menus, the buttons and their shortcuts. Every one says
/// what it did, even when it could not.
fn command(hwnd: HWND, app: &mut App, id: i32) {
    match id {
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
                "Sign out of Suno? BlisStudio will forget your sign-in, and you will need to sign in again in your browser to use it.",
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
        IDM_PLAY | IDM_OPEN_PAGE => {
            let Some(song) = chosen(hwnd, app).cloned() else {
                return no_song(hwnd, app);
            };
            // Playing inside BlisStudio comes in phase 2. Until then, and
            // always for a song that cannot be streamed, Enter opens the
            // song's page without asking (CLAUDE.md, constraint 6).
            if browse(&page_of(&song)) {
                say(hwnd, &format!("Opening {} on suno.com.", title_of(&song)));
            } else {
                refused(hwnd, app, "Windows could not open your browser.");
            }
        }
        IDM_COPY_LINK => {
            let Some(song) = chosen(hwnd, app).cloned() else {
                return no_song(hwnd, app);
            };
            if copy(hwnd, &page_of(&song)) {
                play(app, Sound::Done);
                say(hwnd, &format!("Copied the link to {}.", title_of(&song)));
            } else {
                refused(
                    hwnd,
                    app,
                    "Windows would not let BlisStudio use the clipboard. Try again.",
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
        IDM_REFRESH => {
            if needs_sign_in(hwnd, app) {
                return;
            }
            if app.fetching {
                return say(hwnd, "Already fetching your library from Suno.");
            }
            app.fetching = true;
            send(app, Command::Library { asked: true });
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
        IDM_HELP => help(hwnd),
        IDM_ABOUT => message::about(hwnd, &ABOUT.replace("{VERSION}", env!("CARGO_PKG_VERSION"))),
        _ => {}
    }
}

fn sign_in(hwnd: HWND, app: &mut App) {
    if app.signing_in.is_some() {
        return say(
            hwnd,
            "Already signing in. Finish in your browser, or press Escape here to cancel.",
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
    let cancel = Cancel::new();
    app.signing_in = Some(cancel.clone());
    send_cancellable(app, Command::SignIn, cancel);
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
        "There are no songs in the list yet."
    } else {
        "No song is chosen. Choose one in the Library list first."
    };
    refused(hwnd, app, why);
}

fn escape(hwnd: HWND, app: &mut App) {
    if let Some(c) = app.signing_in.take() {
        c.cancel();
        set_text(hwnd, IDC_STATUS, "Cancelling sign-in.");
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
            // A right click chooses the song under it first.
            let mut p = point;
            let _ = windows::Win32::Graphics::Gdi::ScreenToClient(lb, &mut p);
            let hit = SendMessageW(
                lb,
                LB_ITEMFROMPOINT,
                None,
                Some(LPARAM(((p.y as isize) << 16) | (p.x as isize & 0xFFFF))),
            )
            .0;
            if (hit >> 16) & 0xFFFF == 0 {
                SendMessageW(
                    lb,
                    LB_SETCURSEL,
                    Some(WPARAM((hit & 0xFFFF) as usize)),
                    None,
                );
            }
        }
    }
    if chosen(hwnd, app).is_none() {
        return no_song(hwnd, app);
    }
    let items = [
        (IDM_PLAY, "&Play\tEnter"),
        (IDM_OPEN_PAGE, "&Open on suno.com"),
        (IDM_COPY_LINK, "&Copy link"),
    ];
    let id = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        for (id, text) in items {
            let t = wide(text);
            let _ = AppendMenuW(menu, MF_STRING, id as usize, PCWSTR(t.as_ptr()));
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

/// As any menu opens: grey what cannot apply, tick what is on. Every item is
/// in the menu bar, so the whole bar is set each time.
fn init_menu(hwnd: HWND, app: &App) {
    let bar = unsafe { GetMenu(hwnd) };
    let enable = |id: i32, on: bool| unsafe {
        let _ = EnableMenuItem(
            bar,
            id as u32,
            MF_BYCOMMAND | if on { MF_ENABLED } else { MF_GRAYED },
        );
    };
    let song = chosen(hwnd, app).is_some();
    enable(IDM_SIGN_OUT, app.signed_in);
    enable(IDM_PLAY, song);
    enable(IDM_OPEN_PAGE, song);
    enable(IDM_COPY_LINK, song);
    enable(IDM_CREDITS, app.signed_in);
    enable(IDM_MORE_CREDITS, app.signed_in);
    enable(IDM_REFRESH, app.signed_in);
    unsafe {
        let _ = CheckMenuItem(
            bar,
            IDM_SOUNDS as u32,
            (MF_BYCOMMAND
                | if app.cfg.sounds {
                    MF_CHECKED
                } else {
                    MF_UNCHECKED
                })
            .0,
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
}

/// The main window's shortcuts. F1 is the dialog's own, as WM_HELP.
fn shortcut(key: u16) -> Option<i32> {
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    if down(VK_MENU) || down(VK_SHIFT) {
        return None;
    }
    if !down(VK_CONTROL) {
        return (key == VK_F5.0).then_some(IDM_REFRESH);
    }
    match key as u8 {
        b'I' => Some(IDM_CREDITS),
        _ => None,
    }
}

fn save(hwnd: HWND, app: &App) -> bool {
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
    crate::announce::say(hwnd, text);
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
        assert_eq!(letters.len(), 10, "{letters:?}");
        let mut sorted = letters.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), letters.len(), "{letters:?}");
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

    /// The IDs in ui.rs are the template's.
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
            ("IDC_STATUS", IDC_STATUS),
            ("IDC_LIST", IDC_LIST),
            ("IDC_PLAY", IDC_PLAY),
            ("IDC_REFRESH", IDC_REFRESH),
            ("IDM_SIGN_IN", IDM_SIGN_IN),
            ("IDM_SIGN_OUT", IDM_SIGN_OUT),
            ("IDM_EXIT", IDM_EXIT),
            ("IDM_PLAY", IDM_PLAY),
            ("IDM_OPEN_PAGE", IDM_OPEN_PAGE),
            ("IDM_COPY_LINK", IDM_COPY_LINK),
            ("IDM_CREDITS", IDM_CREDITS),
            ("IDM_MORE_CREDITS", IDM_MORE_CREDITS),
            ("IDM_REFRESH", IDM_REFRESH),
            ("IDM_SOUNDS", IDM_SOUNDS),
            ("IDM_VOLUME_QUIET", IDM_VOLUME_QUIET),
            ("IDM_VOLUME_NORMAL", IDM_VOLUME_NORMAL),
            ("IDM_VOLUME_LOUD", IDM_VOLUME_LOUD),
            ("IDM_HELP", IDM_HELP),
            ("IDM_ABOUT", IDM_ABOUT),
        ] {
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
}
