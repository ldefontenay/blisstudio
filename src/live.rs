//! Live checks against Suno, for the maintenance workflow
//! (`.claude/skills/maintain-blisstudio`). None runs unless asked for, and
//! `maintenance/check.py` asks for them all. After VidFetch's live tests.
//!
//! They use the hidden browser and the scripts BlisStudio itself uses, with
//! no window shown and no sound heard, so they do not get in the way of a
//! BlisStudio the user has open. They only read, but for `live_change`,
//! which wants a playlist made for it. Each new feature that reads or changes
//! something on suno.com, or reads a new reply of the MCP server's, gets a
//! check here.
//!
//! A line beginning "CHECKED" was tried and worked; "NOT CHECKED" was not
//! tried, and is no pass.

use std::time::{Duration, Instant};

use serde_json::Value;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage,
};

use crate::web::{self, Task, WM_WEB_DONE, WM_WEB_SIGNED_IN, WebPlayer};

/// The browser, for one test: its pages close at the end, however it ends.
struct Live;

impl Live {
    fn start() -> Live {
        for (name, why) in [
            ("BLISSTUDIO_DATA", "a full path to a scratch folder"),
            ("BLISSTUDIO_SILENT", "1, so that nothing is heard"),
        ] {
            assert!(std::env::var_os(name).is_some(), "Set {name}: {why}.");
        }
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        Live
    }

    /// Deals with messages until `done` answers, or `secs` have gone by.
    /// With no window of ours, BlisStudio's own come to the thread.
    fn wait<R>(&self, secs: u64, mut done: impl FnMut(Option<&MSG>) -> Option<R>) -> Option<R> {
        let end = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < end {
            let mut m = MSG::default();
            let got = unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool();
            if let Some(r) = done(got.then_some(&m)) {
                return Some(r);
            }
            if got {
                unsafe {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            } else {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        None
    }

    /// Does `task` as BlisStudio does: what it found, or why it failed.
    fn act(&self, task: Task) -> Result<Vec<Value>, String> {
        web::act(HWND::default(), task)?;
        let ok = self
            .wait(70, |m| {
                m.filter(|m| m.message == WM_WEB_DONE)
                    .map(|m| m.wParam.0 == 1)
            })
            .ok_or("no answer")?;
        let found = web::found();
        if !ok {
            return Err(web::outcome());
        }
        Ok(found.as_array().cloned().unwrap_or_default())
    }

    fn browse(&self, path: &str) -> Vec<Value> {
        let found = self
            .act(Task::Browse {
                path: path.into(),
                more: 0,
                following: false,
            })
            .unwrap_or_else(|why| panic!("{path} could not be read: {why}"));
        assert!(!found.is_empty(), "{path} was read, but nothing was found");
        found
    }

    fn signed_in(&self) -> bool {
        web::check(HWND::default()).expect("the browser would not start");
        self.wait(60, |m| {
            m.filter(|m| m.message == WM_WEB_SIGNED_IN)
                .map(|m| m.wParam.0 == 1)
        })
        .expect("suno.com did not say whether this browser is signed in")
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        web::close_pages();
    }
}

fn kinds<'a>(items: &'a [Value], kind: &str) -> Vec<&'a Value> {
    items.iter().filter(|i| i["kind"] == kind).collect()
}

fn word<'a>(item: &'a Value, key: &str) -> &'a str {
    item[key].as_str().unwrap_or_default()
}

