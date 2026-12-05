//! Phase 2b probe: opens suno.com in a hidden WebView2, not signed in, finds
//! a public song, opens its page, and reports how its player is built: the
//! audio elements, the buttons, and what happens on pressing play. Signed
//! links are never printed: an address is shown as its host and the shape of
//! its path, with the song's ID replaced.
//!
//! cargo run -- [song id]

use std::sync::mpsc;
use std::time::{Duration, Instant};

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler, CoreWebView2EnvironmentOptions,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    ExecuteScriptCompletedHandler, NavigationCompletedEventHandler, wait_with_pump,
};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

type CreateInternal = unsafe extern "system" fn(
    bool,
    i32,
    PCWSTR,
    *mut core::ffi::c_void,
    *mut core::ffi::c_void,
) -> HRESULT;

/// The Evergreen WebView2 runtime's folder, from EdgeUpdate's record.
fn runtime_dir() -> Option<String> {
    use windows::Win32::System::Registry::*;
    let key = r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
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
        let s = String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]);
        Some(s)
    };
    for (root, sub) in [
        (HKEY_LOCAL_MACHINE, key.to_string()),
        (HKEY_CURRENT_USER, key.replace(r"WOW6432Node\", "")),
    ] {
        if let (Some(loc), Some(pv)) = (read(root, &sub, "location"), read(root, &sub, "pv")) {
            let dir = format!(r"{loc}\{pv}");
            if std::path::Path::new(&format!(r"{dir}\msedgewebview2.exe")).exists() {
                return Some(dir);
            }
        }
    }
    None
}

fn environment(data: &str) -> Result<ICoreWebView2Environment> {
    let dir = runtime_dir().ok_or_else(|| Error::new(E_FAIL, "no WebView2 runtime"))?;
    let dll = format!(r"{dir}\EBWebView\x64\EmbeddedBrowserWebView.dll");
    let create: CreateInternal = unsafe {
        let m = LoadLibraryW(&HSTRING::from(dll))?;
        let f = GetProcAddress(m, s!("CreateWebViewEnvironmentWithOptionsInternal"))
            .ok_or_else(|| Error::new(E_FAIL, "no export"))?;
        std::mem::transmute(f)
    };
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        options.set_additional_browser_arguments("--autoplay-policy=no-user-gesture-required".into());
    }
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let data = HSTRING::from(data);
    let (tx, rx) = mpsc::channel();
    CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            create(true, 0, PCWSTR(data.as_ptr()), options.as_raw(), handler.as_raw())
                .ok()
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |hr, env| {
            hr?;
            let _ = tx.send(env.ok_or_else(|| Error::from(E_POINTER)));
            Ok(())
        }),
    )
    .map_err(|e| Error::new(E_FAIL, format!("{e:?}")))?;
    rx.recv().unwrap()
}

