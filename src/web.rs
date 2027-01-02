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
    AddScriptToExecuteOnDocumentCreatedCompletedHandler,
    CallDevToolsProtocolMethodCompletedHandler, ClearBrowsingDataCompletedHandler,
    CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, ExecuteScriptCompletedHandler,
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    WebMessageReceivedEventHandler,
};
use windows::Win32::Foundation::{E_POINTER, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, s, w};

/// Posted to the window that asked once it is known whether this browser is
/// signed in to suno.com: WPARAM 1 if it is. LPARAM 1 after Suno's own
/// sign-in, done in this browser, which signs in to suno.com too; LPARAM 2
/// after `check`.
/// How loud songs play, in percent: from the settings at the start, then as
/// last set in the Play window.
pub static VOLUME: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(100);

pub const WM_WEB_SIGNED_IN: u32 = WM_APP + 14;

/// Posted when the user closes the window during Suno's own sign-in, which
/// is then cancelled.
pub const WM_WEB_CLOSED: u32 = WM_APP + 16;

/// Posted when a change made on suno.com's own pages (`act`) is over: WPARAM
/// 1 if it was made. `outcome` then says how it went.
pub const WM_WEB_DONE: u32 = WM_APP + 18;

/// How long a change on suno.com may take before it is given up.
const ACT_TIMER: usize = 1;
const ACT_MS: u32 = 60_000;

/// The hidden pages take 200 MB or more each, so one not used for a while
/// gives its memory back (log entry 34): each looks at itself this often.
const REST_TIMER: usize = 2;
const REST_MS: u32 = 30_000;
/// Each closes after so many looks with nothing to do. Every task loads a page
/// of its own anyway, so little is lost by closing that one after 2 minutes;
/// the songs' page is what makes a song start quickly, so it is given 10.
/// Putting that one to sleep instead (TrySuspend) was tried: suno.com's page
/// did not come back to life, and more memory stayed in use.
const TASKS_RESTS: u32 = 4;
const SONGS_RESTS: u32 = 20;

/// How often a page looks at itself. BLISSTUDIO_PROBE_REST, in milliseconds,
/// makes it sooner (development only).
fn rest_ms() -> u32 {
    crate::dev_var("BLISSTUDIO_PROBE_REST")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(REST_MS)
}

/// Posted to the sign-in window by itself, to come to the front once the
/// menu or message that opened it has finished: until then, Windows gives
/// the main window back its focus.
const WM_FRONT: u32 = WM_APP + 1;

/// Where Suno's own sign-in hands back to BlisStudio, which listens there.
const CALLBACK: &str = "http://127.0.0.1:";

const HOME_PAGE: &str = "https://suno.com/";
/// Opened out of sight to be ready to play: the part of the site whose
/// router moves from song to song (its home page, seen signed out, is not).
const READY_PAGE: &str = "https://suno.com/explore";

/// How long a song's page may take to show its Play button.
const START_LIMIT: Duration = Duration::from_secs(30);