/// Explore is read; a song on it plays, moves and stops, and its comments
/// are read meanwhile, on the browser's other page.
#[test]
#[ignore = "live: reads suno.com"]
fn live_explore_play_and_comments() {
    let new = !crate::config::local_dir().join("Browser").exists();
    let live = Live::start();
    // As BlisStudio does when it starts. A song asked for at once in a
    // browser that has never seen suno.com fails, with the page's "player
    // error 4", so a new folder is given a moment.
    web::warm(HWND::default());
    if new {
        println!("A new browser folder: suno.com is given 10 seconds first.");
        live.wait(10, |_| None::<()>);
    }
    let found = live.browse("/explore");
    let songs = kinds(&found, "song");
    assert!(!songs.is_empty(), "Explore holds no songs");
    let titled = songs.iter().filter(|s| !word(s, "title").is_empty());
    let credited = songs.iter().filter(|s| !word(s, "handle").is_empty());
    println!(
        "CHECKED explore: {} songs, {} with a title, {} with a creator; {} playlists",
        songs.len(),
        titled.clone().count(),
        credited.clone().count(),
        kinds(&found, "playlist").len()
    );
    assert!(titled.count() * 2 > songs.len(), "most songs have no title");
    assert!(
        credited.count() * 2 > songs.len(),
        "most songs have no creator"
    );

    let id = word(songs[0], "id").to_string();
    let p = WebPlayer::open(HWND::default(), &id, 1.0).expect("the player would not open");
    let began = Instant::now();
    // The comments are asked for while it plays, as a user may.
    let comments = live.act(Task::Comments {
        id: id.clone(),
        more: 0,
    });
    live.wait(35, |_| {
        if let Some(why) = p.take_failure() {
            panic!("the song did not play: {why}");
        }
        (p.ready() && p.at() > 1.0).then_some(())
    })
    .expect("the song did not start");
    println!(
        "CHECKED playing: {:.0} seconds long, heard within {:.0} seconds",
        p.secs(),
        began.elapsed().as_secs_f64()
    );
    assert!(p.secs() > 0.0, "its length is not known");
    p.seek(p.secs() / 2.0);
    let half = p.secs() / 2.0;
    // `at` runs on by itself while playing, so only a pause, whose place
    // the page gives, shows that the page moved.
    live.wait(4, |_| None::<()>);
    p.pause();
    live.wait(2, |_| None::<()>);
    let at = p.at();
    assert!(
        at > half - 1.0 && at < half + 12.0,
        "after a jump to {half:.0} it is at {at:.0}"
    );
    live.wait(2, |_| None::<()>);
    assert!((p.at() - at).abs() < 0.5, "it plays on while paused");
    println!("CHECKED jumping and pausing");

    match comments {
        Ok(c) => println!("CHECKED comments: {} read", c.len()),
        Err(why) if why == "signed-out" => println!("NOT CHECKED comments: not signed in"),
        Err(why) => panic!("comments could not be read: {why}"),
    }
}

/// A creator's page and a playlist's page open, from those on Explore.
#[test]
#[ignore = "live: reads suno.com"]
fn live_creator_and_playlist() {
    let live = Live::start();
    let found = live.browse("/explore");
    // Some creators show no songs of their own, so a few are tried.
    let mut handles: Vec<&str> = kinds(&found, "song")
        .iter()
        .map(|s| word(s, "handle"))
        .filter(|h| !h.is_empty())
        .collect();
    handles.dedup();
    let songs = handles.iter().take(3).find_map(|h| {
        let theirs = live.browse(&format!("/@{h}?page=songs"));
        let n = kinds(&theirs, "song").len();
        (n > 0).then_some(n)
    });
    println!(
        "CHECKED a creator's page: {} songs",
        songs.expect("three creators' pages show no songs")
    );
    let lists = kinds(&found, "playlist");
    let Some(list) = lists.first() else {
        println!("NOT CHECKED a playlist: Explore showed none");
        return;
    };
    let songs = live.browse(&format!("/playlist/{}", word(list, "id")));
    let n = kinds(&songs, "song").len();
    assert!(n > 0, "the playlist has no songs");
    println!("CHECKED a playlist: {n} songs");
}

/// What only a signed-in browser sees. Reads only.
#[test]
#[ignore = "live: reads suno.com"]
fn live_signed_in_pages() {
    let live = Live::start();
    if !live.signed_in() {
        println!(
            "NOT CHECKED search, the trash, notifications and For you: this browser is not signed in to suno.com"
        );
        return;
    }
    println!("CHECKED sign-in: the browser is signed in");
    let trash = live.act(Task::ListTrash).expect("the trash was not read");
    println!("CHECKED the trash: {} items", trash.len());
    let notes = live
        .act(Task::Notifications)
        .expect("notifications were not read");
    println!("CHECKED notifications: {}", notes.len());
    let mine = live.browse("/explore/feed/for-you");
    println!("CHECKED For you: {} songs", kinds(&mine, "song").len());
    let found = live.browse("/search?q=jazz");
    for kind in ["song", "creator", "playlist"] {
        let n = kinds(&found, kind).len();
        assert!(n > 0, "search found no {kind}");
        println!("CHECKED search: {n} of kind {kind}");
    }
}