/// Pumps messages for `ms`.
fn pump(ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    let mut msg = MSG::default();
    while Instant::now() < end {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn eval(w: &ICoreWebView2, js: &str) -> String {
    let (tx, rx) = mpsc::channel();
    let js = HSTRING::from(js);
    let w = w.clone();
    let r = ExecuteScriptCompletedHandler::wait_for_async_operation(
        Box::new(move |h| unsafe {
            w.ExecuteScript(PCWSTR(js.as_ptr()), &h)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |hr, result| {
            let _ = tx.send(match hr {
                Ok(()) => result,
                Err(e) => format!("error {e}"),
            });
            Ok(())
        }),
    );
    match r {
        Ok(()) => rx.recv().unwrap_or_default(),
        Err(e) => format!("error {e:?}"),
    }
}

fn navigate(w: &ICoreWebView2, url: &str) {
    let (tx, rx) = mpsc::channel();
    let h = NavigationCompletedEventHandler::create(Box::new(move |_, _| {
        let _ = tx.send(());
        Ok(())
    }));
    let mut token = 0;
    unsafe {
        w.add_NavigationCompleted(&h, &mut token).unwrap();
        w.Navigate(&HSTRING::from(url)).unwrap();
    }
    let _ = wait_with_pump(rx);
    unsafe {
        let _ = w.remove_NavigationCompleted(token);
    }
}

/// JSON string results come back quoted; this unquotes them.
fn unquote(s: &str) -> String {
    serde_unquote(s)
}

fn serde_unquote(s: &str) -> String {
    // A JSON string: strip quotes and the common escapes, enough to read.
    let t = s.trim();
    if t.starts_with('"') && t.ends_with('"') && t.len() >= 2 {
        t[1..t.len() - 1]
            .replace("\\n", "\n")
            .replace("\\\"", "\"")
            .replace("\\\\", "\\")
    } else {
        t.to_string()
    }
}

/// Shared by every report: an address shown without its secrets.
const MASK: &str = r#"
function mask(u) {
  if (!u) return String(u);
  try {
    const x = new URL(u, location.href);
    let p = x.pathname.replace(/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/g, '<id>');
    return x.protocol + '//' + x.host + p + (x.search ? ' ?' + [...x.searchParams.keys()].join('&') : '');
  } catch (e) { return 'unparsable'; }
}
"#;

/// Run in every page before its own scripts: remembers every media element
/// that plays, even one never put in the page.
const HOOK: &str = r#"
window.__media = [];
// What the page is sent: each reply's address, masked, and the shape of its
// JSON (keys, and the keys of the first item of each list), never tokens.
window.__heard = [];
const _fetch = window.fetch;
window.fetch = async function (input, init) {
  const r = await _fetch.apply(this, arguments);
  try {
    const u = typeof input === 'string' ? input : (input && input.url) || '';
    const c = r.clone();
    const ct = c.headers.get('content-type') || '';
    if (ct.includes('json')) {
      c.json().then(j => {
        const shape = (v, d) => {
          if (Array.isArray(v)) return '[' + v.length + (v.length ? ' of ' + shape(v[0], d + 1) : '') + ']';
          if (v && typeof v === 'object') return d > 2 ? '{..}' : '{' + Object.keys(v).slice(0, 40).map(k => k + (Array.isArray(v[k]) || (v[k] && typeof v[k] === 'object') ? ':' + shape(v[k], d + 1) : '')).join(',') + '}';
          return typeof v;
        };
        window.__heard.push({ u, m: (init && init.method) || 'GET', s: r.status, shape: shape(j, 0), j });
      }).catch(() => {});
    }
  } catch (e) {}
  return r;
};
const _play = HTMLMediaElement.prototype.play;
HTMLMediaElement.prototype.play = function () {
  if (!window.__media.includes(this)) window.__media.push(this);
  return _play.apply(this, arguments);
};
"#;

fn main() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let data = std::env::current_dir()
        .unwrap()
        .join(std::env::var("PROBE_DATA").unwrap_or(r"..\..\test-data\web-probe".into()))
        .to_string_lossy()
        .into_owned();
    let env = environment(&data)?;
    println!("environment made");
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("web probe"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            1200,
            900,
            None,
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )?
    };
    let (tx, rx) = mpsc::channel();
    let env2 = env.clone();
    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |h| unsafe {
            env2.CreateCoreWebView2Controller(hwnd, &h)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |hr, c| {
            hr?;
            let _ = tx.send(c.unwrap());
            Ok(())
        }),
    )
    .map_err(|e| Error::new(E_FAIL, format!("{e:?}")))?;
    let controller: ICoreWebView2Controller = rx.recv().unwrap();
    unsafe {
        controller.SetBounds(RECT {
            left: 0,
            top: 0,
            right: 1200,
            bottom: 900,
        })?;
        controller.SetIsVisible(true)?;
    }
    let w = unsafe { controller.CoreWebView2()? };
    println!("controller made");
    unsafe {
        if let Ok(w8) = w.cast::<ICoreWebView2_8>() {
            let _ = w8.SetIsMuted(true);
        }
        let hook = HSTRING::from(HOOK);
        let (tx, rx) = mpsc::channel();
        let w2 = w.clone();
        let _ = AddScriptToExecuteOnDocumentCreatedCompletedHandler::wait_for_async_operation(
            Box::new(move |h| {
                w2.AddScriptToExecuteOnDocumentCreated(PCWSTR(hook.as_ptr()), &h)
                    .map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |hr, _| {
                let _ = tx.send(());
                hr
            }),
        );
        let _ = rx.recv();
    }

    if std::env::var("PROBE_ROUTER").is_ok() {
        navigate(&w, "https://suno.com/explore");
        pump(7000);
        let links = unquote(&eval(&w, r#"JSON.stringify([...new Set([...document.querySelectorAll('a[href*="/song/"]')].map(a => a.getAttribute('href')))].slice(0, 5))"#));
        println!("next: {}", unquote(&eval(&w, "typeof window.next + ' router ' + typeof (window.next && window.next.router) + ' push ' + typeof (window.next && window.next.router && window.next.router.push)")));
        let ids: Vec<String> = links.match_indices("/song/").map(|(i, _)| links[i + 6..i + 42].to_string()).collect();
        let mut ids = ids;
        ids.dedup();
        for id in ids.iter().take(2) {
            let t = Instant::now();
            eval(&w, &format!("window.next.router.push('/song/{id}'); 'ok'"));
            let js = r#"(() => { const b = [...document.querySelectorAll('button')].find(b => /^(Play|Pause)(,|$)/.test(b.getAttribute('aria-label')||'')); return location.pathname.slice(0, 12) + ' ' + (b ? b.getAttribute('aria-label') : 'none'); })()"#;
            let mut pressed = false;
            for _ in 0..60 {
                pump(100);
                let r = unquote(&eval(&w, js));
                if !pressed && r.contains(&id[..6]) && r.contains("Play") {
                    eval(&w, r#"[...document.querySelectorAll('button')].find(b => /^Play(,|$)/.test(b.getAttribute('aria-label')||'')).click(); 'ok'"#);
                    pressed = true;
                    println!("  pressed at {} ms", t.elapsed().as_millis());
                }
                let a = unquote(&eval(&w, "(() => { const a = document.getElementById('active-audio-play'); return a ? (a.paused ? 'paused ' : 'playing ') + a.currentTime.toFixed(1) : 'none'; })()"));
                if t.elapsed().as_millis() > 5800 { println!("  gave up: page {r} audio {a}"); break; }
                if pressed && a.starts_with("playing") {
                    println!("  song {}: sound at {} ms", &id[..6], t.elapsed().as_millis());
                    break;
                }
            }
        }
        return Ok(());
    }
    // Read-only look at a page: PROBE_PAGE=<url>, optionally PROBE_OPEN=<regex> to press the
    // first button whose label or text matches (a menu, never an action), then list again.
    if let Ok(url) = std::env::var("PROBE_PAGE") {
        navigate(&w, &url);
        pump(9000);
        let list = r#"(() => {
  const out = ['page: ' + location.pathname + ' | ' + document.title];
  const name = e => ((e.getAttribute('aria-label') || '') + ' / ' + (e.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 40) + (e.getAttribute('data-testid') ? ' testid=' + e.getAttribute('data-testid') : '') + (e.getAttribute('aria-haspopup') ? ' haspopup=' + e.getAttribute('aria-haspopup') : ''));
  out.push('links to playlists: ' + [...new Set([...document.querySelectorAll('a[href*="/playlist/"]')].map(a => a.getAttribute('href') + ' ' + (a.textContent||'').trim().slice(0, 30)))].slice(0, 10).join(' | '));
  const btns = [...document.querySelectorAll('button, [role=button], [role=menuitem], [role=menuitemradio], [role=option], [role=switch], input, textarea, [contenteditable=true]')];
  out.push('controls: ' + btns.length);
  for (const b of btns.slice(0, 120)) out.push('  ' + b.tagName + (b.getAttribute('role') ? ' role=' + b.getAttribute('role') : '') + (b.type ? ' type=' + b.type : '') + ' : ' + name(b) + (b.value && b.tagName === 'INPUT' ? ' value=' + b.value.slice(0, 30) : ''));
  const dialogs = [...document.querySelectorAll('[role=dialog], [role=menu], [role=listbox]')];
  out.push('dialogs and menus: ' + dialogs.map(d => d.getAttribute('role') + ':' + (d.getAttribute('aria-label') || (d.textContent||'').trim().slice(0, 80))).join(' | '));
  return out.join('\n');
})()"#;
        println!("{}", serde_unquote(&eval(&w, list)));
        if let Ok(re) = std::env::var("PROBE_OPEN") {
            let js = format!(
                r#"(() => {{ const re = new RegExp({re:?}, 'i'); const b = [...document.querySelectorAll('button, [role=button]')].find(b => re.test((b.getAttribute('aria-label')||'') + ' ' + (b.textContent||'').trim())); if (!b) return 'nothing matches'; const o = {{bubbles: true, cancelable: true, pointerType: 'mouse', button: 0, isPrimary: true}}; b.dispatchEvent(new PointerEvent('pointerdown', o)); b.dispatchEvent(new PointerEvent('pointerup', o)); b.dispatchEvent(new MouseEvent('click', o)); return 'opened: ' + (b.getAttribute('aria-label') || b.textContent.trim().slice(0, 40)); }})()"#
            );
            println!("--- {} ---", unquote(&eval(&w, &js)));
            pump(2500);
            println!("{}", serde_unquote(&eval(&w, list)));
        }
        // PROBE_JS=<file>: scripts separated by lines of "----", each run in turn, 2.5 s apart.
        if let Ok(file) = std::env::var("PROBE_JS") {
            let all = std::fs::read_to_string(file).unwrap();
            for js in all.split("\n----\n") {
                println!("--- script ---\n{}", serde_unquote(&eval(&w, js)));
                pump(2500);
            }
        }
        return Ok(());
    }
    if std::env::var("PROBE_SIGNIN").is_ok() {
        for url in ["https://suno.com/", "https://suno.com/sign-in", "https://suno.com/login"] {
            navigate(&w, url);
            pump(6000);
            println!("{url} -> {}", unquote(&eval(&w, "location.host + location.pathname + ' | ' + document.title + ' | Clerk: ' + typeof window.Clerk + ', loaded ' + (window.Clerk && window.Clerk.loaded) + ', user ' + !!(window.Clerk && window.Clerk.user) + ' | sign-in buttons: ' + [...document.querySelectorAll('a,button')].filter(b => /sign in|log in|sign up/i.test(b.textContent + ' ' + (b.getAttribute('aria-label')||''))).map(b => b.tagName + ':' + b.textContent.trim().slice(0,20) + ':' + (b.getAttribute('href')||'')).slice(0,5).join(', ')")));
        }
        return Ok(());
    }
    let id = match std::env::args().nth(1) {
        Some(id) => id,
        None => {
            navigate(&w, &std::env::var("PROBE_HOME").unwrap_or("https://suno.com/explore".into()));
            pump(8000);
            let links = eval(
                &w,
                r#"JSON.stringify([...new Set([...document.querySelectorAll('a[href*="/song/"]')].map(a => a.getAttribute('href')))].slice(0, 5))"#,
            );
            println!("home page title: {}", eval(&w, "document.title"));
            let links = unquote(&links);
            println!("song links found: {}", links.matches("/song/").count());
            let Some(at) = links.find("/song/") else {
                println!("no song found");
                return Ok(());
            };
            let id = links[at + 6..at + 42].to_string();
            println!("public song: {id}");
            id
        }
    };
    navigate(&w, &format!("https://suno.com/song/{id}"));
    pump(8000);
    let report = format!(
        r#"{MASK}
(() => {{
  const out = [];
  out.push('title: ' + document.title);
  for (const m of document.querySelectorAll('meta[property^="og:"], meta[name^="twitter:"]'))
    out.push('meta ' + (m.getAttribute('property') || m.getAttribute('name')) + ' = ' + (/audio|video|url|image/.test(m.getAttribute('property')||m.getAttribute('name')) ? mask(m.content) : m.content.slice(0, 60)));
  const audios = [...new Set([...document.querySelectorAll('audio, video'), ...(window.__media || [])])];
  out.push('audio and video elements: ' + audios.length);
  for (const a of audios) out.push('  ' + a.tagName + ' id=' + a.id + ' src=' + mask(a.currentSrc || a.src) + ' paused=' + a.paused + ' duration=' + a.duration);
  const btns = [...document.querySelectorAll('button, [role=button]')];
  out.push('buttons: ' + btns.length);
  for (const b of btns.filter(b => /play|pause/i.test((b.getAttribute('aria-label')||'') + ' ' + (b.textContent||'') + ' ' + (b.getAttribute('data-testid')||''))).slice(0, 15))
    out.push('  play-ish: label=' + b.getAttribute('aria-label') + ' testid=' + b.getAttribute('data-testid') + ' text=' + (b.textContent||'').trim().slice(0, 30) + ' class=' + String(b.className).slice(0, 60));
  out.push('labels: ' + btns.map(b => b.getAttribute('aria-label')).filter(Boolean).slice(0, 40).join(' | '));
  return out.join('\n');
}})()"#
    );
    println!("--- the song page, before playing ---");
    println!("{}", unquote(&eval(&w, &report)));

    // Watch what the page fetches as it plays: hosts and path shapes only.
    eval(
        &w,
        &format!(
            r#"{MASK}
window.__seen = [];
const po = new PerformanceObserver(l => {{ for (const e of l.getEntries()) if (/audio|media|mp3|m4a|cdn|stream/i.test(e.name) || e.initiatorType === 'audio' || e.initiatorType === 'other') window.__seen.push(e.initiatorType + ' ' + mask(e.name)); }});
po.observe({{type: 'resource', buffered: false}});
'ok'"#
        ),
    );
    let click = r#"(() => {
  const btns = [...document.querySelectorAll('button, [role=button]')];
  const b = btns.find(b => /^play/i.test(b.getAttribute('aria-label')||'')) || btns.find(b => /play/i.test(b.getAttribute('aria-label')||'') && !/playlist/i.test(b.getAttribute('aria-label')||''));
  if (!b) return 'no play button';
  b.click();
  return 'clicked: ' + b.getAttribute('aria-label');
})()"#;
    println!("--- pressing play ---");
    println!("{}", unquote(&eval(&w, click)));
    pump(5000);
    let after = format!(
        r#"{MASK}
(() => {{
  const out = [];
  const audios = [...new Set([...document.querySelectorAll('audio, video'), ...(window.__media || [])])];
  out.push('audio and video elements: ' + audios.length);
  for (const a of audios) out.push('  ' + a.tagName + ' src=' + mask(a.currentSrc || a.src) + ' paused=' + a.paused + ' time=' + a.currentTime.toFixed(1) + ' duration=' + a.duration + ' rate=' + a.playbackRate + ' volume=' + a.volume + ' inDocument=' + document.contains(a));
  out.push('fetched while playing: ' + [...new Set(window.__seen)].slice(0, 15).join('\n  '));
  out.push('labels now: ' + [...document.querySelectorAll('button, [role=button]')].map(b => b.getAttribute('aria-label')).filter(l => l && /play|pause/i.test(l)).slice(0, 10).join(' | '));
  return out.join('\n');
}})()"#
    );
    println!("{}", unquote(&eval(&w, &after)));
    let a = "document.getElementById('active-audio-play')";
    let state = format!("(() => {{ const a = {a}; return 'time=' + a.currentTime.toFixed(1) + ' paused=' + a.paused + ' rate=' + a.playbackRate + ' ended=' + a.ended; }})()");
    eval(&w, &format!("{a}.currentTime = 100; 'ok'"));
    pump(2000);
    println!("after seeking to 100 and 2 s: {}", unquote(&eval(&w, &state)));
    eval(&w, &format!("{a}.playbackRate = 1.5; {a}.preservesPitch = true; 'ok'"));
    pump(2000);
    println!("at 1.5 times, 2 s later: {}", unquote(&eval(&w, &state)));
    eval(&w, &format!("{a}.pause(); 'ok'"));
    pump(1000);
    println!("paused, 1 s later: {}", unquote(&eval(&w, &state)));
    eval(&w, &format!("{a}.currentTime = {a}.duration - 2; {a}.play(); 'ok'"));
    pump(4000);
    println!("near the end, 4 s later: {}", unquote(&eval(&w, &state)));
    println!("page now: {}", unquote(&eval(&w, "location.pathname.replace(/[0-9a-f-]{36}/, '<id>') + ' ' + document.title")));
    let mut playing = false;
    unsafe {
        let w8: Result<ICoreWebView2_8> = w.cast();
        if let Ok(w8) = w8 {
            let mut b = BOOL(0);
            let _ = w8.IsDocumentPlayingAudio(&mut b);
            playing = b.as_bool();
        }
    }
    println!("WebView2 says audio is playing: {playing}");
    Ok(())
}
