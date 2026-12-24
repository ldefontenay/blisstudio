//! Discover: suno.com's songs, creators and playlists, their comments, and
//! notifications.

use super::*;

/// A Discover page has been read: shown, if it is still the list wanted.
pub(super) fn browse_arrived(hwnd: HWND, app: &mut App, found: &serde_json::Value, base: &str) {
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
pub(super) const WEB_PARTS: [(&str, &str); 5] = [
    ("songs", "Songs"),
    ("creators", "Creators"),
    ("playlists", "Playlists"),
    ("albums", "Albums"),
    ("genres", "Genres"),
];

/// Whether a row of Discover belongs in a part.
pub(super) fn in_part(song: &Song, part: &str) -> bool {
    match part {
        "creators" => song.status == "creator",
        "playlists" => song.status == "public-playlist",
        "albums" => song.status == "album",
        "genres" => song.status == "genre",
        _ => !not_a_song(song),
    }
}

/// A Discover view's page, without the part after "#".
pub(super) fn web_base(path: &str) -> &str {
    path.split('#').next().unwrap_or(path)
}

/// The name of the Discover list whose page is `base`.
pub(super) fn web_name(offered: &[View], base: &str) -> Option<String> {
    offered.iter().find_map(|v| match v {
        View::Web(p, n) if p == base => Some(n.clone()),
        _ => None,
    })
}

/// The Discover list shown, from what has been read: all of it, or the
/// part its tree item names. Said in a few words; `arrived` when it has
/// just come from suno.com, with the earcon.
pub(super) fn show_web(hwnd: HWND, app: &mut App, base: &str, arrived: bool) {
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
pub(super) fn not_a_song(song: &Song) -> bool {
    matches!(
        song.status.as_str(),
        "creator" | "public-playlist" | "album" | "genre" | "more"
    )
}

/// The last row of a Discover list, which fetches more.
pub(super) fn more_row(song: &Song) -> bool {
    song.status == "more"
}

/// Someone else's song, or a creator or playlist, in Discover.
pub(super) fn others(song: &Song) -> bool {
    !song.handle.is_empty() || not_a_song(song)
}

/// Remembers the list shown and the row chosen in it, for Backspace and
/// Escape to go back to.
pub(super) fn leave_trail(hwnd: HWND, app: &mut App) {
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
pub(super) fn open_discovered(hwnd: HWND, app: &mut App, view: View) {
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
pub(super) fn creator_of(song: &Song) -> Option<(String, String)> {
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
pub(super) fn creator_songs(hwnd: HWND, app: &mut App) {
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
pub(super) fn follow(hwnd: HWND, app: &mut App, on: bool) {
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
pub(super) fn more_songs(hwnd: HWND, app: &mut App) {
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
pub(super) fn comment_song(hwnd: HWND, app: &mut App) -> Option<Song> {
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
pub(super) fn comments(hwnd: HWND, app: &mut App) {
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
pub(super) fn write_comment(hwnd: HWND, app: &mut App) {
    if comment_song(hwnd, app).is_none() {
        return;
    }
    app.write_next = true;
    comments(hwnd, app);
}

/// Song, Edit the song's text: fetched first, as the list may not hold its
/// lyrics, then shown to change.
pub(super) fn edit_song(hwnd: HWND, app: &mut App) {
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
pub(super) fn notifications(hwnd: HWND, app: &mut App) {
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
pub(super) fn notifications_text(found: &serde_json::Value) -> (usize, String) {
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
pub(super) fn comments_text(found: &serde_json::Value, more: bool) -> String {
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
pub(super) fn first_rounds(base: &str) -> u32 {
    if base.starts_with("/@") { 4 } else { 2 }
}

/// View, Find on suno.com: songs, creators and playlists by anyone.
pub(super) fn find_all(hwnd: HWND, app: &mut App) {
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
pub(super) fn percent(words: &str) -> String {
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