/// How long the page's player has to get over an error.
const TROUBLE_LIMIT: Duration = Duration::from_secs(8);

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
  // The volume BlisStudio wants, given to the player as a song comes, before
  // it sounds: the site starts each one at its own, loud for a moment.
  let volume = null;
  const settle = a => { if (a && volume !== null && Math.abs(a.volume - volume) > 0.001) a.volume = volume; };
  for (const name of ['loadstart', 'loadedmetadata', 'canplay', 'play', 'playing'])
    document.addEventListener(name, e => { if (ours(e)) settle(e.target); }, true);
  // At a song's end, suno.com's own player moves on to a song of its
  // choosing. Nothing may play then until BlisStudio asks: it presses the
  // next song's own Play button, or the Play window's Play (milestone 4b
  // test: a song not in the library played, under a new song's title).
  let hold = false;
  const play = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function () {
    if (hold) { try { this.pause(); } catch (e) {} return Promise.resolve(); }
    return play.apply(this, arguments);
  };
  document.addEventListener('ended', e => { if (ours(e)) { hold = true; tell(e.target, 'ended'); } }, true);
  // The site may start a sound without play(), as an autoplaying player
  // does: held, it is stopped as soon as it sounds (milestone 4c test: a
  // song played on, out of reach, while the Play window still waited).
  document.addEventListener('playing', e => { if (hold && ours(e)) { try { e.target.pause(); } catch (x) {} } }, true);
  document.addEventListener('error', e => { if (ours(e)) post({ kind: 'error', step: 'player error ' + ((e.target.error || {}).code || '') }); }, true);
  // What suno.com's own trash page is sent as it loads, 20 songs at a
  // time with the total: read as it comes, so the whole trash is known
  // without waiting for its rows to show (log entry 12, Q1). Nothing is
  // asked of Suno that the page does not ask itself, and its sign-in stays
  // in the page.
  const heard = { clips: new Map(), end: false, replies: 0, playlists: null, feeds: [], comments: [], posted: null, notes: [] };
  const pageFetch = window.fetch;
  window.fetch = function (input, init) {
    const p = pageFetch.apply(this, arguments);
    try {
      const url = typeof input === 'string' ? input : (input && input.url) || '';
      const method = ((init && init.method) || (input && input.method) || 'GET').toUpperCase();
      if (method === 'POST' && /comment/i.test(url)) {
        // The page's own reply when a comment is posted.
        p.then(r => { heard.posted = r.status; }).catch(() => { heard.posted = 0; });
      } else if (/\/api\/gen\/[^/?]+\/comments/.test(url)) {
        // A song's comments, 20 at a time as the page scrolls; and the
        // page's own reply when a comment is posted.
        if (method === 'GET') p.then(r => r.clone().json()).then(j => { if (j) heard.comments.push(j); }).catch(() => {});
        else if (method === 'POST') p.then(r => { heard.posted = r.status; }).catch(() => { heard.posted = 0; });
      } else if (/\/api\/notification\/v\d+(\?|$)/.test(url) && method === 'GET') {
        // The user's notifications, as the notifications page is sent them.
        p.then(r => r.clone().json()).then(j => { if (j) heard.notes.push(j); }).catch(() => {});
      } else if (/\/api\/clips\/trashed/.test(url)) {
        p.then(r => r.clone().json()).then(j => {
          for (const c of (j && j.clips) || []) if (c && c.id) heard.clips.set(c.id, c);
          // Its total is not to be trusted (it said 0 for 62); a reply with
          // no next page is the end.
          if (j && Array.isArray(j.clips) && (!j.next_cursor || !j.clips.length)) heard.end = true;
          heard.replies++;
        }).catch(() => {});
      } else if (/\/api\/unified\//.test(url)) {
        // Discover: search, Explore, and songs scrolled into a page.
        p.then(r => r.clone().json()).then(j => { if (j) heard.feeds.push(j); }).catch(() => {});
      } else if (/\/api\/playlist\/me/.test(url) && /show_trashed=true/.test(url)) {
        p.then(r => r.clone().json()).then(j => {
          heard.playlists = ((j && j.playlists) || []).filter(x => x && x.is_trashed);
        }).catch(() => {});
      }
    } catch (e) {}
    return p;
  };
  // The same for requests the page makes the older way, which posting a
  // comment may use: their status is noted, and nothing else.
  const xhrOpen = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (method, url) {
    try {
      if (String(method).toUpperCase() === 'POST' && /comment/i.test(String(url))) {
        this.addEventListener('loadend', () => { heard.posted = this.status; });
      }
    } catch (e) {}
    return xhrOpen.apply(this, arguments);
  };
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
          hold = false;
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
    volume: v => { volume = v; settle(document.getElementById('active-audio-play')); },
    audio: () => document.getElementById('active-audio-play'),
    // The Play window's Play, after the end: playing is wanted again.
    release: () => { hold = false; },
    // The Play window has moved on or closed: nothing may sound until
    // BlisStudio asks again.
    // Any start still waiting to press Play gives up too, or the song would
    // play after the Play window said it could not (milestone 17 test).
    stop: () => { asked++; hold = true; const a = document.getElementById('active-audio-play'); if (a) a.pause(); },
    // Makes a change Suno lets apps make only on its own pages: renames,
    // deletes or publishes a playlist, renames or deletes a workspace, as a
    // person would with the page's own menus. Says 'done', with a reason
    // when it did not work.
    act: async t => {
      const wait = ms => new Promise(r => setTimeout(r, ms));
      const until = async (f, ms) => {
        const end = Date.now() + ms;
        for (;;) { const v = await f(); if (v || Date.now() > end) return v; await wait(150); }
      };
      const done = (ok, why, items) => post({ kind: 'done', ok, why: why || '', items: items || null });
      // Each step, for BLISSTUDIO_WEB_LOG.
      const step = s => post({ kind: 'step', step: s });
      step('begun ' + t.kind);
      const label = b => b.getAttribute('aria-label') || '';
      const text = e => (e.textContent || '').trim();
      // The site's menus open on a pointer press, not on a click alone.
      const press = b => {
        const r = b.getBoundingClientRect();
        const o = { bubbles: true, cancelable: true, composed: true, view: window, button: 0, buttons: 1,
          clientX: r.x + r.width / 2, clientY: r.y + r.height / 2, pointerId: 1, pointerType: 'mouse', isPrimary: true };
        b.dispatchEvent(new PointerEvent('pointerdown', o));
        b.dispatchEvent(new MouseEvent('mousedown', o));
        b.focus();
        const up = { ...o, buttons: 0 };
        b.dispatchEvent(new PointerEvent('pointerup', up));
        b.dispatchEvent(new MouseEvent('mouseup', up));
        b.dispatchEvent(new MouseEvent('click', up));
      };
      const choose = async name => {
        const i = await until(() => [...document.querySelectorAll('[role=menuitem]')].find(e => text(e) === name), 5000);
        step((i ? 'chose ' : 'no item ') + name);
        if (i) i.click();
        return i;
      };
      // Text typed into a box the page's own code watches.
      const typeIn = (box, value) => {
        const proto = box.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
        Object.getOwnPropertyDescriptor(proto, 'value').set.call(box, value);
        box.dispatchEvent(new Event('input', { bubbles: true }));
      };
      // A question the page may ask before deleting or publishing: its
      // button that goes ahead is pressed, as the user has already said yes.
      const asking = words => [...document.querySelectorAll('[role=dialog] button, [role=alertdialog] button')]
        .find(b => words.test(text(b)) && !/Ad personalization/.test(b.closest('[role=dialog], [role=alertdialog]').textContent));
      const confirm = async words => {
        const b = await until(() => asking(words), 2500);
        if (b) b.click();
      };
      // Waits for the sign that a change is made, pressing the page's
      // question if one comes meanwhile; it may never come, and is not
      // waited for by itself (milestone 4c test: moving to the trash was
      // slower than renaming, as it waited for a question never asked).
      const finish = async (words, made, ms) => {
        let pressed = false;
        return await until(() => {
          if (made()) return true;
          const b = !pressed && asking(words);
          if (b) { pressed = true; step('question answered'); b.click(); }
          return false;
        }, ms);
      };
      const shown = b => !b.closest('[role=menu]');
      // The trash page's song rows: each Restore button, with the song's ID
      // from the link in its row. The climb stops at the row's edge, where
      // the next Restore button is: a row with no link of its own, as a
      // sound effect's may have, would otherwise take its neighbour's
      // (milestone 8 test: restoring several failed on the first).
      const isRestore = b => /^Restore .* to library$/.test(label(b));
      const rowLink = (b, path) => {
        const sel = 'a[href*="' + (path || '/song/') + '"]';
        let r = b;
        for (let i = 0; i < 8 && r && !r.querySelector(sel); i++) {
          const up = r.parentElement;
          if (!up || [...up.querySelectorAll('button, [role=button]')].filter(isRestore).length > 1) return null;
          r = up;
        }
        const a = r && r.querySelector(sel);
        return a ? { row: r, id: (a.getAttribute('href').match(/[0-9a-f-]{36}/) || [''])[0] } : null;
      };
      const restores = () => buttons().filter(isRestore);
      const same = (a, b) => a.replace(/\s+/g, ' ').trim().toLowerCase() === b.replace(/\s+/g, ' ').trim().toLowerCase();
      // More rows come as the list is scrolled to its end. The page may
      // drop rows scrolled past, so `each` reads them as they go by
      // (milestone 4c test: the songs moved there last were missing). The
      // end is when two rounds bring nothing new.
      //
      // It moves a screenful at a time, so that no row is skipped, and goes
      // on as soon as the rows change rather than after a fixed wait
      // (milestone 4d test: "the trash loading quite slowly"). suno.com
      // fetches 20 at a time; the end is when, at the bottom, nothing new
      // comes for two and a half seconds. Read slowly for a minute, the trash held no
      // more than this finds.
      const loadAll = async (want, each) => {
        const key = () => { const rs = restores(); return rs.length ? (rowLink(rs[rs.length - 1]) || {}).id + ':' + rs.length : ''; };
        for (let i = 0; i < 80; i++) {
          const rs = restores();
          if (each) each();
          const hit = typeof want === 'function' ? want : (b => (rowLink(b) || {}).id === want);
          if (want && rs.some(hit)) return;
          if (!rs.length) return;
          const before = key();
          rs[rs.length - 1].scrollIntoView({ block: 'end' });
          if (await until(() => key() !== before, 2500)) await wait(100);
          else return;
        }
      };
      const playlistsTab = async () => {
        const tab = [...document.querySelectorAll('[role=tab]')].filter(e => text(e) === 'Playlists').pop();
        if (tab) {
          const had = new Set([...document.querySelectorAll('a[href*="/playlist/"]')]);
          tab.click();
          await until(() => heard.playlists || [...document.querySelectorAll('a[href*="/playlist/"]')].some(a => !had.has(a) && text(a)), 2500);
          await wait(300);
        }
        return tab;
      };
      const emptySaid = () => /trash is empty|nothing in|no songs/i.test(document.body.innerText);
      const trash = async t => {
        if (!location.pathname.startsWith('/me/trash')) {
          step('not the trash page: ' + location.pathname);
          return done(false, 'no-page');
        }
        await until(() => restores().length || heard.replies || emptySaid(), 12000);
        // A change needs the rows themselves, which come a moment after
        // suno.com's reply (milestone 8 test: restoring failed at once,
        // with no rows yet, when the reply came first).
        if (t.kind !== 'list-trash') await until(() => restores().length || emptySaid(), 12000);
        if (t.kind === 'restore-song') {
          // By its link to the song; a row with none, as speech's may be,
          // by the title its Restore button names.
          const mine = b => {
            const l = rowLink(b);
            return l ? l.id === t.id : !!t.title && same(label(b), 'Restore ' + t.title + ' to library');
          };
          step('restore: rows at first: ' + restores().slice(0, 6).map(b => label(b) + ' ' + ((rowLink(b) || {}).id || 'no link')).join(' | '));
          await loadAll(mine);
          const b = restores().find(mine);
          if (!b) step('restore: no row for ' + t.id + '; buttons: ' + restores().slice(0, 30).map(b => label(b) + ' ' + ((rowLink(b) || {}).id || 'no link')).join(' | '));
          if (!b) return done(false, loggedOut() ? 'signed-out' : 'not-in-trash');
          b.click();
          const gone = await until(() => !document.contains(b) || /restored/i.test(document.body.innerText), 10000);
          return done(!!gone, gone ? '' : 'unconfirmed');
        }
        // Deleted for good: a song's row, or a playlist's under its tab, has
        // its own "Delete ... permanently" button.
        if (t.kind === 'purge') {
          const path = t.playlist ? '/playlist/' : '/song/';
          if (t.playlist) await playlistsTab(); else await loadAll(t.id);
          const mine = b => (rowLink(b, path) || {}).id === t.id;
          const b = buttons().find(b => /^Delete .* permanently$/i.test(label(b)) && mine(b));
          if (!b) {
            const there = [...document.querySelectorAll('a[href*="' + path + '"]')].some(a => a.getAttribute('href').includes(t.id));
            return done(false, loggedOut() ? 'signed-out' : there ? 'no-item' : 'not-in-trash');
          }
          press(b);
          step('pressed ' + label(b));
          // The row going is the sign it is done. A question may come
          // first: its button that goes ahead is pressed, whatever its
          // words, as the user has already said yes. What it said is kept,
          // to be told if it did not work (milestone 4d test: it did not).
          const row = (rowLink(b) || {}).row;
          const stillThere = () => buttons().some(x => /^Delete .* permanently$/i.test(label(x)) && mine(x));
          let seen = '', answered = false;
          const gone = await until(() => {
            if (!document.contains(b) && (!row || !document.contains(row)) && !stillThere()) return true;
            const d = [...document.querySelectorAll('[role=dialog], [role=alertdialog]')]
              .filter(d => !/Ad personalization/.test(d.textContent || ''))
              .pop();
            if (d) {
              seen = (d.innerText || '').replace(/\s+/g, ' ').trim().slice(0, 300);
              const go = [...d.querySelectorAll('button')]
                .filter(x => !/cancel|keep|close|not now|^no\b|back/i.test(text(x) + ' ' + label(x)))
                .find(x => /delete|remove|confirm|yes|continue|ok/i.test(text(x) + ' ' + label(x)));
              if (go && !answered) { answered = true; step('answered: ' + seen); press(go); }
            }
            return false;
          }, 12000);
          if (gone) return done(true, '');
          return done(false, seen ? 'asked:' + seen : 'unconfirmed');
        }
        if (loggedOut()) return done(false, 'signed-out');
        const items = [];
        // What the page was sent: each song once, with its style, and the
        // rows read as well, as the first 20 may have come with the page.
        const fromHeard = () => {
          for (const c of heard.clips.values()) {
            if (items.some(x => x.id === c.id)) continue;
            const m = c.metadata || {};
            const style = String(m.tags || m.gpt_description_prompt || '').trim().slice(0, 200);
            items.push({ kind: 'song', id: c.id, title: c.title || '', style });
          }
        };
        const known = () => heard.end;
        const collect = () => {
          for (const b of restores()) {
            const l = rowLink(b);
            if (!l || items.some(x => x.id === l.id)) continue;
            const title = label(b).replace(/^Restore /, '').replace(/ to library$/, '');
            let rest = text(l.row);
            if (rest.startsWith(title)) rest = rest.slice(title.length);
            const style = rest.replace(/^v\d[\w.+-]*/i, '').trim().slice(0, 200);
            items.push({ kind: 'song', id: l.id, title, style });
          }
        };
        // Quick: the last row is scrolled to again and again, so the page
        // asks for the next 20, until it says there are no more. Its
        // rows are read along the way too. If it says nothing, the rows
        // alone are read, as before.
        collect();
        fromHeard();
        let quiet = 0;
        for (let i = 0; i < 60 && !known(); i++) {
          // A page still settling has the list before it shows its rows.
          if (!restores().length) await until(() => restores().length, 8000);
          const rs = restores();
          if (!rs.length) break;
          const had = heard.replies;
          const last = (rowLink(rs[rs.length - 1]) || {}).id + ':' + rs.length;
          const now = () => { const r = restores(); return r.length ? (rowLink(r[r.length - 1]) || {}).id + ':' + r.length : ''; };
          // After a quiet round, up to the top and back: a page still
          // settling may not have seen the first scroll (milestone 4f test:
          // asked for just after starting, only the first 20 came).
          if (quiet) { rs[0].scrollIntoView({ block: 'start' }); await wait(400); }
          rs[rs.length - 1].scrollIntoView({ block: 'end' });
          const more = await until(() => heard.replies > had || now() !== last, 2500);
          collect();
          fromHeard();
          if (more) quiet = 0;
          else if (++quiet >= 4) break;
        }
        step('heard ' + heard.clips.size + ' in ' + heard.replies + ' replies' + (heard.end ? ', the end' : ', no end') + ', listed ' + items.length);
        if (!known()) {
          await loadAll(null, collect);
          collect();
          fromHeard();
        }
        // Nothing found, with nothing from suno.com to say so: the page
        // did not load its list, rather than an empty trash.
        if (!items.length && !heard.replies && !emptySaid()) {
          step('no list, and no word of an empty trash');
          return done(false, loggedOut() ? 'signed-out' : 'no-page');
        }
        step('rows without a link of their own: ' + restores().filter(b => !rowLink(b)).map(label).join(' | ') + '; of ' + restores().length);
        const tab = await playlistsTab();
        if (tab && heard.playlists) {
          for (const p of heard.playlists) {
            if (!p.id || items.some(x => x.id === p.id)) continue;
            items.push({ kind: 'playlist', id: p.id, title: p.name || '', style: '' });
          }
        } else if (tab) {
          for (const a of document.querySelectorAll('a[href*="/playlist/"]')) {
            const id = (a.getAttribute('href').match(/[0-9a-f-]{36}/) || [''])[0];
            const name = text(a);
            if (!id || !name || items.some(x => x.id === id)) continue;
            items.push({ kind: 'playlist', id, title: name, style: '' });
          }
        }
        // Heard from suno.com, but never its end: some may be missing.
        return done(true, heard.replies && !heard.end ? 'partial' : '', items);
      };
      // Discover (log entry 18): a page listing songs, creators or
      // playlists, read from what suno.com sends it (/api/unified/: search,
      // Explore, a creator's songs as they scroll in) and from its rows,
      // for the pages built on the server (For you, playlists, creators).
      const read = feeds => {
        const songs = new Map(), creators = new Map(), lists = new Map(), albums = new Map(), genres = new Map();
        const num = v => (typeof v === 'number' ? v : 0);
        const tidy = s => String(s || '').replace(/\s+/g, ' ').trim();
        const song = (c, section) => {
          if (!c || !c.id || songs.has(c.id)) return;
          const m = c.metadata || {};
          songs.set(c.id, {
            kind: 'song', id: c.id, title: tidy(c.title), handle: c.handle || '', creator: tidy(c.display_name),
            style: tidy(c.display_tags || m.tags), plays: num(c.play_count), likes: num(c.upvote_count),
            seconds: num(m.duration), liked: !!c.is_liked, lyrics: typeof m.prompt === 'string' ? m.prompt : '',
            created: c.created_at || '', section: section || '',
          });
        };
        const walk = (v, section) => {
          if (Array.isArray(v)) { for (const x of v) walk(x, section); return; }
          if (!v || typeof v !== 'object') return;
          if (v.content_type === 'generic_feed' && v.content_item) { walk(v.content_item.items, v.content_item.feed_title || section); return; }
          if (v.feed_title && Array.isArray(v.items) && v.feed_id !== 'omnisearch') { walk(v.items, v.feed_title); return; }
          const c = v.content_item;
          if (v.content_type === 'clip' && c) return song(c, section);
          if (v.content_type === 'creator_profile' && c && c.handle) {
            if (!creators.has(c.handle)) {
              const s = c.stats || {};
              creators.set(c.handle, { kind: 'creator', id: c.handle, handle: c.handle, title: tidy(c.display_name) || c.handle,
                followers: num(s.followers_count), count: num(s.clips_count), following: !!c.is_following });
            }
            return;
          }
          if (v.content_type === 'playlist_shortcut' && c && c.playlist_id) {
            if (!lists.has(c.playlist_id))
              lists.set(c.playlist_id, { kind: 'playlist', id: c.playlist_id, title: tidy(c.playlist_name), handle: c.playlist_user_handle || '',
                creator: tidy(c.playlist_user_display_name), count: num(c.playlist_song_count) });
            return;
          }
          // Albums and genres, from search (log entry 21). A hook, a
          // short video, holds its song, which is read as a song.
          if (v.content_type === 'album' && c && c.id) {
            if (!albums.has(c.id))
              albums.set(c.id, { kind: 'album', id: c.id, title: tidy(c.name), handle: c.user_handle || '',
                creator: tidy(c.user_display_name), count: num(c.song_count), seconds: num(c.total_duration_seconds) });
            return;
          }
          if (v.content_type === 'genre' && c && c.genre) {
            const key = String(c.genre).toLowerCase();
            if (!genres.has(key)) genres.set(key, { kind: 'genre', id: c.genre, title: tidy(c.genre) });
            return;
          }
          if (v.entity_type === 'song_schema') return song(v, section);
          for (const x of Object.values(v)) if (x && typeof x === 'object') walk(x, section);
        };
        for (const f of feeds) walk(f, '');
        const out = [], seen = new Set();
        const idOf = a => ((a.getAttribute('href') || '').match(/^\/song\/([0-9a-f-]{36})$/) || [])[1];
        for (const a of document.querySelectorAll('a[href^="/song/"]')) {
          const id = idOf(a);
          // Not the player bar's own song, the last one the user played.
          if (!id || seen.has(id) || /^Playbar/.test(a.getAttribute('aria-label') || '')) continue;
          const title = tidy(a.textContent);
          if (!title && !songs.has(id)) continue;
          seen.add(id);
          if (songs.has(id)) { out.push(songs.get(id)); continue; }
          let handle = '', creator = '';
          for (let r = a.parentElement, i = 0; r && i < 8; r = r.parentElement, i++) {
            const ids = new Set([...r.querySelectorAll('a[href^="/song/"]')].map(idOf).filter(Boolean));
            if (ids.size > 1) break;
            const u = r.querySelector('a[href^="/@"]');
            if (u) { handle = decodeURIComponent(u.getAttribute('href').slice(2).split(/[/?]/)[0]); creator = tidy(u.textContent); break; }
          }
          out.push({ kind: 'song', id, title, handle, creator });
        }
        for (const [id, s] of songs) if (!seen.has(id)) out.push(s);
        // "See all Staff Picks" and the like: suno.com's own playlists.
        for (const a of document.querySelectorAll('a[href^="/playlist/"]')) {
          const id = ((a.getAttribute('href') || '').match(/^\/playlist\/([0-9a-f-]{36})$/) || [])[1];
          const title = tidy(a.textContent).replace(/^See all /, '');
          if (id && title && !lists.has(id)) lists.set(id, { kind: 'playlist', id, title, handle: '', creator: '', count: 0 });
        }
        return out.concat([...creators.values()], [...lists.values()], [...albums.values()], [...genres.values()]);
      };
      const scrollDown = () => {
        window.scrollTo(0, document.body.scrollHeight);
        for (const e of document.querySelectorAll('body *'))
          if (e.scrollHeight > e.clientHeight + 50 && /(auto|scroll)/.test(getComputedStyle(e).overflowY)) e.scrollTop = e.scrollHeight;
      };
      const browse = async t => {
        if (/^\/sign-in/.test(location.pathname)) return done(false, 'signed-out');
        const songLinks = () => document.querySelectorAll('a[href^="/song/"]').length;
        await until(() => songLinks() || heard.feeds.length, 15000);
        // The creators the user follows: in the "circle" on their profile.
        if (t.following) {
          // The "N following" button, or its circle already open. A page
          // slow to settle gets longer, and a second press (milestone 8
          // test: it worked, then later said there was no list).
          const circle = () => [...document.querySelectorAll('[role=dialog]')].filter(d => /circle/i.test(d.textContent || '')).pop();
          const opener = () => buttons().find(b => /^\d[\d.,KkM]*\s*following$/i.test(text(b) || label(b)));
          let d = circle();
          for (let i = 0; i < 2 && !d; i++) {
            const b = await until(opener, 15000);
            if (!b) {
              step('following: no button; ' + buttons().map(b => text(b) || label(b)).filter(x => /follow/i.test(x)).slice(0, 8).join(' | '));
              return done(false, loggedOut() ? 'signed-out' : 'no-item');
            }
            b.click();
            d = await until(circle, 8000);
          }
          if (!d) return done(false, 'no-item');
          const handles = () => [...d.querySelectorAll('*')].filter(e => !e.children.length && /^@[\w.\-]+$/.test(text(e)));
          await until(() => handles().length || /no one|not following/i.test(d.textContent || ''), 5000);
          for (let i = 0; i < 20; i++) {
            const n = handles().length;
            scrollDown();
            if (!await until(() => handles().length > n, 1500)) break;
          }
          const items = [], seen = new Set();
          for (const e of handles()) {
            const handle = text(e).slice(1);
            if (seen.has(handle)) continue;
            seen.add(handle);
            const first = e.parentElement && e.parentElement.firstElementChild;
            const name = first && first !== e ? text(first) : handle;
            items.push({ kind: 'creator', id: handle, handle, title: name || handle, followers: 0, count: 0, following: true });
          }
          return done(true, '', items);
        }
        // More songs come as the page is scrolled: a few rounds of them.
        for (let i = 0; i < (t.more || 0); i++) {
          const n = songLinks();
          scrollDown();
          if (!await until(() => songLinks() > n, 3500)) break;
        }
        await wait(300);
        return done(true, '', read(heard.feeds));
      };
      // A song's comments, as its page is sent them, most liked first: the
      // list is scrolled for more, `more` times (log entry 21).
      const comments = async t => {
        const replies = () => heard.comments.length;
        await until(() => replies() || /no comments/i.test(document.body.innerText), 15000);
        for (let i = 0; i < (t.more || 0); i++) {
          const n = replies();
          const last = heard.comments[n - 1];
          if (last && !last.next_cursor) break;
          // The rows come a moment after the reply; scrolling before them
          // brings nothing.
          await wait(800);
          // The last comment's row brought into view, as for the trash:
          // the page asks for more when its end is seen.
          const toEnd = () => {
            const rows = [...document.querySelectorAll('button[aria-label="Like comment"]')];
            const last = rows[rows.length - 1];
            if (!last) return scrollDown();
            last.scrollIntoView({ block: 'end' });
            // Its own scrolling box, whatever its style: moved a screenful.
            for (let e = last.parentElement; e && e !== document.body; e = e.parentElement) {
              if (e.scrollHeight > e.clientHeight + 20) {
                e.scrollTop += e.clientHeight;
                e.dispatchEvent(new Event('scroll'));
              }
            }
            last.dispatchEvent(new WheelEvent('wheel', { deltaY: 600, bubbles: true }));
            scrollDown();
          };
          // The list shows a few rows at a time, so its end is reached a
          // screenful at a time.
          let came = false;
          // Signed in, the page shows five, then a "Show more" button,
          // which only shows more; pressing it is reading, not changing.
          const showMore = () => buttons().find(b => b.offsetParent !== null && /^show more( comments)?$/i.test(text(b)));
          for (let k = 0; k < 25 && !came; k++) {
            const b = showMore();
            if (b) press(b); else toEnd();
            came = await until(() => replies() > n, 600);
          }
          step('comments: replies ' + replies());
          if (!came) break;
        }
        const seen = new Set(), items = [];
        const one = c => ({
          who: c.user_display_name || c.user_handle || '', handle: c.user_handle || '',
          text: c.content || '', when: c.created_at || '', likes: typeof c.num_likes === 'number' ? c.num_likes : 0,
          at: typeof c.track_timestamp === 'number' ? c.track_timestamp : -1,
        });
        for (const j of heard.comments) {
          for (const c of (j && j.results) || []) {
            if (!c || !c.id || seen.has(c.id)) continue;
            seen.add(c.id);
            const x = one(c);
            x.replies = ((c.replies) || []).map(one);
            x.more_replies = Math.max(0, (c.num_replies || 0) - x.replies.length);
            items.push(x);
          }
        }
        if (!items.length && !replies()) return done(false, loggedOut() ? 'signed-out' : 'no-item');
        const last = heard.comments[heard.comments.length - 1];
        return done(true, last && last.next_cursor ? 'more' : '', items);
      };
      // The user's notifications, read from the page's own reply, with the
      // page's own words for each kept beside them. No notification has
      // been seen yet (log entry 21), so each one's fields are looked for
      // wherever they are, and its keys are logged for the next round.
      const notifications = async t => {
        await until(() => heard.notes.length || /no notifications/i.test(document.body.innerText), 15000);
        await wait(1500);
        for (let i = 0; i < (t.more || 0); i++) {
          const n = heard.notes.length;
          scrollDown();
          if (!await until(() => heard.notes.length > n, 2500)) break;
        }
        const find = (v, keys, depth) => {
          if (!v || typeof v !== 'object' || depth > 4) return '';
          for (const k of keys) if (typeof v[k] === 'string' && v[k].trim()) return v[k].trim();
          for (const x of Object.values(v)) {
            const r = find(x, keys, depth + 1);
            if (r) return r;
          }
          return '';
        };
        const items = [];
        for (const j of heard.notes) {
          for (const n of (j && (j.notifications || j.results)) || []) {
            if (!n || typeof n !== 'object') continue;
            if (!items.length) step('notification keys: ' + Object.keys(n).join(' '));
            items.push({
              kind: find(n, ['notification_type', 'type', 'activity_type', 'kind'], 0),
              who: find(n, ['user_display_name', 'display_name', 'actor_display_name', 'user_handle', 'handle'], 0),
              what: find(n, ['clip_title', 'content_title', 'title', 'name'], 0),
              text: find(n, ['content', 'comment', 'message', 'body'], 0),
              when: find(n, ['created_at', 'notified_at', 'updated_at'], 0),
              others: typeof n.total_users === 'number' ? n.total_users : (typeof n.count === 'number' ? n.count : 0),
            });
          }
        }
        // The page's own words, a line each, as a fallback for anything
        // the reply did not explain.
        const head = [...document.querySelectorAll('h1, h2')].find(h => /^notifications$/i.test(text(h)));
        let lines = [];
        if (head) {
          let box = head.parentElement;
          while (box && box.parentElement && box.innerText.trim() === head.innerText.trim()) box = box.parentElement;
          lines = (box ? box.innerText : '').split('\n').map(s => s.trim())
            .filter(s => s && !/^(notifications|notification settings)$/i.test(s));
        }
        if (!items.length && !heard.notes.length && !lines.length)
          return done(false, loggedOut() ? 'signed-out' : 'no-item');
        return done(true, '', { items, lines: lines.slice(0, 400) });
      };
      // Posts a comment, as the user typed it, in the page's own comment
      // box, and presses its button. The page's own reply says whether it
      // was taken. Untested: posting reaches a real person.
      const postComment = async t => {
        if (loggedOut()) return done(false, 'signed-out');
        const box = await until(() => [...document.querySelectorAll('textarea')].find(e => e.getAttribute('role') === 'combobox' && e.offsetParent !== null), 15000);
        if (!box) return done(false, 'no-item');
        if (box.maxLength > 0 && t.text.length > box.maxLength) return done(false, 'too-long-comment:' + box.maxLength);
        // The box has no Post button: Enter, without Shift, posts, as the
        // page's own key handler shows (log entry 22). An Enter sent by a
        // script was taken but posted nothing (test-milestone-12, step 3),
        // so BlisStudio types the words and presses Enter itself, as keys
        // the page cannot tell from the user's own (log entry 23).
        box.scrollIntoView({ block: 'center' });
        // The comments' own part of the page keeps the words as a draft,
        // and its send posts that draft (log entry 24). That part is seen
        // only from the page's own world, so BlisStudio has the browser
        // run its fixed `DRAFT` script there: it gives the draft the words,
        // reads it back, or sends it, and leaves its answer on the page.
        const draft = async (mode, words) => {
          document.documentElement.removeAttribute('data-blisstudio-draft');
          post({ kind: 'draft', mode, text: words || '' });
          const got = await until(() => document.documentElement.getAttribute('data-blisstudio-draft'), 3000);
          try { return got ? JSON.parse(got) : null; } catch (e) { return null; }
        };
        // The box may be on the page a while before the page's own code
        // takes it over; until then, nothing typed in it can be sent.
        const first = await until(async () => { const d = await draft('read'); return d && d.found ? d : null; }, 10000) || await draft('read');
        if (first && first.found) {
          await draft('set', t.text);
          const ready = await until(async () => { const d = await draft('read'); return d && d.draft === t.text; }, 6000);
          if (!ready) {
            const d = await draft('read');
            step('the draft did not take the words: ' + JSON.stringify(String((d || {}).draft || '').slice(0, 40)));
            return done(false, 'not-typed');
          }
          if (t.dry) {
            await draft('set', '');
            return done(true, 'dry');
          }
          heard.posted = null;
          step('sending the draft');
          await draft('send');
          let emptied = false;
          const sent = await until(async () => {
            if (heard.posted !== null) return true;
            const d = await draft('read');
            emptied = !!(d && d.found && d.draft === '');
            return emptied;
          }, 15000);
          step('after sending: status ' + heard.posted + ', emptied ' + emptied);
          if (heard.posted !== null && (heard.posted < 200 || heard.posted >= 300)) return done(false, 'refused:' + heard.posted);
          if (heard.posted !== null) return done(true, '');
          const said = [...document.querySelectorAll('[role=status], [role=alert], [data-sonner-toast]')].map(e => text(e)).filter(Boolean).join(' ').slice(0, 200);
          if (said) return done(false, 'page-said:' + said);
          return done(false, sent ? 'unconfirmed' : 'no-request');
        }
        step('no draft found: typing instead (' + JSON.stringify(first) + ')');
        box.focus();
        const set = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set;
        set.call(box, '');
        box.dispatchEvent(new Event('input', { bubbles: true }));
        await wait(300);
        heard.posted = null;
        step('typing in the comment box, then Enter');
        post({ kind: 'keys', text: t.text });
        // Typed: the box holds the words, then, once posted, is emptied.
        const typed = await until(() => box.value.trim() === t.text.trim(), 8000);
        if (!typed) {
          step('the words did not arrive in the box: ' + JSON.stringify(box.value.slice(0, 40)));
          return done(false, 'not-typed');
        }
        // A dry run, for testing: typed, then cleared, and nothing posted.
        if (t.dry) {
          set.call(box, '');
          box.dispatchEvent(new Event('input', { bubbles: true }));
          return done(true, 'dry');
        }
        await wait(300);
        post({ kind: 'enter' });
        const ok = await until(() => heard.posted !== null || !box.isConnected || box.value.trim() === '', 12000);
        if (heard.posted !== null && (heard.posted < 200 || heard.posted >= 300)) return done(false, 'refused:' + heard.posted);
        return done(!!ok, ok ? '' : 'unconfirmed');
      };
      // Follows, or unfollows, the creator whose page this is: the first
      // Follow button shown, in their page's heading. Unfollowing may ask
      // first, in a menu or a question, whose Unfollow is pressed.
      const follow = async t => {
        if (/^\/sign-in/.test(location.pathname)) return done(false, 'signed-out');
        await until(() => document.querySelector('h1'), 15000);
        const header = () => buttons().filter(b => b.offsetParent !== null).find(b => /^(Follow|Following|Unfollow)$/.test(text(b)));
        const b = await until(header, 10000);
        if (!b) return done(false, loggedOut() ? 'signed-out' : 'no-item');
        const on = t.on !== false;
        if ((text(b) === 'Follow') !== on) return done(false, 'already');
        b.click();
        step('pressed ' + text(b));
        let answered = false;
        const ok = await until(() => {
          const x = header();
          if (x && (text(x) === 'Follow') !== on) return true;
          if (!on && !answered) {
            const u = buttons().filter(e => e !== x && e.offsetParent !== null).find(e => /^unfollow$/i.test(text(e) || label(e)));
            if (u) { answered = true; step('pressed Unfollow, asked'); u.click(); }
          }
          return false;
        }, 8000);
        return done(!!ok, ok ? '' : 'unconfirmed');
      };
      try {
        await until(() => document.readyState === 'complete', 15000);
        if (t.kind === 'browse') return await browse(t);
        if (t.kind === 'comments') return await comments(t);
        if (t.kind === 'notifications') return await notifications(t);
        if (t.kind === 'post-comment') return await postComment(t);
        if (t.kind === 'follow') return await follow(t);
        // The trash page: what is in it, or one song put back.
        if (t.kind === 'list-trash' || t.kind === 'restore-song' || t.kind === 'purge') return await trash(t);
        const workspace = t.kind === 'rename-workspace' || t.kind === 'delete-workspace';
        const more = await until(() => buttons().find(b => workspace
          ? label(b) === 'More options for ' + t.old
          // A song's page: the first such menu is the song's own.
          : t.kind === 'trash-song' ? label(b).startsWith('More options for ')
          : label(b) === 'More actions'), 20000);
        if (!more) {
          step('no menu on ' + location.pathname + ' | ' + document.title + ' | ' + innerWidth + 'x' + innerHeight + ' | log in: ' + loggedOut() + ' | labels ' + buttons().map(b => label(b) || text(b)).filter(Boolean).slice(0, 25).join(', '));
          return done(false, loggedOut() ? 'signed-out' : 'no-page');
        }
        await wait(300);
        press(more);
        step('menu pressed, open: ' + more.getAttribute('aria-expanded'));
        if (t.kind === 'rename-playlist') {
          if (!await choose('Edit playlist details')) return done(false, 'no-item');
          const box = await until(() => document.querySelector('[role=dialog] input[placeholder="Untitled playlist"]'), 5000);
          if (!box) return done(false, 'no-box');
          typeIn(box, t.name);
          await wait(400);
          const save = [...box.closest('[role=dialog]').querySelectorAll('button')].find(b => text(b) === 'Save');
          if (!save) return done(false, 'no-save');
          save.click();
          const gone = await until(() => !document.contains(box), 10000);
          return done(!!gone, gone ? '' : 'not-saved');
        }
        if (t.kind === 'trash-song') {
          if (!await choose('Move to trash')) return done(false, 'no-item');
          const said = await finish(/^(move to trash|delete|confirm|yes)$/i,
            () => /moved to trash|in the trash|in trash/i.test(document.body.innerText)
              || buttons().some(b => /^(restore|recover)/i.test(label(b) + text(b))), 10000);
          return done(!!said, said ? '' : 'unconfirmed');
        }
        if (t.kind === 'recover-playlist') {
          if (!await choose('Recover playlist')) return done(false, 'no-item');
          const said = await until(() => /removed from trash|recovered|restored/i.test(document.body.innerText), 10000);
          return done(!!said, said ? '' : 'unconfirmed');
        }
        if (t.kind === 'delete-playlist') {
          if (!await choose('Delete playlist')) return done(false, 'no-item');
          const said = await finish(/^(delete|delete playlist|move to trash|confirm|yes)$/i,
            () => /moved to trash/i.test(document.body.innerText), 10000);
          return done(!!said, said ? '' : 'unconfirmed');
        }
        // The menu's Make public item says so whatever the playlist is, so
        // the switch in the details box is read instead (milestone 4b test).
        if (t.kind === 'visibility') {
          if (!await choose('Edit playlist details')) return done(false, 'no-item');
          const box = await until(() => document.querySelector('[role=dialog] input[placeholder="Untitled playlist"]'), 5000);
          if (!box) return done(false, 'no-box');
          const dlg = box.closest('[role=dialog]');
          const sw = dlg.querySelector('[role=switch]');
          const cancel = () => { const c = [...dlg.querySelectorAll('button')].find(b => text(b) === 'Cancel'); if (c) c.click(); };
          if (!sw) { cancel(); return done(false, 'no-switch'); }
          const on = () => sw.getAttribute('aria-checked') === 'true';
          step('public now: ' + on());
          if (on() === t.public) { cancel(); return done(true, 'already'); }
          sw.click();
          if (!await until(() => on() === t.public, 2000)) press(sw);
          if (!await until(() => on() === t.public, 3000)) { cancel(); return done(false, 'not-switched'); }
          await wait(300);
          const save = [...dlg.querySelectorAll('button')].find(b => text(b) === 'Save');
          if (!save) { cancel(); return done(false, 'no-save'); }
          save.click();
          await confirm(/^(make public|make private|publish|confirm|continue|yes)$/i);
          const gone = await until(() => !document.contains(box), 10000);
          return done(!!gone, gone ? '' : 'not-saved');
        }
        if (t.kind === 'rename-workspace') {
          if (!await choose('Rename')) return done(false, 'no-item');
          const box = await until(() => document.querySelector('input[aria-label="Workspace name"]'), 5000);
          if (!box) return done(false, 'no-box');
          box.focus();
          typeIn(box, t.name);
          await wait(400);
          const enter = { key: 'Enter', code: 'Enter', keyCode: 13, which: 13, bubbles: true, cancelable: true };
          box.dispatchEvent(new KeyboardEvent('keydown', enter));
          box.dispatchEvent(new KeyboardEvent('keyup', enter));
          const named = () => buttons().some(b => label(b) === 'More options for ' + t.name);
          let ok = await until(named, 5000);
          if (!ok && document.contains(box)) {
            box.blur();
            ok = await until(named, 5000);
          }
          return done(!!ok, ok ? '' : 'not-saved');
        }
        if (t.kind === 'delete-workspace') {
          if (!await choose('Move to Trash')) return done(false, 'no-item');
          await confirm(/^(move to trash|delete|confirm|yes)$/i);
          const gone = await until(() => !buttons().some(b => label(b) === 'More options for ' + t.old), 10000);
          return done(!!gone, gone ? '' : 'unconfirmed');
        }
        return done(false, 'unknown');
      } catch (e) {
        return done(false, 'error');
      }
    },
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
    /// The page's player said it had an error, when, and where it was. It
    /// often gets over it by itself, or once Play is pressed again: only
    /// if it does not is the song said to have failed.
    trouble: Option<(Instant, f64)>,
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
    /// The window is shown on Suno's own sign-in, for BlisStudio's
    /// connection to Suno; done when the page reaches CALLBACK.
    SigningInSuno,
    /// Finding out whether the sign-in worked.
    Checking,
    /// Making a change on one of suno.com's pages, out of sight.
    Acting,
}

