//! Changes made on suno.com's own pages, in the internal browser, one after
//! another, and what is said as each is over.

use super::*;

/// Starts a change on suno.com's own page, out of sight. One runs at a
/// time; others wait their turn, so several songs can be moved to the trash
/// one after another.
pub(super) fn act(hwnd: HWND, app: &mut App, task: Task, doing: &str, g: Group) {
    if app.acting.is_some() {
        // A list to read replaces any other still waiting: only the one
        // last chosen is wanted.
        if task.lists() {
            app.queue.retain(|(t, _, _)| !t.lists());
        }
        app.queue.push_back((task, g, doing.to_string()));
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
pub(super) fn noun(task: &Task) -> &'static str {
    match task {
        Task::StudioProjects(_) => "Studio project",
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
pub(super) fn acted(hwnd: HWND, app: &mut App, ok: bool) {
    let Some((task, g)) = app.acting.take() else {
        return;
    };
    let why = crate::web::outcome();
    let found = crate::web::found();
    if let Task::StudioProjects(action) = &task {
        match action {
            crate::web::Projects::Open(row) if ok => {
                return studio_tracks(hwnd, app, row.title.clone(), found, g);
            }
            _ => {
                projects::finished(hwnd, app, action, ok, &why, found);
                return next_task(hwnd, app);
            }
        }
    }
    if let Task::OpenStudio { title, .. } = task {
        if ok {
            let summary = found
                .as_str()
                .unwrap_or("Studio did not return the stem list.");
            crate::message::report(
                hwnd,
                "Studio - Advanced Split",
                &format!("{title}\r\n{summary}"),
            );
        } else {
            let reason = match why.as_str() {
                "signed-out" => "Sign in to Suno in the File menu first.",
                "busy-project" => {
                    "Studio has an active project. Open an empty project before importing a song."
                }
                "library" => "Studio did not open the song library.",
                "song" => "Studio could not identify this exact song in the search results.",
                "mix" => "Studio did not offer Single-track for this song.",
                "clip" => {
                    "Studio did not show the imported clip. Check the project before retrying."
                }
                _ => "Studio could not read Advanced Split. No split was requested.",
            };
            refused(hwnd, app, reason);
        }
        return next_task(hwnd, app);
    }
    if let Task::Studio { title, export } = task {
        if !ok {
            let reason = match why.as_str() {
                "signed-out" => "Sign in to Suno in the File menu first.",
                "project" => "Studio did not show the project menu or the project browser.",
                "picker" => "Studio did not open My Projects.",
                "ambiguous" => {
                    "Several projects have this title. Choose Studio, My projects to pick the right one."
                }
                "missing" => {
                    "No saved Studio project with this song title was found in My Projects."
                }
                "empty" => "Studio opened a matching project but did not show its tracks.",
                "changed" => "The project or its tracks changed. Start again.",
                "export" => "Studio did not offer Multitrack.",
                "download" => {
                    "Could not save the Studio ZIP. Check the download folder before retrying."
                }
                "too-long" => "Studio timed out. Check the download folder before trying again.",
                _ => "Studio could not complete the export.",
            };
            refused(hwnd, app, reason);
        } else if let Some((_, path)) = export {
            say(hwnd, &format!("Studio archive saved. {}", path.display()));
        } else {
            return studio_tracks(hwnd, app, title, found, g);
        }
        return next_task(hwnd, app);
    }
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
            Task::OpenStudio { .. } | Task::Studio { .. } | Task::StudioProjects(_) => {
                unreachable!()
            }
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
        Task::OpenStudio { .. } | Task::Studio { .. } | Task::StudioProjects(_) => unreachable!(),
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
pub(super) fn act_many(hwnd: HWND, app: &mut App, items: Vec<(Task, Group, String)>) {
    app.queue.extend(items);
    if app.acting.is_none() {
        next_task(hwnd, app);
    }
}

/// The next change waiting, if any, starts, once the internal browser is
/// free: this is called again when a sign-in ends.
pub(super) fn next_task(hwnd: HWND, app: &mut App) {
    while app.acting.is_none()
        && crate::web::free()
        && let Some((task, g, doing)) = app.queue.pop_front()
    {
        // One that cannot start says why; the one after it is then tried.
        act(hwnd, app, task, &doing, g);
    }
}

fn studio_tracks(hwnd: HWND, app: &mut App, title: String, found: serde_json::Value, g: Group) {
    match serde_json::from_value::<Vec<String>>(found) {
        Ok(tracks) if !tracks.is_empty() => {
            let question = format!(
                "Studio project. {title}. {} tracks. {}. Export as a multitrack ZIP?",
                tracks.len(),
                tracks.join(", ")
            );
            if crate::message::ask(hwnd, &question, "&Export", "&Cancel", false) {
                let name = crate::worker::file_name_with(&format!("Studio - {title}"), "zip");
                let path = crate::worker::free_name(&app.cfg.download_folder, &name);
                act(
                    hwnd,
                    app,
                    Task::Studio {
                        title,
                        export: Some((tracks, path)),
                    },
                    "Exporting Studio tracks. Please wait.",
                    g,
                );
            }
        }
        _ => refused(hwnd, app, "Studio did not return any visible tracks."),
    }
    next_task(hwnd, app);
}
