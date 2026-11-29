//! Playing songs through suno.com's own player, in a browser hidden inside
//! BlisStudio: log entry 1, option 3, chosen by the user ("I'm willing to
//! take the risk for the cause"), built in phase 2b as an option to turn on.
//!
//! Everything that knows how suno.com is built is in this one module, so it
//! is quick to mend when Suno changes its site, and quick to remove once
//! Suno's MCP server can stream. What it relies on, as `spike\web-probe`
//! found on 29 November 2026:
//!
//! - a song's page is `https://suno.com/song/<id>`, and its first button
//!   whose label starts "Play" (such as "Play, 80K plays") plays it;
//! - the site has one lasting player, `<audio id="active-audio-play">`, which
//!   takes `currentTime`, `playbackRate`, `volume`, `play()` and `pause()`;
//! - at the end of a song it goes back to the start and pauses;
//! - it is not started through `HTMLMediaElement.play`, so its events are
//!   heard on the document instead;
//! - a page seen signed out has a "Log in" button; the sign-in page is
//!   `https://suno.com/sign-in`.
//!
//! The browser is WebView2, the Edge engine that is part of Windows 11. It
//! keeps its own sign-in in `%LOCALAPPDATA%\BlisStudio\Browser`: the user
//! signs in to suno.com in it once, as in any browser. Nothing is copied from
//! the user's own browser, and no header is faked (CLAUDE.md, constraint 5).
//!
//! WebView2 is started without Microsoft's loader DLL, which would have to
//! sit beside the exe: as that loader does, the runtime's folder is read
//! from EdgeUpdate's record and its `EmbeddedBrowserWebView.dll` is asked
//! directly (`CreateWebViewEnvironmentWithOptionsInternal`, documented by
//! Microsoft). The bindings are the `webview2-com` crate (MIT).
//!
//! Everything here runs on the window's thread, which WebView2 requires; its
//! callbacks come through that thread's messages, which every dialog's own
//! loop dispatches.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, CoreWebView2EnvironmentOptions,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    ExecuteScriptCompletedHandler, NavigationCompletedEventHandler, WebMessageReceivedEventHandler,
};
use windows::Win32::Foundation::{E_POINTER, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, s, w};

/// Posted to the window that asked for sign-in once it is known whether it
/// worked: WPARAM 1 if signed in; LPARAM 1 if it was Suno's own sign-in,
/// done in this browser, which signs in to suno.com too.
pub const WM_WEB_SIGNED_IN: u32 = WM_APP + 14;

/// Posted when the user closes the window during Suno's own sign-in, which
/// is then cancelled.
pub const WM_WEB_CLOSED: u32 = WM_APP + 16;

/// Posted to the sign-in window by itself, to come to the front once the
/// menu or message that opened it has finished: until then, Windows gives
/// the main window back its focus.
const WM_FRONT: u32 = WM_APP + 1;

/// Where Suno's own sign-in hands back to BlisStudio, which listens there.
const CALLBACK: &str = "http://127.0.0.1:";

const SIGN_IN_PAGE: &str = "https://suno.com/sign-in";
const HOME_PAGE: &str = "https://suno.com/";
/// Opened out of sight to be ready to play: the part of the site whose
/// router moves from song to song (its home page, seen signed out, is not).
const READY_PAGE: &str = "https://suno.com/explore";

/// How long a song's page may take to show its Play button.
const START_LIMIT: Duration = Duration::from_secs(30);