/// A short-lived reference to one card in the current Studio picker.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct StudioRow {
    pub key: String,
    pub title: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Projects {
    List,
    Open(StudioRow),
    Delete(StudioRow),
}

/// A change Suno lets apps make only on its own pages, made there out of
/// sight, as the user would make it.
#[derive(Clone, Debug, PartialEq)]
pub enum Task {
    StudioProjects(Projects),
    OpenStudio {
        id: String,
        title: String,
    },
    Studio {
        title: String,
        export: Option<(Vec<String>, std::path::PathBuf)>,
    },
    RenamePlaylist {
        id: String,
        name: String,
    },
    DeletePlaylist {
        id: String,
    },
    Visibility {
        id: String,
        public: bool,
    },
    /// A workspace's menu is found by its name, `old`.
    RenameWorkspace {
        id: String,
        old: String,
        name: String,
    },
    DeleteWorkspace {
        id: String,
        old: String,
    },
    /// Moves a song to the trash, on its own page.
    TrashSong {
        id: String,
    },
    /// Lists the trash: `found` then holds what is in it.
    ListTrash,
    RestoreSong {
        id: String,
        /// For a row with no link to the song, such as speech's (milestone
        /// 7 test): its Restore button names it.
        title: String,
    },
    RecoverPlaylist {
        id: String,
    },
    /// Reads a page of suno.com listing songs, creators or playlists, for
    /// Discover: `found` then holds them. `path` is the page's, from "/";
    /// with `following`, the user's profile, whose "following" is read.
    Browse {
        path: String,
        more: u32,
        following: bool,
    },
    /// Follows a creator, on their page.
    Follow {
        handle: String,
        /// False to unfollow.
        on: bool,
    },
    /// A song's comments, read from its page, with the list scrolled for
    /// more `more` times.
    Comments {
        id: String,
        more: u32,
    },
    /// Posts a comment on a song, as the user typed it.
    PostComment {
        id: String,
        text: String,
    },
    /// The user's notifications, read from suno.com's notifications page.
    Notifications,
    /// Deletes a song, or a playlist, in the trash for good.
    Purge {
        id: String,
        playlist: bool,
    },
}

