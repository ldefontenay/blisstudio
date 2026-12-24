//! Publishing songs, the trash, and deleting for good.

use super::*;

/// What is in the trash has been read from suno.com: shown, if the Trash is
/// still the list wanted.
pub(super) fn trash_arrived(hwnd: HWND, app: &mut App, found: &serde_json::Value, partial: bool) {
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
pub(super) fn remove_row(hwnd: HWND, app: &mut App, id: &str) {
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
pub(super) fn public_words(song: &Song) -> &'static str {
    if song.visibility == "public" {
        "Make private, &unpublish"
    } else {
        "Make p&ublic..."
    }
}

/// A playlist in the trash, shown in the Trash among songs.
pub(super) fn trashed_playlist(song: &Song) -> bool {
    song.status == "playlist"
}

pub(super) const IN_TRASH: &str =
    "This is in the trash. Song, Restore from the trash, puts it back first.";

/// Publishes the song with the focus, after asking, or makes it private
/// again, and only that one, as it reaches other people: through Suno's connection for apps.
pub(super) fn publish_song(hwnd: HWND, app: &mut App) {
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
pub(super) fn trash_song(hwnd: HWND, app: &mut App) {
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
pub(super) fn restore(hwnd: HWND, app: &mut App) {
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
pub(super) fn purge(hwnd: HWND, app: &mut App) {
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