/// Run in every page before the page's own scripts. It watches the site's
/// player and tells BlisStudio where it is, and offers the few things
/// BlisStudio asks of the page.
const WATCH: &str = r#"
(() => {
  if (window.top !== window) return;
  const post = m => { try { window.chrome.webview.postMessage(JSON.stringify(m)); } catch (e) {} };
  const tell = (a, kind) => post({ kind, at: a.currentTime || 0,
    secs: isFinite(a.duration) ? a.duration : 0, playing: !a.paused });
  // Media events do not bubble, but a listener on the document that
  // captures hears them all, from a player however it was started.
  const ours = e => e.target && e.target.id === 'active-audio-play';
  for (const name of ['playing', 'pause', 'timeupdate', 'durationchange', 'seeked'])
    document.addEventListener(name, e => { if (ours(e)) tell(e.target, 'state'); }, true);
  document.addEventListener('ended', e => { if (ours(e)) tell(e.target, 'ended'); }, true);
  document.addEventListener('error', e => { if (ours(e)) post({ kind: 'error' }); }, true);
  const buttons = () => [...document.querySelectorAll('button, [role=button]')];
  const loggedOut = () => buttons().some(b => /^\s*log in\s*$/i.test(b.textContent || ''));
  let asked = 0;
  window.__blisstudio = {
    // Moves to a song's page as the site itself does, without loading the
    // site again: a second or so, rather than five or more.
    open: id => {
      const a = document.getElementById('active-audio-play');
      if (a) a.pause();
      if (window.next && window.next.router && window.next.router.push) {
        window.next.router.push('/song/' + id);
        window.__blisstudio.start(id);
        return 'moved';
      }
      location.href = '/song/' + id;
      return 'loading';
    },
    // Presses the song's own Play button once it is there. A start for an
    // earlier song gives way to this one.
    start: async id => {
      const mine = ++asked;
      const began = Date.now();
      const wait = ms => new Promise(r => setTimeout(r, ms));
      while (!location.pathname.includes(id) && Date.now() - began < 10000) await wait(100);
      const sounding = () => { const a = document.getElementById('active-audio-play'); return a && !a.paused; };
      // The song's own button is the first that says Play or Pause, such as
      // "Play, 80K plays"; others further down play other things.
      const label = b => b.getAttribute('aria-label') || '';
      const playButton = () => {
        const b = buttons().find(b => /^(Play|Pause)(,|$)/.test(label(b)));
        return b && /^Play/.test(label(b)) ? b : null;
      };
      while (Date.now() - began < 25000) {
        if (mine !== asked) return;
        if (sounding()) { post({ kind: 'started' }); return; }
        const b = playButton();
        // A button pressed before the page is ready does nothing, and still
        // says Play: it is pressed again. Once pressed for real it says
        // Pause, and is left alone while the sound comes.
        if (b && document.readyState === 'complete') {
          b.click();
          post({ kind: 'pressed' });
          await wait(400);
          if (!playButton()) {
            for (let i = 0; i < 50 && !sounding(); i++) await wait(200);
          }
          continue;
        }
        if (Date.now() - began > 8000 && loggedOut()) { post({ kind: 'signed-out' }); return; }
        await wait(200);
      }
      if (mine === asked) post({ kind: loggedOut() ? 'signed-out' : 'no-button' });
    },
    // Whether this page is seen signed in: no "Log in" button once it has
    // settled.
    signedIn: async () => {
      const began = Date.now();
      while (document.readyState !== 'complete' && Date.now() - began < 15000)
        await new Promise(r => setTimeout(r, 200));
      await new Promise(r => setTimeout(r, 2500));
      post({ kind: 'signed-in', value: !loggedOut() });
    },
    audio: () => document.getElementById('active-audio-play'),
  };
})();
"#;