impl Task {
    /// Only reads suno.com, so it can be stopped and done again. A change
    /// must be left to finish.
    pub fn reads(&self) -> bool {
        matches!(
            self,
            Task::ListTrash | Task::Browse { .. } | Task::Comments { .. } | Task::Notifications
        )
    }

    /// Fetches a list for the main window.
    pub fn lists(&self) -> bool {
        matches!(self, Task::ListTrash | Task::Browse { .. })
    }

    fn id(&self) -> &str {
        match self {
            Task::RenamePlaylist { id, .. }
            | Task::DeletePlaylist { id }
            | Task::Visibility { id, .. }
            | Task::RenameWorkspace { id, .. }
            | Task::DeleteWorkspace { id, .. }
            | Task::TrashSong { id }
            | Task::RestoreSong { id, .. }
            | Task::RecoverPlaylist { id }
            | Task::Purge { id, .. }
            | Task::Comments { id, .. }
            | Task::PostComment { id, .. } => id,
            Task::ListTrash => "trash",
            Task::Notifications => "notifications",
            Task::OpenStudio { id, .. } => id,
            Task::Studio { .. } | Task::StudioProjects(_) => "studio",
            Task::Browse { .. } => "browse",
            Task::Follow { handle, .. } => handle,
        }
    }

    /// The page the change is made on.
    fn page(&self) -> String {
        match self {
            Task::RenameWorkspace { id, .. } | Task::DeleteWorkspace { id, .. } => {
                format!("https://suno.com/create?wid={id}")
            }
            Task::TrashSong { id } => format!("https://suno.com/song/{id}"),
            Task::Comments { id, .. } | Task::PostComment { id, .. } => {
                format!("https://suno.com/song/{id}?show_comments=true")
            }
            Task::Browse { path, .. } => format!("https://suno.com{path}"),
            Task::Notifications => "https://suno.com/notifications".into(),
            Task::OpenStudio { .. } | Task::Studio { .. } | Task::StudioProjects(_) => {
                "https://suno.com/studio".into()
            }
            Task::Follow { handle, .. } => format!("https://suno.com/@{handle}"),
            Task::ListTrash | Task::RestoreSong { .. } | Task::Purge { .. } => {
                "https://suno.com/me/trash".into()
            }
            _ => format!("https://suno.com/playlist/{}", self.id()),
        }
    }

