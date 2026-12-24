//! What tries BlisStudio out while it is developed: `BLISSTUDIO_PROBE` and its
//! kinds. A released BlisStudio takes no notice of them (`crate::dev_var`).

use super::*;

/// Development only, for checking the Play window with the accessibility
/// probe, which cannot press keys: `BLISSTUDIO_PROBE=play` plays the first
/// song that can be played, once, when the list and the downloads are known.
/// As VidFetch's VF_PROBE.
pub(super) fn probe_play(hwnd: HWND, app: &mut App) {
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

/// Development only, for trying out the website player unsigned and unheard
/// (with BLISSTUDIO_SILENT): `BLISSTUDIO_PROBE=website:<id>` opens the Play
/// window on that song, through suno.com, as BlisStudio starts.
///
/// `BLISSTUDIO_PROBE=sign-in` starts Suno's own sign-in instead, in the
/// internal browser, to see where focus lands in it.
pub(super) fn probe_website(hwnd: HWND, app: &mut App) {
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

/// A made-up offer for the probes, with a voice and a custom model of
/// each, so their boxes can be checked.
pub(super) fn probe_offer() -> crate::create::Offer {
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