/// What the page last said about the song, and what BlisStudio asked.
struct Song {
    at: f64,
    secs: f64,
    playing: bool,
    /// When `at` was said, so that time moves on between reports.
    stamp: Instant,
    started: bool,
    ended: bool,
    failed: Option<String>,
    opened: Instant,
    /// What the user wants, applied once the page has started: playing or
    /// not, the speed, and the volume in percent.
    want_playing: bool,
    speed: f64,
    volume: u32,
    /// Speed and volume set on the page's player since it started.
    applied: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Doing {
    Nothing,
    /// Loading a song's page, to press its Play button.
    Playing,
    /// The window is shown for the user to sign in to suno.com.
    SigningIn,
    /// The window is shown on Suno's own sign-in, for BlisStudio's
    /// connection to Suno; done when the page reaches CALLBACK.
    SigningInSuno,
    /// Finding out whether the sign-in worked.
    Checking,
}

struct Browser {
    host: HWND,
    controller: ICoreWebView2Controller,
    view: ICoreWebView2,
    doing: Doing,
    song: Option<Song>,
    /// Who to tell when a sign-in has been checked.
    tell: Option<HWND>,
    /// The volume chosen last, in percent, kept from song to song.
    volume: u32,
    /// The song being started.
    song_id: Option<String>,
    /// BlisStudio's main window.
    owner: HWND,
    /// The check under way follows Suno's own sign-in.
    after_suno: bool,
    /// The sign-in window has just been shown, and has yet to be seen in
    /// front.
    to_front: bool,
}

thread_local! {
    static BROWSER: RefCell<Option<Browser>> = const { RefCell::new(None) };
}

/// The browser, if it is running and not already in use further up: a
/// window message can arrive while it is, as when showing its window sends
/// WM_SETFOCUS at once.
fn with<R>(f: impl FnOnce(&mut Browser) -> R) -> Option<R> {
    BROWSER
        .try_with(|b| b.try_borrow_mut().ok()?.as_mut().map(f))
        .ok()
        .flatten()
}

/// The Evergreen WebView2 runtime's folder, from EdgeUpdate's record, for
/// the whole computer or for this user alone. Only a folder that holds the
/// runtime's browser counts: the record can outlive the files.
fn runtime_dir() -> Option<String> {
    const KEY: &str =
        r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    let read = |root: HKEY, sub: &str, name: &str| -> Option<String> {
        let mut buf = vec![0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        unsafe {
            RegGetValueW(
                root,
                &HSTRING::from(sub),
                &HSTRING::from(name),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut _),
                Some(&mut len),
            )
            .ok()
            .ok()?;
        }
        Some(String::from_utf16_lossy(
            &buf[..(len as usize / 2).saturating_sub(1)],
        ))
    };
    [
        (HKEY_LOCAL_MACHINE, KEY.to_string()),
        (HKEY_CURRENT_USER, KEY.replace(r"WOW6432Node\", "")),
    ]
    .into_iter()
    .find_map(|(root, sub)| {
        let dir = format!(
            r"{}\{}",
            read(root, &sub, "location")?,
            read(root, &sub, "pv")?
        );
        std::path::Path::new(&dir)
            .join("msedgewebview2.exe")
            .exists()
            .then_some(dir)
    })
}

const NO_RUNTIME: &str = "Windows' WebView2, which plays songs through Suno's website, is not on this computer. It comes with Windows 11; on Windows 10 it can be installed from Microsoft's website, by searching for WebView2 Runtime.";

type CreateInternal = unsafe extern "system" fn(
    bool,
    i32,
    PCWSTR,
    *mut core::ffi::c_void,
    *mut core::ffi::c_void,
) -> windows::core::HRESULT;

fn environment() -> Result<ICoreWebView2Environment, String> {
    let dir = runtime_dir().ok_or(NO_RUNTIME)?;
    let arch = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    };
    let dll = format!(r"{dir}\EBWebView\{arch}\EmbeddedBrowserWebView.dll");
    let create: CreateInternal = unsafe {
        let module = LoadLibraryW(&HSTRING::from(dll)).map_err(|_| NO_RUNTIME)?;
        let f = GetProcAddress(module, s!("CreateWebViewEnvironmentWithOptionsInternal"))
            .ok_or(NO_RUNTIME)?;
        std::mem::transmute::<unsafe extern "system" fn() -> isize, CreateInternal>(f)
    };
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        // The page's player is started by BlisStudio, not by a click.
        options.set_additional_browser_arguments(
            "--autoplay-policy=no-user-gesture-required".to_string(),
        );
    }
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let data = HSTRING::from(crate::config::local_dir().join("Browser").as_os_str());
    let (tx, rx) = std::sync::mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            // Evergreen (0), and handed on to a runtime already running for
            // this folder, as Microsoft's loader does.
            create(
                true,
                0,
                PCWSTR(data.as_ptr()),
                options.as_raw(),
                handler.as_raw(),
            )
            .ok()
            .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |hr, env| {
            hr?;
            let _ = tx.send(env.ok_or_else(|| windows::core::Error::from(E_POINTER)));
            Ok(())
        }),
    )
    .map_err(|e| format!("WebView2 would not start ({e:?})."))?;
    rx.recv()
        .map_err(|_| "WebView2 would not start.".to_string())?
        .map_err(|e| format!("WebView2 would not start: {}", e.message()))
}