    /// What the page's script is given. Names go in as JSON, so nothing in
    /// them can break out of the script.
    fn script(&self) -> String {
        if let Task::StudioProjects(action) = self {
            let spec = match action {
                Projects::List => serde_json::json!({"op":"list"}),
                Projects::Open(row) => {
                    serde_json::json!({"op":"open","title":row.title,"selection":row})
                }
                Projects::Delete(row) => serde_json::json!({"op":"delete","selection":row}),
            };
            return format!("({})({spec})", include_str!("studio.js"));
        }
        if let Task::Studio { title, export } = self {
            let spec = serde_json::json!({"title": title, "tracks": export.as_ref().map(|(names, _)| names)});
            return format!("({})({spec})", include_str!("studio.js"));
        }
        let spec = match self {
            Task::OpenStudio { id, title } => {
                let spec = serde_json::json!({"id": id, "title": title});
                return format!("({})({spec})", include_str!("studio.js"));
            }
            Task::Studio { .. } | Task::StudioProjects(_) => unreachable!(),
            Task::RenamePlaylist { name, .. } => {
                serde_json::json!({ "kind": "rename-playlist", "name": name })
            }
            Task::DeletePlaylist { .. } => serde_json::json!({ "kind": "delete-playlist" }),
            Task::Visibility { public, .. } => {
                serde_json::json!({ "kind": "visibility", "public": public })
            }
            Task::RenameWorkspace { old, name, .. } => {
                serde_json::json!({ "kind": "rename-workspace", "old": old, "name": name })
            }
            Task::DeleteWorkspace { old, .. } => {
                serde_json::json!({ "kind": "delete-workspace", "old": old })
            }
            Task::TrashSong { .. } => serde_json::json!({ "kind": "trash-song" }),
            Task::ListTrash => serde_json::json!({ "kind": "list-trash" }),
            Task::RestoreSong { id, title } => {
                serde_json::json!({ "kind": "restore-song", "id": id, "title": title })
            }
            Task::RecoverPlaylist { .. } => serde_json::json!({ "kind": "recover-playlist" }),
            Task::Purge { id, playlist } => {
                serde_json::json!({ "kind": "purge", "id": id, "playlist": playlist })
            }
            Task::Browse {
                more, following, ..
            } => serde_json::json!({ "kind": "browse", "more": more, "following": following }),
            Task::Follow { on, .. } => serde_json::json!({ "kind": "follow", "on": on }),
            Task::Comments { more, .. } => serde_json::json!({ "kind": "comments", "more": more }),
            Task::Notifications => serde_json::json!({ "kind": "notifications", "more": 3 }),
            Task::PostComment { text, .. } => {
                // BLISSTUDIO_PROBE_DRY types the words and posts nothing.
                let dry = crate::dev_var("BLISSTUDIO_PROBE_DRY").is_ok();
                serde_json::json!({ "kind": "post-comment", "text": text, "dry": dry })
            }
        };
        format!("window.__blisstudio && window.__blisstudio.act({spec})")
    }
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
    /// What the check under way follows: LPARAM of WM_WEB_SIGNED_IN.
    after: isize,
    /// The sign-in window has just been shown, and has yet to be seen in
    /// front.
    to_front: bool,
    /// The change to make once its page has loaded.
    task: Option<Task>,
    studio_download: Option<i64>,
    studio_size: bool,
    studio_path: Option<std::path::PathBuf>,
    /// The ID of the navigation to the page wanted: the change's, the
    /// song's, or the one a check looks at.
    act_nav: Option<u64>,
    /// The page a song or a check is loading, so that only that navigation
    /// tells how it went: not one given up for it, which fails a moment later.
    loading: Option<String>,
    /// The sign-in has changed since the page was loaded, so it is loaded
    /// anew for the next song.
    stale: bool,
    /// How many times running it has been found with nothing to do.
    idle: u32,
}

/// The browser's two hidden pages, which share one sign-in: songs play on
/// one, and everything else is done on the other, so that lists are read and
/// changes made while a song plays (log entry 27, item 28).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Page {
    Songs,
    Tasks,
}

thread_local! {
    static SONGS: RefCell<Option<Browser>> = const { RefCell::new(None) };
    static TASKS: RefCell<Option<Browser>> = const { RefCell::new(None) };
    /// How the last change went, empty when made, or the page's reason; and
    /// what it found, such as what is in the trash. Not the page's own: they
    /// may be read after it has closed, as when a question was open.
    static OUTCOME: RefCell<String> = const { RefCell::new(String::new()) };
    static FOUND: RefCell<serde_json::Value> = const { RefCell::new(serde_json::Value::Null) };
    static ENVIRONMENT: RefCell<Option<ICoreWebView2Environment>> = const { RefCell::new(None) };
}

impl Page {
    fn slot(self) -> &'static std::thread::LocalKey<RefCell<Option<Browser>>> {
        match self {
            Page::Songs => &SONGS,
            Page::Tasks => &TASKS,
        }
    }
}