/// Renames a playlist made for this, makes it public and private again, and
/// deletes it. It changes the account, so it runs only when given the
/// playlist's ID, which must be an empty one made for it a moment before
/// (see the workflow). Nothing else is touched.
#[test]
#[ignore = "live: changes the account"]
fn live_change() {
    let Some(id) = std::env::var("BLISSTUDIO_CHECK_PLAYLIST")
        .ok()
        .filter(|id| !id.is_empty())
    else {
        println!("NOT CHECKED renaming, publishing and deleting: no playlist was given");
        return;
    };
    let live = Live::start();
    if !live.signed_in() {
        println!("NOT CHECKED renaming, publishing and deleting: not signed in");
        return;
    }
    for (what, task) in [
        (
            "renaming a playlist",
            Task::RenamePlaylist {
                id: id.clone(),
                name: "BlisStudio check, renamed".into(),
            },
        ),
        (
            "making it public",
            Task::Visibility {
                id: id.clone(),
                public: true,
            },
        ),
        (
            "making it private",
            Task::Visibility {
                id: id.clone(),
                public: false,
            },
        ),
        ("deleting it", Task::DeletePlaylist { id: id.clone() }),
    ] {
        live.act(task)
            .unwrap_or_else(|why| panic!("{what} failed: {why}"));
        println!("CHECKED {what}");
    }
}

/// The MCP server's answers, as the probe has just saved them, read with
/// BlisStudio's own code. Their text is never printed: they are the user's.
#[test]
#[ignore = "wants the probe's replies"]
fn live_replies_are_understood() {
    use crate::suno;
    let read = |tool: &str| -> Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("test-data/phase-0")
            .join(format!("call-{tool}.json"));
        let age = path
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .expect("run the probe first");
        assert!(age < Duration::from_secs(86_400), "{tool}'s reply is old");
        let v: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        crate::mcp::tool_result(&v["result"]).unwrap_or_else(|e| panic!("{tool}: {e}"))
    };
    let usage = suno::parse_usage(&read("account-usage"));
    assert!(!usage.plan.is_empty() && usage.monthly_limit > 0 && !usage.renews_on.is_empty());
    assert!(!usage.models.is_empty(), "no models");
    println!(
        "CHECKED account-usage: {}, models {}",
        usage.plan,
        usage.models.join(", ")
    );
    assert!(!suno::parse_me(&read("account-me")).handle.is_empty());
    println!("CHECKED account-me");
    let page = suno::parse_page(&read("library-list"));
    assert!(!page.songs.is_empty(), "the library is empty");
    for s in &page.songs {
        assert!(!s.id.is_empty() && !s.status.is_empty() && !s.created_at.is_empty());
        assert!(s.status != "complete" || s.duration > 0.0, "no length");
    }
    // Some songs have no model, such as those uploaded.
    assert!(page.songs.iter().any(|s| !s.model.is_empty()), "no models");
    println!("CHECKED library-list: {} songs", page.songs.len());
    println!(
        "CHECKED library-liked: {} songs",
        suno::parse_page(&read("library-liked")).songs.len()
    );
    for (tool, key) in [
        ("playlists-list", "playlists"),
        ("workspaces-list", "workspaces"),
    ] {
        let v = read(tool);
        let held = v[key]
            .as_array()
            .unwrap_or_else(|| panic!("{tool}: no {key}"));
        let groups = suno::parse_groups(&v, key);
        assert_eq!(groups.len(), held.len(), "{tool}: some were not understood");
        assert!(groups.iter().all(|g| !g.name.is_empty()));
        println!("CHECKED {tool}: {}", groups.len());
    }
}

/// Optional, read-only Studio check. An explicit one-based index also
/// exercises the second WebView call without splitting, exporting or deleting.
#[test]
#[ignore = "live: reads My Projects in a signed-in Studio browser"]
fn live_studio_projects() {
    use crate::web::{Projects, StudioRow};
    let live = Live::start();
    let items = live
        .act(Task::StudioProjects(Projects::List))
        .expect("Studio picker");
    let rows: Vec<StudioRow> = items
        .into_iter()
        .map(|r| serde_json::from_value(r).expect("Studio row"))
        .collect();
    assert_eq!(
        rows.iter()
            .map(|r| &r.key)
            .collect::<std::collections::HashSet<_>>()
            .len(),
        rows.len()
    );
    println!("CHECKED Studio, {} project cards.", rows.len());
    if let Ok(index) = std::env::var("BLISSTUDIO_STUDIO_INDEX") {
        let n = index.parse::<usize>().unwrap().checked_sub(1).unwrap();
        let selection = rows[n].clone();
        live.wait(1, |_| None::<()>);
        let tracks = live
            .act(Task::StudioProjects(Projects::Open(selection)))
            .expect("Open selected card");
        assert!(!tracks.is_empty() && tracks.iter().all(Value::is_string));
        println!(
            "CHECKED Studio, project {} opened, {} tracks.",
            n + 1,
            tracks.len()
        );
    }
}