fn class() -> PCWSTR {
    w!("BlisStudioBrowser")
}

/// The browser, started now if it is not yet running. A second or so the
/// first time.
fn ensure(owner: HWND) -> Result<(), String> {
    if BROWSER.with(|b| b.borrow().is_some()) {
        return Ok(());
    }
    let env = environment()?;
    let host = unsafe {
        let instance = GetModuleHandleW(None).map_err(|e| e.message())?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(host_proc),
            hInstance: instance.into(),
            lpszClassName: class(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        // Never shown except to sign in. Not owned by the main window: when
        // it was, focus given to the page went back to the main window two
        // seconds later, every time (seen with the a11y probe, 29 November;
        // the user had to click into the page in the milestone 2b test).
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class(),
            w!("Sign in to Suno, Alt+F4 closes - BlisStudio"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1100,
            800,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .map_err(|e| e.message())?
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let made = CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            env.CreateCoreWebView2Controller(host, &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |hr, c| {
            hr?;
            let _ = tx.send(c.ok_or_else(|| windows::core::Error::from(E_POINTER)));
            Ok(())
        }),
    );
    let controller = match made.ok().and_then(|_| rx.recv().ok()) {
        Some(Ok(c)) => c,
        _ => unsafe {
            let _ = DestroyWindow(host);
            return Err("WebView2 would not open a page.".into());
        },
    };
    let view = unsafe { controller.CoreWebView2() }.map_err(|e| e.message())?;
    unsafe {
        let _ = controller.SetIsVisible(true);
        // Tried out unheard, as BlisStudio's own player is.
        if std::env::var_os("BLISSTUDIO_SILENT").is_some()
            && let Ok(v) = view.cast::<ICoreWebView2_8>()
        {
            let _ = v.SetIsMuted(true);
        }
        fit(host, &controller);
        if let Ok(settings) = view.Settings() {
            let _ = settings.SetAreDevToolsEnabled(false);
            let _ = settings.SetIsStatusBarEnabled(false);
        }
        let watch = HSTRING::from(WATCH);
        let v = view.clone();
        let _ = AddScriptToExecuteOnDocumentCreatedCompletedHandler::wait_for_async_operation(
            Box::new(move |h| {
                v.AddScriptToExecuteOnDocumentCreated(PCWSTR(watch.as_ptr()), &h)
                    .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(|hr, _| hr),
        );
        let mut token = 0;
        let _ = view.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(|_, args| {
                if let Some(args) = args {
                    let mut text = PWSTR::null();
                    if args.TryGetWebMessageAsString(&mut text).is_ok() {
                        let text = webview2_com::take_pwstr(text);
                        heard(&text);
                    }
                }
                Ok(())
            })),
            &mut token,
        );
        let _ = view.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(|_, args| {
                let mut ok = windows::core::BOOL(1);
                if let Some(args) = args {
                    let _ = args.IsSuccess(&mut ok);
                }
                navigated(ok.as_bool());
                Ok(())
            })),
            &mut token,
        );
    }
    BROWSER.with(|b| {
        *b.borrow_mut() = Some(Browser {
            host,
            controller,
            view,
            doing: Doing::Nothing,
            song: None,
            tell: None,
            volume: 100,
            song_id: None,
            owner,
            after_suno: false,
            to_front: false,
        })
    });
    Ok(())
}

fn fit(host: HWND, controller: &ICoreWebView2Controller) {
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(host, &mut r);
        let _ = controller.SetBounds(r);
    }
}