/// A page of the browser, if it is open and not already in use further up: a
/// window message can arrive while it is, as when showing its window sends
/// WM_SETFOCUS at once.
fn with<R>(page: Page, f: impl FnOnce(&mut Browser) -> R) -> Option<R> {
    page.slot()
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
            // The keyboard's play and next keys come to BlisStudio
            // (mediakeys.rs), not to the page.
            "--autoplay-policy=no-user-gesture-required --disable-features=HardwareMediaKeyHandling"
                .to_string(),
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

/// A page of the browser, opened now if it is not yet. A second or so the
/// first time.
fn ensure(page: Page, owner: HWND) -> Result<(), String> {
    let there = || page.slot().with(|b| b.borrow().is_some());
    if there() {
        return Ok(());
    }
    let env = match ENVIRONMENT.with(|e| e.borrow().clone()) {
        Some(env) => env,
        None => {
            let env = environment()?;
            ENVIRONMENT.with(|e| *e.borrow_mut() = Some(env.clone()));
            env
        }
    };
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
    // Messages are dealt with while a page opens: one of them may have asked
    // for this same page, and got it.
    if there() {
        unsafe {
            let _ = controller.Close();
            let _ = DestroyWindow(host);
        }
        return Ok(());
    }
    let view = unsafe { controller.CoreWebView2() }.map_err(|e| e.message())?;
    unsafe {
        let _ = controller.SetIsVisible(true);
        // Tried out unheard, as BlisStudio's own player is.
        if crate::dev_var("BLISSTUDIO_SILENT").is_ok()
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
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut text = PWSTR::null();
                    if args.TryGetWebMessageAsString(&mut text).is_ok() {
                        let text = webview2_com::take_pwstr(text);
                        heard(page, &text);
                    }
                }
                Ok(())
            })),
            &mut token,
        );
        // The navigation a change asked for, known by its ID, so that its
        // script runs on its own page and no other (milestone 4f test: the
        // trash, asked for as BlisStudio started, was read from the page
        // opened at the start, and said to be empty).
        let _ = view.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(args) = args {
                    let mut uri = PWSTR::null();
                    let mut id = 0u64;
                    if args.Uri(&mut uri).is_ok() && args.NavigationId(&mut id).is_ok() {
                        let uri = webview2_com::take_pwstr(uri);
                        with(page, |b| {
                            let wanted = match b.doing {
                                Doing::Acting => b.task.as_ref().map(|t| t.page()),
                                Doing::Playing | Doing::Checking => b.loading.clone(),
                                _ => None,
                            };
                            if wanted.is_some_and(|w| same_page(&uri, &w)) {
                                b.act_nav = Some(id);
                            }
                        });
                    }
                }
                Ok(())
            })),
            &mut token,
        );
        let _ = view.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                let mut ok = windows::core::BOOL(1);
                let mut status = COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;
                let mut id = 0u64;
                if let Some(args) = args {
                    let _ = args.IsSuccess(&mut ok);
                    let _ = args.WebErrorStatus(&mut status);
                    let _ = args.NavigationId(&mut id);
                }
                // Without the ID (its start was not seen), the address
                // decides, in navigated.
                let theirs = with(page, |b| match b.doing {
                    Doing::Acting => b.act_nav.is_some() && b.act_nav != Some(id),
                    Doing::Playing | Doing::Checking => {
                        b.loading.is_some() && b.act_nav != Some(id)
                    }
                    _ => false,
                })
                .unwrap_or(false);
                if theirs {
                    log("another page finished loading: waiting for the change's own");
                    return Ok(());
                }
                // A page given up for another, as when the warming page is
                // left for a change: not a failure of the one wanted.
                if !ok.as_bool() && status == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                    log("navigation cancelled, for another");
                    return Ok(());
                }
                if !ok.as_bool() {
                    log(&format!("navigation failed, status {}", status.0));
                }
                navigated(page, ok.as_bool());
                Ok(())
            })),
            &mut token,
        );
    }
    page.slot().with(|b| {
        *b.borrow_mut() = Some(Browser {
            host,
            controller,
            view,
            doing: Doing::Nothing,
            song: None,
            tell: None,
            volume: VOLUME.load(std::sync::atomic::Ordering::Relaxed),
            song_id: None,
            owner,
            after: 0,
            to_front: false,
            task: None,
            studio_download: None,
            studio_size: false,
            studio_path: None,
            act_nav: None,
            loading: None,
            stale: false,
            idle: 0,
        })
    });
    unsafe {
        SetTimer(Some(host), REST_TIMER, rest_ms(), None);
    }
    Ok(())
}

/// One look at whether a page has had nothing to do for a while. If so, it
/// closes, until `ensure` is next asked for it.
fn rest(page: Page) {
    let close = with(page, |b| {
        let in_use = b.doing != Doing::Nothing
            || b.song.is_some()
            || unsafe { IsWindowVisible(b.host) }.as_bool();
        if in_use {
            b.idle = 0;
            return false;
        }
        b.idle += 1;
        b.idle
            >= match page {
                Page::Tasks => TASKS_RESTS,
                Page::Songs => SONGS_RESTS,
            }
    })
    .unwrap_or(false);
    if !close {
        return;
    }
    // Taken out first: closing it sends messages that look for it.
    let gone = page
        .slot()
        .with(|b| b.try_borrow_mut().ok().and_then(|mut b| b.take()));
    if let Some(b) = gone {
        log(&format!("{page:?} closed, to rest"));
        unsafe {
            let _ = KillTimer(Some(b.host), REST_TIMER);
            let _ = b.controller.Close();
            let _ = DestroyWindow(b.host);
        }
        // With no page left, the browser itself ends, and is started afresh.
        if with(Page::Songs, |_| ()).is_none() && with(Page::Tasks, |_| ()).is_none() {
            ENVIRONMENT.with(|e| *e.borrow_mut() = None);
        }
    }
}

/// Closes both pages, for the live checks, whose thread is about to end.
#[cfg(test)]
pub fn close_pages() {
    for page in [Page::Songs, Page::Tasks] {
        let gone = page.slot().with(|b| b.borrow_mut().take());
        if let Some(b) = gone {
            unsafe {
                let _ = b.controller.Close();
                let _ = DestroyWindow(b.host);
            }
        }
    }
    ENVIRONMENT.with(|e| *e.borrow_mut() = None);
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
    if crate::dev_var("BLISSTUDIO_WEB_LOG").is_ok() {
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
fn navigated(page: Page, ok: bool) {
    log(&format!("{page:?} navigated ok={ok}"));
    with(page, |b| {
        if b.doing == Doing::SigningInSuno {
            focus_page(b);
        }
    });
    with(page, |b| match b.doing {
        Doing::Playing => {
            if !ok && b.loading.is_none() {
                // Not the song's page but the one before it, which was still
                // loading when the song was asked for: its own is now loaded.
                begin(b, true);
            } else if !ok {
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
                    &format!(
                        "if (window.__blisstudio) {{ window.__blisstudio.volume({}); window.__blisstudio.start('{id}'); }}",
                        heard_at(b.volume)
                    ),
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
                b.after = 1;
                load(b, HOME_PAGE);
            }
        }
        Doing::Acting => {
            log(&format!("acting, task waiting: {}", b.task.is_some()));
            // Only the change's own page: the page opened as BlisStudio
            // started may finish loading first (milestone 4e test: the
            // trash failed, as "could not be reached", just after starting).
            let page = b.task.as_ref().map(|t| t.page()).unwrap_or_default();
            let at = source(&b.view).unwrap_or_default();
            let stale =
                !same_page(&at, &page) && (same_page(&at, READY_PAGE) || same_page(&at, HOME_PAGE));
            if stale {
                log("an earlier page finished loading: waiting for the change's own");
            } else if !ok {
                act_over(b, false, "offline");
            } else if let Some(t) = b.task.take() {
                run(&b.view, &t.script());
            }
        }
        Doing::Nothing => {}
    });
}

/// Whether the browser's address `at` is the page `wanted`, whatever the
/// site has added to it since.
fn same_page(at: &str, wanted: &str) -> bool {
    let path = |u: &str| {
        u.split(['#'])
            .next()
            .unwrap_or_default()
            .trim_end_matches('/')
            .to_string()
    };
    let (at, wanted) = (path(at), path(wanted));
    at == wanted || at.starts_with(&format!("{wanted}&")) || at.starts_with(&format!("{wanted}?"))
}

/// Publish only a completed WebView download. MoveFileW never replaces a
/// file created while Studio was preparing the export.
fn finish_studio_zip(part: &std::path::Path, path: &std::path::Path) -> bool {
    use std::io::Read;
    use windows::Win32::Storage::FileSystem::MoveFileW;
    let mut signature = [0; 4];
    if std::fs::File::open(part)
        .and_then(|mut file| file.read_exact(&mut signature))
        .is_err()
        || signature != *b"PK\x03\x04"
    {
        return false;
    }
    unsafe {
        MoveFileW(
            &HSTRING::from(part.as_os_str()),
            &HSTRING::from(path.as_os_str()),
        )
        .is_ok()
    }
}

/// Capture the ZIP only while a confirmed Studio export is running.
fn studio_download(b: &mut Browser, path: &std::path::Path) -> Result<(), String> {
    use webview2_com::{DownloadStartingEventHandler, StateChangedEventHandler};
    std::fs::create_dir_all(path.parent().unwrap_or(path)).map_err(|e| e.to_string())?;
    let view = b
        .view
        .cast::<ICoreWebView2_4>()
        .map_err(|e| e.to_string())?;
    let path = path.to_owned();
    // The unique temporary path also identifies a late callback after timeout,
    // even if the user exports the same project again.
    let part = path.with_file_name(format!("Studio-{:016x}.zip.part", rand::random::<u64>()));
    let pending = part.clone();
    let started = std::cell::Cell::new(false);
    let mut token = 0;
    let handler = DownloadStartingEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else {
            return Ok(());
        };
        let destination = path.clone();
        let part = part.clone();
        unsafe {
            args.SetHandled(true)?;
            if started.replace(true) {
                args.SetCancel(true)?;
                return Ok(());
            }
            let mut original = PWSTR::null();
            args.ResultFilePath(&mut original)?;
            let original = webview2_com::take_pwstr(original);
            if !original.to_ascii_lowercase().ends_with(".zip")
                || destination.exists()
                || part.exists()
            {
                args.SetCancel(true)?;
                with(Page::Tasks, |b| act_over(b, false, "download"));
                return Ok(());
            }
            args.SetResultFilePath(&HSTRING::from(part.as_os_str()))?;
            let op = args.DownloadOperation()?;
            let mut state_token = 0;
            let changed = StateChangedEventHandler::create(Box::new(move |op, _| {
                let Some(op) = op else {
                    return Ok(());
                };
                let mut state = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
                op.State(&mut state)?;
                if state != COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
                    let ok = state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED
                        && finish_studio_zip(&part, &destination);
                    if !ok {
                        let _ = std::fs::remove_file(&part);
                    }
                    with(Page::Tasks, |b| {
                        if b.studio_download.is_some() && b.studio_path.as_ref() == Some(&part) {
                            act_over(b, ok, if ok { "" } else { "download" });
                        }
                    });
                }
                Ok(())
            }));
            op.add_StateChanged(&changed, &mut state_token)
        }
    }));
    unsafe { view.add_DownloadStarting(&handler, &mut token) }.map_err(|e| e.to_string())?;
    b.studio_path = Some(pending);
    b.studio_download = Some(token);
    Ok(())
}

/// A change on suno.com is over: the main window is told.
fn act_over(b: &mut Browser, ok: bool, why: &str) {
    b.studio_path = None;
    if let Some(token) = b.studio_download.take()
        && let Ok(view) = b.view.cast::<ICoreWebView2_4>()
    {
        unsafe {
            let _ = view.remove_DownloadStarting(token);
        }
    }
    if b.studio_size {
        fit(b.host, &b.controller);
        b.studio_size = false;
    }
    b.doing = Doing::Nothing;
    b.task = None;
    OUTCOME.with(|o| *o.borrow_mut() = why.to_string());
    unsafe {
        let _ = KillTimer(Some(b.host), ACT_TIMER);
    }
    if let Some(to) = b.tell.take() {
        unsafe {
            let _ = PostMessageW(Some(to), WM_WEB_DONE, WPARAM(ok as usize), LPARAM(0));
        }
    }
}

/// The browser is wanted for something else: a task under way ends here,
/// and the main window hears of it, or every later one would wait for it
/// for ever (log entry 27, item 5).
fn interrupt(b: &mut Browser) {
    if b.doing == Doing::Acting {
        act_over(b, false, INTERRUPTED);
    }
}

/// The outcome of a task that was stopped for something else.
pub const INTERRUPTED: &str = "interrupted";