/// Runs `js` in the page, not waiting for it.
fn run(view: &ICoreWebView2, js: &str) {
    let js = HSTRING::from(js);
    unsafe {
        let _ = view.ExecuteScript(
            PCWSTR(js.as_ptr()),
            &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
        );
    }
}

fn go(view: &ICoreWebView2, url: &str) {
    unsafe {
        let _ = view.Navigate(&HSTRING::from(url));
    }
}

/// Development only: with BLISSTUDIO_WEB_LOG set, what the page says goes
/// to `web.log` in BlisStudio's own folder. Times and kinds only: no address.
fn log(text: &str) {
    if std::env::var_os("BLISSTUDIO_WEB_LOG").is_some() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(crate::config::local_dir().join("web.log"))
        {
            thread_local!(static T0: Instant = Instant::now());
            let ms = T0.with(|t| t.elapsed().as_millis());
            let _ = writeln!(f, "{ms:>6} ms {text}");
        }
    }
}

/// A page has loaded, or failed to.
fn navigated(ok: bool) {
    log(&format!("navigated ok={ok}"));
    with(|b| {
        if matches!(b.doing, Doing::SigningIn | Doing::SigningInSuno) {
            focus_page(b);
        }
    });
    with(|b| match b.doing {
        Doing::Playing => {
            if !ok {
                if let Some(s) = &mut b.song {
                    s.failed = Some(
                        "suno.com could not be reached. Check your internet connection, then try again."
                            .into(),
                    );
                }
                b.doing = Doing::Nothing;
            } else if let Some(id) = &b.song_id {
                run(
                    &b.view,
                    &format!("window.__blisstudio && window.__blisstudio.start('{id}')"),
                );
            }
        }
        Doing::Checking => {
            if ok {
                run(
                    &b.view,
                    "window.__blisstudio && window.__blisstudio.signedIn()",
                );
            } else {
                b.doing = Doing::Nothing;
                tell(b, false);
            }
        }
        // Signed in, the site moves on from its sign-in page by itself: the
        // window then goes, without the user having to close it.
        // Suno's own sign-in has handed back to BlisStudio: the window goes,
        // and whether suno.com is signed in too is found out of sight.
        Doing::SigningInSuno => {
            if source(&b.view).is_some_and(|u| u.starts_with(CALLBACK)) {
                hide(b);
                b.doing = Doing::Checking;
                b.after_suno = true;
                go(&b.view, HOME_PAGE);
            }
        }
        Doing::SigningIn => {
            if ok && let Some(url) = source(&b.view) {
                let on_suno = url.starts_with("https://suno.com/");
                if on_suno && !url.starts_with(SIGN_IN_PAGE) {
                    run(
                        &b.view,
                        "window.__blisstudio && window.__blisstudio.signedIn()",
                    );
                }
            }
        }
        Doing::Nothing => {}
    });
}

fn source(view: &ICoreWebView2) -> Option<String> {
    let mut p = PWSTR::null();
    unsafe { view.Source(&mut p).ok()? };
    Some(webview2_com::take_pwstr(p))
}

fn tell(b: &mut Browser, signed_in: bool) {
    let after_suno = std::mem::take(&mut b.after_suno);
    if let Some(to) = b.tell.take() {
        unsafe {
            let _ = PostMessageW(
                Some(to),
                WM_WEB_SIGNED_IN,
                WPARAM(signed_in as usize),
                LPARAM(after_suno as isize),
            );
        }
    }
}

/// Keyboard focus into the page, when the sign-in window is the one in
/// front. WebView2 never takes focus by itself when a page loads (by
/// design, Microsoft says), and asking before the first page has loaded does
/// nothing, so this is done on every page of the sign-in. Not while another
/// window is in front, such as Apple's own sign-in window.
fn focus_page(b: &mut Browser) {
    unsafe {
        if b.to_front && IsWindowVisible(b.host).as_bool() {
            let _ = SetForegroundWindow(b.host);
        }
        if GetForegroundWindow() == b.host {
            b.to_front = false;
            let _ = b
                .controller
                .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }
}

/// What the page said.
fn heard(text: &str) {
    log(text);
    let Ok(m) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    let kind = m["kind"].as_str().unwrap_or_default();
    with(|b| {
        if kind == "signed-in" {
            let yes = m["value"].as_bool().unwrap_or(false);
            match b.doing {
                Doing::Checking => {
                    b.doing = Doing::Nothing;
                    tell(b, yes);
                }
                Doing::SigningIn if yes => {
                    b.doing = Doing::Nothing;
                    hide(b);
                    tell(b, true);
                }
                _ => {}
            }
            return;
        }
        if b.doing != Doing::Playing && !matches!(kind, "state" | "ended") {
            return;
        }
        let view = b.view.clone();
        let Some(s) = &mut b.song else { return };
        match kind {
            "started" => {
                s.started = true;
                b.doing = Doing::Nothing;
            }
            "signed-out" => {
                s.failed = Some("suno.com would not show this song, as BlisStudio's browser is not signed in to suno.com. Choose Sign in to suno.com for streaming, in the File menu, then try again.".into());
                b.doing = Doing::Nothing;
            }
            "no-button" => {
                s.failed = Some("suno.com showed no Play button for this song. Suno may have changed its site. Song, Open on suno.com, plays it in your own browser.".into());
                b.doing = Doing::Nothing;
            }
            "error" => {
                s.failed = Some("suno.com could not play this song.".into());
            }
            "state" | "ended" if s.started => {
                let at = m["at"].as_f64().unwrap_or(0.0);
                let secs = m["secs"].as_f64().unwrap_or(0.0);
                let playing = m["playing"].as_bool().unwrap_or(false);
                // The site goes back to the start and pauses at the end; its
                // "ended" may not come, so that is the end too.
                let was_near_end = s.playing && s.secs > 0.0 && s.at > s.secs - 1.5;
                if kind == "ended" || (was_near_end && !playing && at < 1.0) {
                    s.ended = true;
                    s.want_playing = false;
                }
                s.at = at;
                if secs > 0.0 {
                    s.secs = secs;
                }
                s.playing = playing;
                s.stamp = Instant::now();
                if playing && !s.applied {
                    s.applied = true;
                    run(
                        &view,
                        &format!(
                            "(() => {{ const a = window.__blisstudio.audio(); if (!a) return; a.preservesPitch = true; a.playbackRate = {}; a.volume = {}; if ({}) a.pause(); }})()",
                            s.speed,
                            s.volume as f64 / 100.0,
                            !s.want_playing
                        ),
                    );
                    // Development only: to see the end of a song without
                    // waiting for it.
                    if std::env::var_os("BLISSTUDIO_PROBE_END").is_some() && s.secs > 5.0 {
                        run(
                            &view,
                            &format!(
                                "window.__blisstudio.audio().currentTime = {};",
                                s.secs - 3.0
                            ),
                        );
                    }
                }
            }
            _ => {}
        }
    });
}

/// Starts the browser and opens suno.com out of sight, so that the first
/// song played starts within a second or two. When songs play through the
/// website, this is done as BlisStudio starts. Nothing is said.
pub fn warm(owner: HWND) {
    if ensure(owner).is_ok() {
        with(|b| {
            if source(&b.view).is_none_or(|u| !u.starts_with("https://suno.com/")) {
                go(&b.view, READY_PAGE);
            }
        });
    }
}

/// Opens the browser window for the user to sign in to suno.com. When it is
/// known whether that worked, `owner` is sent WM_WEB_SIGNED_IN. Err: why the
/// browser could not start, in words.
pub fn sign_in(owner: HWND) -> Result<(), String> {
    show_sign_in(owner, SIGN_IN_PAGE, Doing::SigningIn)
}

/// Opens Suno's own sign-in page, for BlisStudio's connection to Suno, in
/// the same window, so that one sign-in serves both. `url` holds the client
/// ID, so it is never logged. Err: the browser could not start.
pub fn sign_in_suno(owner: HWND, url: &str) -> Result<(), String> {
    show_sign_in(owner, url, Doing::SigningInSuno)
}

/// Suno's own sign-in has ended, one way or another: its window goes, if it
/// is still there.
pub fn suno_sign_in_over() {
    with(|b| {
        if b.doing == Doing::SigningInSuno {
            b.doing = Doing::Nothing;
            hide(b);
        }
    });
}

fn show_sign_in(owner: HWND, url: &str, doing: Doing) -> Result<(), String> {
    ensure(owner)?;
    with(|b| {
        b.doing = doing;
        b.tell = Some(owner);
        b.after_suno = false;
        b.to_front = true;
        // Any song playing stops: the window now holds the sign-in page.
        b.song = None;
        go(&b.view, url);
        unsafe {
            let _ = ShowWindow(b.host, SW_SHOWMAXIMIZED);
            let _ = SetForegroundWindow(b.host);
            fit(b.host, &b.controller);
            let _ = PostMessageW(Some(b.host), WM_FRONT, WPARAM(0), LPARAM(0));
        }
    });
    Ok(())
}

/// The sign-in window was closed by the user: whether it worked is found
/// out on suno.com's home page, out of sight.
/// The sign-in window goes, and the main window comes back to the front:
/// the sign-in window is not owned by it, so Windows would not do that.
fn hide(b: &Browser) {
    unsafe {
        let _ = ShowWindow(b.host, SW_HIDE);
        let _ = SetForegroundWindow(b.owner);
    }
}

fn closed(b: &mut Browser) {
    hide(b);
    match b.doing {
        Doing::SigningIn => {
            b.doing = Doing::Checking;
            go(&b.view, HOME_PAGE);
        }
        Doing::SigningInSuno => {
            b.doing = Doing::Nothing;
            if let Some(to) = b.tell.take() {
                unsafe {
                    let _ = PostMessageW(Some(to), WM_WEB_CLOSED, WPARAM(0), LPARAM(0));
                }
            }
        }
        _ => {}
    }
}

unsafe extern "system" fn host_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_SIZE => {
                with(|b| fit(hwnd, &b.controller));
                LRESULT(0)
            }
            WM_FRONT => {
                with(|b| {
                    let _ = SetForegroundWindow(b.host);
                    let _ = SetFocus(Some(b.host));
                    focus_page(b);
                });
                LRESULT(0)
            }
            WM_SETFOCUS => {
                with(|b| {
                    let _ = b
                        .controller
                        .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                });
                LRESULT(0)
            }
            // Closed, never destroyed: the browser stays for playing.
            WM_CLOSE => {
                with(closed);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/// A song playing through suno.com's player, with the same commands as
/// BlisStudio's own player.
pub struct WebPlayer {
    speed: f64,
}

impl WebPlayer {
    /// Loads the song's page out of sight and presses its Play button, at
    /// `speed`. Returns at once; `take_failure` says if it could not play.
    pub fn open(owner: HWND, id: &str, speed: f64) -> Result<WebPlayer, String> {
        // Only an ID goes into the page's script.
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err("Suno gave this song an ID BlisStudio does not understand.".into());
        }
        log("open asked");
        ensure(owner)?;
        log("browser ready");
        let speed = speed.clamp(crate::player::SLOWEST, crate::player::FASTEST);
        with(|b| {
            let now = Instant::now();
            b.song = Some(Song {
                at: 0.0,
                secs: 0.0,
                playing: false,
                stamp: now,
                started: false,
                ended: false,
                failed: None,
                opened: now,
                want_playing: true,
                speed,
                volume: b.volume,
                applied: false,
            });
            b.doing = Doing::Playing;
            b.song_id = Some(id.to_string());
            // Already on suno.com, it moves to the song within the site;
            // otherwise the song's page loads, and starts when it has.
            if source(&b.view).is_some_and(|u| u.starts_with("https://suno.com/")) {
                run(&b.view, &format!("window.__blisstudio.open('{id}')"));
            } else {
                go(&b.view, &format!("https://suno.com/song/{id}"));
            }
        });
        Ok(WebPlayer { speed })
    }

    fn song<R>(&self, f: impl FnOnce(&mut Song, &ICoreWebView2) -> R) -> Option<R> {
        with(|b| {
            let view = b.view.clone();
            b.song.as_mut().map(|s| f(s, &view))
        })
        .flatten()
    }

    /// Asks the page's player to do `js`, with `a` as the player.
    fn tell(&self, js: &str) {
        self.song(|s, view| {
            if s.started {
                run(
                    view,
                    &format!(
                        "(() => {{ const a = window.__blisstudio.audio(); if (a) {{ {js} }} }})()"
                    ),
                );
            }
        });
    }

    /// Whether the sound has begun, so "Please wait" is no longer needed.
    pub fn ready(&self) -> bool {
        self.song(|s, _| s.started && (s.playing || s.secs > 0.0))
            .unwrap_or(true)
    }

    pub fn speed(&self) -> f64 {
        self.speed
    }

    pub fn set_speed(&mut self, speed: f64) -> f64 {
        let step = crate::player::SPEED_STEP;
        self.speed =
            ((speed / step).round() * step).clamp(crate::player::SLOWEST, crate::player::FASTEST);
        let v = self.speed;
        self.song(|s, _| s.speed = v);
        self.tell(&format!("a.preservesPitch = true; a.playbackRate = {v};"));
        v
    }

    pub fn volume(&self) -> u32 {
        self.song(|s, _| s.volume).unwrap_or(100)
    }

    pub fn set_volume(&self, percent: i32) -> u32 {
        let v = percent.clamp(0, 100) as u32;
        self.song(|s, _| s.volume = v);
        with(|b| b.volume = v);
        self.tell(&format!("a.volume = {};", v as f64 / 100.0));
        v
    }

    pub fn secs(&self) -> f64 {
        self.song(|s, _| s.secs).unwrap_or(0.0)
    }

    /// Where playing is: what the page last said, moved on by the time since.
    pub fn at(&self) -> f64 {
        self.song(|s, _| {
            let mut at = s.at;
            if s.playing {
                at += s.stamp.elapsed().as_secs_f64() * s.speed;
            }
            if s.secs > 0.0 { at.min(s.secs) } else { at }
        })
        .unwrap_or(0.0)
    }

    pub fn playing(&self) -> bool {
        self.song(|s, _| s.want_playing).unwrap_or(false)
    }

    pub fn take_ended(&self) -> bool {
        self.song(|s, _| std::mem::take(&mut s.ended))
            .unwrap_or(false)
    }

    pub fn take_failure(&self) -> Option<String> {
        self.song(|s, _| {
            if !s.started && s.failed.is_none() && s.opened.elapsed() > START_LIMIT {
                s.failed = Some(
                    "suno.com took too long to start this song. Check your internet connection, then try again."
                        .into(),
                );
            }
            s.failed.take()
        })
        .unwrap_or_else(|| Some("The song stopped, as the browser was needed to sign in.".into()))
    }

    pub fn play(&self) {
        self.song(|s, _| {
            s.want_playing = true;
            // At the end the site is back at the start, as BlisStudio's own
            // player would be.
            s.ended = false;
        });
        self.tell("a.play();");
    }

    pub fn pause(&self) {
        self.song(|s, _| {
            s.want_playing = false;
            if s.playing {
                s.at += s.stamp.elapsed().as_secs_f64() * s.speed;
            }
            s.playing = false;
            s.stamp = Instant::now();
        });
        self.tell("a.pause();");
    }

    pub fn seek(&self, secs: f64) -> f64 {
        let end = self.secs();
        let to = if end > 0.0 {
            secs.clamp(0.0, end)
        } else {
            secs.max(0.0)
        };
        self.song(|s, _| {
            s.at = to;
            s.stamp = Instant::now();
        });
        self.tell(&format!("a.currentTime = {to};"));
        to
    }
}

impl Drop for WebPlayer {
    /// The song stops when the Play window moves on or closes.
    fn drop(&mut self) {
        self.tell("a.pause();");
        with(|b| {
            if b.doing == Doing::Playing {
                b.doing = Doing::Nothing;
            }
            b.song = None;
        });
    }
}