/// Goes to the page of the song wanted, to press its Play button. `afresh`:
/// the page is loaded anew, ending any script still running in it.
fn begin(b: &mut Browser, afresh: bool) {
    let Some(id) = b.song_id.clone() else { return };
    b.doing = Doing::Playing;
    if let Some(s) = &mut b.song {
        s.opened = Instant::now();
    }
    // Already on suno.com, it moves to the song within the site; otherwise
    // the song's page loads, and starts when it has.
    b.loading = None;
    if !afresh && source(&b.view).is_some_and(|u| u.starts_with("https://suno.com/")) {
        run(
            &b.view,
            &format!(
                "window.__blisstudio.volume({}); window.__blisstudio.open('{id}')",
                heard_at(b.volume)
            ),
        );
    } else {
        load(b, &format!("https://suno.com/song/{id}"));
    }
}

/// Goes to `url`, for a song or a check, and follows that page alone.
fn load(b: &mut Browser, url: &str) {
    b.act_nav = None;
    b.loading = Some(url.to_string());
    go(&b.view, url);
}

/// Whether a task can start now: no other is under way, nor a sign-in. A
/// song playing is no matter: it has a page of its own.
pub fn free() -> bool {
    with(Page::Tasks, |b| b.doing == Doing::Nothing).unwrap_or(true)
}

fn source(view: &ICoreWebView2) -> Option<String> {
    let mut p = PWSTR::null();
    unsafe { view.Source(&mut p).ok()? };
    Some(webview2_com::take_pwstr(p))
}

fn tell(b: &mut Browser, signed_in: bool) {
    let after = std::mem::take(&mut b.after);
    if let Some(to) = b.tell.take() {
        unsafe {
            let _ = PostMessageW(
                Some(to),
                WM_WEB_SIGNED_IN,
                WPARAM(signed_in as usize),
                LPARAM(after),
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
/// The comment draft, in the page's own world: `mode` "read", "set" with
/// `words`, or "send". Its answer is left on the page's root element, as
/// JSON: whether the draft was found, and what it holds.
const DRAFT: &str = r#"(mode, words) => {
  let found = null;
  try {
    const box = [...document.querySelectorAll('textarea')].find(e => e.getAttribute('role') === 'combobox' && e.offsetParent !== null);
    // The box's fiber in the tree as it is now: the one kept on the box is
    // the first made, and may be an older copy.
    let fiber = null;
    const holder = [document.getElementById('__next'), document.body, document.documentElement, ...document.querySelectorAll('body > div')]
      .find(e => e && Object.keys(e).some(k => k.startsWith('__reactContainer')));
    if (holder) {
      const host = holder[Object.keys(holder).find(k => k.startsWith('__reactContainer'))];
      const stack = [host && host.stateNode && host.stateNode.current];
      while (stack.length && !fiber) {
        const f = stack.pop();
        if (!f) continue;
        if (f.stateNode === box) { fiber = f; break; }
        if (f.sibling) stack.push(f.sibling);
        if (f.child) stack.push(f.child);
      }
    }
    if (!fiber && box) {
      const fk = Object.keys(box).find(k => k.startsWith('__reactFiber'));
      fiber = fk && box[fk];
    }
    for (let f = fiber, i = 0; f && i < 30 && !found; f = f.return, i++) {
      const p = f.memoizedProps;
      if (p && typeof p.onDraftChange === 'function' && typeof p.onSend === 'function') found = p;
    }
    if (found && mode === 'set') found.onDraftChange(words);
    if (found && mode === 'send') found.onSend();
  } catch (e) {}
  document.documentElement.setAttribute('data-blisstudio-draft', JSON.stringify({ found: !!found, draft: found ? String(found.draft || '') : '', visible: document.visibilityState }));
}"#;

/// Runs `script` in the page's own world, where its own code is seen, as
/// BlisStudio's scripts are not.
fn main_world(view: &ICoreWebView2, script: &str) {
    let method = HSTRING::from("Runtime.evaluate");
    let params = HSTRING::from(serde_json::json!({ "expression": script }).to_string());
    unsafe {
        let _ = view.CallDevToolsProtocolMethod(
            PCWSTR(method.as_ptr()),
            PCWSTR(params.as_ptr()),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
        );
    }
}

/// Types `text` into whatever has focus in the page, or with none presses
/// Enter, through the browser's own input, as the keyboard would: a page
/// cannot tell these keys from the user's own, as it can a script's.
fn type_keys(view: &ICoreWebView2, text: Option<&str>) {
    let calls = match text {
        Some(text) => vec![("Input.insertText", serde_json::json!({ "text": text }))],
        None => vec![
            (
                "Input.dispatchKeyEvent",
                serde_json::json!({ "type": "keyDown", "key": "Enter", "code": "Enter",
                "windowsVirtualKeyCode": 13, "nativeVirtualKeyCode": 13, "text": "\r" }),
            ),
            (
                "Input.dispatchKeyEvent",
                serde_json::json!({ "type": "keyUp", "key": "Enter", "code": "Enter",
                "windowsVirtualKeyCode": 13, "nativeVirtualKeyCode": 13 }),
            ),
        ],
    };
    for (method, params) in calls {
        let method = HSTRING::from(method);
        let params = HSTRING::from(params.to_string());
        unsafe {
            let _ = view.CallDevToolsProtocolMethod(
                PCWSTR(method.as_ptr()),
                PCWSTR(params.as_ptr()),
                &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
            );
        }
    }
}

fn heard(page: Page, text: &str) {
    log(&format!("{page:?} {text}"));
    let Ok(m) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    let kind = m["kind"].as_str().unwrap_or_default();
    with(page, |b| {
        if kind == "done" {
            if b.doing == Doing::Acting {
                let ok = m["ok"].as_bool().unwrap_or(false);
                // Only WebView2 can confirm that the file has been saved.
                if ok && b.studio_download.is_some() {
                    return;
                }
                FOUND.with(|f| *f.borrow_mut() = m["items"].clone());
                act_over(b, ok, m["why"].as_str().unwrap_or_default());
            }
            return;
        }
        if kind == "draft" {
            // Run in the page's own world, as only there is its comment
            // draft seen. The script is BlisStudio's own; the page gives
            // only the mode and the words, as JSON.
            if b.doing == Doing::Acting {
                let call = format!(
                    "({DRAFT})({}, {})",
                    serde_json::json!(m["mode"].as_str().unwrap_or("read")),
                    serde_json::json!(m["text"].as_str().unwrap_or_default())
                );
                main_world(&b.view, &call);
            }
            return;
        }
        if kind == "keys" || kind == "enter" {
            // Typed into the page's focused box, or Enter, as real keys.
            if b.doing == Doing::Acting {
                type_keys(&b.view, m["text"].as_str().filter(|_| kind == "keys"));
            }
            return;
        }
        if kind == "signed-in" {
            let yes = m["value"].as_bool().unwrap_or(false);
            if b.doing == Doing::Checking {
                b.doing = Doing::Nothing;
                tell(b, yes);
                // The songs' page was loaded before this sign-in.
                with(Page::Songs, |b| b.stale = true);
            }
            return;
        }
        if b.doing != Doing::Playing && !matches!(kind, "state" | "ended" | "error") {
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
                s.failed = Some("suno.com would not show this song, as BlisStudio's browser is not signed in to suno.com. Choose Sign in to Suno, in the File menu, then try again.".into());
                b.doing = Doing::Nothing;
            }
            "no-button" => {
                s.failed = Some("suno.com showed no Play button for this song. Suno may have changed its site. Song, Open on suno.com, plays it in your own browser.".into());
                b.doing = Doing::Nothing;
            }
            // Before it has started, Play is being pressed until it does.
            "error" if s.started && s.trouble.is_none() => {
                s.trouble = Some((Instant::now(), s.at));
                b.doing = Doing::Playing;
                if let Some(id) = &b.song_id {
                    run(&view, &format!("window.__blisstudio.start('{id}')"));
                }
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
                    // Its "ended" may not have come: held all the same.
                    run(&view, "window.__blisstudio && window.__blisstudio.stop();");
                }
                if playing && s.trouble.is_some_and(|(_, was)| (at - was).abs() > 0.3) {
                    s.trouble = None;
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
                            "(() => {{ const a = window.__blisstudio.audio(); if (!a) return; a.preservesPitch = true; a.playbackRate = {}; window.__blisstudio.volume({}); if ({}) a.pause(); }})()",
                            s.speed,
                            heard_at(s.volume),
                            !s.want_playing
                        ),
                    );
                    // Development only: to see the end of a song without
                    // waiting for it.
                    if crate::dev_var("BLISSTUDIO_PROBE_END").is_ok() && s.secs > 5.0 {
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
    if ensure(Page::Songs, owner).is_ok() {
        with(Page::Songs, |b| {
            // A song asked for while the browser was starting has a page of
            // its own on the way, which this one would cut off.
            if b.song.is_none()
                && source(&b.view).is_none_or(|u| !u.starts_with("https://suno.com/"))
            {
                go(&b.view, READY_PAGE);
            }
        });
    }
}

/// Finds out, out of sight, whether this browser is signed in to suno.com:
/// `owner` is then sent WM_WEB_SIGNED_IN, LPARAM 2. Err: why the browser
/// could not start, in words.
pub fn check(owner: HWND) -> Result<(), String> {
    ensure(Page::Tasks, owner)?;
    with(Page::Tasks, |b| {
        interrupt(b);
        b.doing = Doing::Checking;
        b.tell = Some(owner);
        b.after = 2;
        load(b, HOME_PAGE);
    });
    Ok(())
}

/// Makes `task` on suno.com's own page, out of sight. `owner` is sent
/// WM_WEB_DONE when it is over, and `outcome` then says how it went. Err: the
/// browser could not start, or is busy, in words.
pub fn act(owner: HWND, task: Task) -> Result<(), String> {
    // Only an ID goes into the page's address.
    let id = task.id();
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err("Suno gave this an ID BlisStudio does not understand.".into());
    }
    ensure(Page::Tasks, owner)?;
    let busy = "BlisStudio's internal browser is busy. Wait a moment, then try again.";
    with(Page::Tasks, |b| {
        if b.doing != Doing::Nothing {
            return Err(busy.to_string());
        }
        b.doing = Doing::Acting;
        b.tell = Some(owner);
        OUTCOME.with(|o| o.borrow_mut().clear());
        if matches!(
            &task,
            Task::OpenStudio { .. } | Task::Studio { .. } | Task::StudioProjects(_)
        ) {
            b.studio_size = true;
            unsafe {
                let _ = b.controller.SetBounds(RECT {
                    left: 0,
                    top: 0,
                    right: 1550,
                    bottom: 940,
                });
            }
        }
        // Keep the original document. A navigation would invalidate every
        // project reference, especially when several rows share a title.
        let resume = matches!(
            &task,
            Task::StudioProjects(Projects::Open(_) | Projects::Delete(_))
                | Task::Studio {
                    export: Some(_),
                    ..
                }
        );
        if resume {
            let error = if !same_page(&source(&b.view).unwrap_or_default(), &task.page()) {
                Some("Studio is no longer open. Refresh My Projects.".to_string())
            } else if let Task::Studio {
                export: Some((_, path)),
                ..
            } = &task
            {
                studio_download(b, path).err()
            } else {
                None
            };
            if let Some(error) = error {
                fit(b.host, &b.controller);
                b.studio_size = false;
                b.doing = Doing::Nothing;
                b.tell = None;
                return Err(error);
            }
            let timeout = if b.studio_download.is_some() {
                300_000
            } else {
                ACT_MS
            };
            unsafe {
                SetTimer(Some(b.host), ACT_TIMER, timeout, None);
            }
            run(&b.view, &task.script());
            return Ok(());
        }
        // Known before the navigation starts, so that its ID is kept.
        let page = task.page();
        b.task = Some(task);
        b.act_nav = None;
        go(&b.view, &page);
        unsafe {
            SetTimer(Some(b.host), ACT_TIMER, ACT_MS, None);
        }
        Ok(())
    })
    .unwrap_or_else(|| Err(busy.to_string()))
}

/// How the last change on suno.com went: empty when it was made, or why not,
/// as a short code: offline, signed-out, no-page, too-long, already, or what
/// the page found missing.
pub fn outcome() -> String {
    OUTCOME.with(|o| o.borrow().clone())
}

/// What the last change found: for ListTrash, a list of objects with kind
/// ("song" or "playlist"), id, title and style.
pub fn found() -> serde_json::Value {
    FOUND.with(|f| f.borrow_mut().take())
}

/// Sign out: the internal browser forgets suno.com, its sign-in and all
/// it kept, so that the next sign-in can be another account (log entry 25).
/// Err: the browser could not start, or would not forget, in words.
pub fn forget_suno(owner: HWND) -> Result<(), String> {
    ensure(Page::Tasks, owner)?;
    with(Page::Songs, |b| {
        b.song = None;
        b.doing = Doing::Nothing;
        b.stale = true;
        go(&b.view, "about:blank");
    });
    with(Page::Tasks, |b| {
        interrupt(b);
        b.doing = Doing::Nothing;
        b.task = None;
        go(&b.view, "about:blank");
        let profile = b
            .view
            .cast::<ICoreWebView2_13>()
            .and_then(|v| unsafe { v.Profile() })
            .and_then(|p| p.cast::<ICoreWebView2Profile2>());
        match profile {
            Ok(p) => unsafe {
                p.ClearBrowsingDataAll(&ClearBrowsingDataCompletedHandler::create(Box::new(|_| {
                    Ok(())
                })))
                .map_err(|e| {
                    format!(
                        "The internal browser would not forget suno.com: {}",
                        e.message()
                    )
                })
            },
            Err(e) => Err(format!(
                "The internal browser would not forget suno.com: {}",
                e.message()
            )),
        }
    })
    .unwrap_or_else(|| Err("The internal browser did not start.".into()))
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
    with(Page::Tasks, |b| {
        if b.doing == Doing::SigningInSuno {
            b.doing = Doing::Nothing;
            hide(b);
        }
    });
}

fn show_sign_in(owner: HWND, url: &str, doing: Doing) -> Result<(), String> {
    ensure(Page::Tasks, owner)?;
    with(Page::Tasks, |b| {
        interrupt(b);
        b.doing = doing;
        b.tell = Some(owner);
        b.after = 0;
        b.to_front = true;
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

/// The sign-in window goes, and the main window comes back to the front:
/// the sign-in window is not owned by it, so Windows would not do that.
fn hide(b: &Browser) {
    unsafe {
        let _ = ShowWindow(b.host, SW_HIDE);
        let _ = SetForegroundWindow(b.owner);
    }
}

/// The sign-in window was closed by the user, which cancels the sign-in.
fn closed(b: &mut Browser) {
    hide(b);
    if b.doing == Doing::SigningInSuno {
        b.doing = Doing::Nothing;
        if let Some(to) = b.tell.take() {
            unsafe {
                let _ = PostMessageW(Some(to), WM_WEB_CLOSED, WPARAM(0), LPARAM(0));
            }
        }
    }
}

unsafe extern "system" fn host_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Only the tasks' window is ever shown, for signing in.
    let page = match with(Page::Songs, |b| b.host == hwnd) {
        Some(true) => Page::Songs,
        _ => Page::Tasks,
    };
    unsafe {
        match msg {
            WM_SIZE => {
                with(page, |b| fit(hwnd, &b.controller));
                LRESULT(0)
            }
            WM_FRONT => {
                with(page, |b| {
                    let _ = SetForegroundWindow(b.host);
                    let _ = SetFocus(Some(b.host));
                    focus_page(b);
                });
                LRESULT(0)
            }
            WM_SETFOCUS => {
                with(page, |b| {
                    let _ = b
                        .controller
                        .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                });
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == ACT_TIMER => {
                let _ = KillTimer(Some(hwnd), ACT_TIMER);
                with(page, |b| {
                    if b.doing == Doing::Acting {
                        act_over(b, false, "too-long");
                    }
                });
                LRESULT(0)
            }
            WM_TIMER if wparam.0 == REST_TIMER => {
                rest(page);
                LRESULT(0)
            }
            // Closed by the user, it only goes out of sight; `rest` ends it.
            WM_CLOSE => {
                with(page, closed);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

/// The volume the page is given for a song at `percent`: no louder than the
/// ceiling for the time being.
fn heard_at(percent: u32) -> f64 {
    let ceiling = crate::player::CEILING.load(std::sync::atomic::Ordering::Relaxed);
    f64::from(percent.min(ceiling)) / 100.0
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
        ensure(Page::Songs, owner)?;
        log("browser ready");
        let speed = speed.clamp(crate::player::SLOWEST, crate::player::FASTEST);
        if with(Page::Tasks, |b| b.doing == Doing::SigningInSuno).unwrap_or(false) {
            return Err("Suno's sign-in page is open in the browser that plays songs. Finish signing in, or close it with Alt+F4, then try again.".to_string());
        }
        with(Page::Songs, |b| {
            let now = Instant::now();
            b.song = Some(Song {
                at: 0.0,
                secs: 0.0,
                playing: false,
                stamp: now,
                trouble: None,
                started: false,
                ended: false,
                failed: None,
                opened: now,
                want_playing: true,
                speed,
                volume: b.volume,
                applied: false,
            });
            b.song_id = Some(id.to_string());
            let afresh = std::mem::take(&mut b.stale);
            begin(b, afresh);
        });
        Ok(WebPlayer { speed })
    }

    fn song<R>(&self, f: impl FnOnce(&mut Song, &ICoreWebView2) -> R) -> Option<R> {
        with(Page::Songs, |b| {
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
        with(Page::Songs, |b| b.volume = v);
        VOLUME.store(v, std::sync::atomic::Ordering::Relaxed);
        self.tell(&format!("window.__blisstudio.volume({});", heard_at(v)));
        v
    }

    /// `player::CEILING` has changed: heard at once.
    pub fn ceiling_changed(&self) {
        self.tell(&format!(
            "window.__blisstudio.volume({});",
            heard_at(self.volume())
        ));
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
            if s.failed.is_none() && s.trouble.is_some_and(|(t, _)| t.elapsed() > TROUBLE_LIMIT) {
                s.trouble = None;
                s.failed = Some("suno.com could not play this song.".into());
            }
            s.failed.take()
        })
        .unwrap_or_else(|| Some("The song stopped, as you signed out of Suno.".into()))
    }

    pub fn play(&self) {
        self.song(|s, _| {
            s.want_playing = true;
            // At the end the site is back at the start, as BlisStudio's own
            // player would be.
            s.ended = false;
        });
        self.tell("window.__blisstudio.release(); a.play();");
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
        // Whether or not it had started: the page must not go on playing
        // by itself, out of the Play window's reach.
        with(Page::Songs, |b| {
            if b.song.is_some() {
                run(
                    &b.view,
                    "window.__blisstudio && window.__blisstudio.stop();",
                );
            }
            if b.doing == Doing::Playing {
                b.doing = Doing::Nothing;
            }
            b.song = None;
        });
    }
}

#[cfg(test)]
mod act_tests {
    use super::*;

    #[test]
    fn studio_publishes_only_zip_downloads_and_never_replaces_files() {
        let dir = std::env::temp_dir().join(format!("blis-studio-{:016x}", rand::random::<u64>()));
        std::fs::create_dir(&dir).unwrap();
        let part = dir.join("download.zip.part");
        let destination = dir.join("Studio - Cover.zip");
        std::fs::write(&part, b"<html>").unwrap();
        assert!(!finish_studio_zip(&part, &destination));
        assert!(!destination.exists());
        std::fs::write(&part, b"PK\x03\x04test").unwrap();
        std::fs::write(&destination, b"previous").unwrap();
        assert!(!finish_studio_zip(&part, &destination));
        assert_eq!(std::fs::read(&destination).unwrap(), b"previous");
        let next = crate::worker::free_name(&dir, "Studio - Cover.zip");
        assert!(finish_studio_zip(&part, &next));
        assert!(!part.exists());
        assert_eq!(std::fs::read(&next).unwrap(), b"PK\x03\x04test");
        std::fs::remove_file(next).unwrap();
        std::fs::remove_file(destination).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn studio_export_keeps_the_local_path_out_of_the_page() {
        let task = Task::Studio {
            title: "Cover \"one\"".into(),
            export: Some((vec!["Lead\nVoice".into()], "private-folder/mix.zip".into())),
        };
        assert_eq!(task.page(), "https://suno.com/studio");
        let script = task.script();
        assert!(!script.contains("private-folder"));
        let arg = script
            .strip_prefix(&format!("({})(", include_str!("studio.js")))
            .unwrap();
        let data: serde_json::Value = serde_json::from_str(arg.strip_suffix(')').unwrap()).unwrap();
        assert_eq!(data["title"], "Cover \"one\"");
        assert_eq!(data["tracks"][0], "Lead\nVoice");
    }

    /// The change's script runs only on its own page, not on one left
    /// loading from before.
    #[test]
    fn same_page_ignores_what_the_site_adds() {
        assert!(same_page(
            "https://suno.com/me/trash",
            "https://suno.com/me/trash"
        ));
        assert!(same_page(
            "https://suno.com/me/trash/",
            "https://suno.com/me/trash"
        ));
        assert!(same_page(
            "https://suno.com/me/trash?tab=songs",
            "https://suno.com/me/trash"
        ));
        assert!(same_page(
            "https://suno.com/create?wid=abc&x=1",
            "https://suno.com/create?wid=abc"
        ));
        assert!(!same_page(
            "https://suno.com/explore",
            "https://suno.com/me/trash"
        ));
        assert!(!same_page(
            "https://suno.com/create?wid=abd",
            "https://suno.com/create?wid=abc"
        ));
    }

    /// A name goes into the page's script as JSON, so quotes and the like
    /// stay inside it; each change opens its own page.
    #[test]
    fn tasks_make_safe_scripts_and_the_right_pages() {
        let t = Task::RenamePlaylist {
            id: "p1".into(),
            name: "Rock \"n\" roll'); alert(1); ('".into(),
        };
        let js = t.script();
        let arg = js
            .strip_prefix("window.__blisstudio && window.__blisstudio.act(")
            .and_then(|r| r.strip_suffix(')'))
            .unwrap();
        let v: serde_json::Value = serde_json::from_str(arg).unwrap();
        assert_eq!(v["kind"], "rename-playlist");
        assert_eq!(v["name"], "Rock \"n\" roll'); alert(1); ('");
        assert_eq!(t.page(), "https://suno.com/playlist/p1");
        let w = Task::DeleteWorkspace {
            id: "w1".into(),
            old: "Drafts".into(),
        };
        assert_eq!(w.page(), "https://suno.com/create?wid=w1");
        assert!(w.script().contains(r#""old":"Drafts""#));
        let v = Task::Visibility {
            id: "p2".into(),
            public: true,
        };
        assert!(v.script().contains(r#""public":true"#));
    }
}
