//! Playing songs in the Play window, and downloading them.

use super::*;

pub(super) fn play_chosen(hwnd: HWND, app: &mut App) {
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
    // Playing already, out of sight: back to it.
    if listen::playing_now(&song.id) {
        return play_songs(hwnd, app.songs.clone(), i, true);
    }
    if !playable(app, &song) || !app.signed_in {
        return open_page(hwnd, app, &song, true);
    }
    play_songs(hwnd, app.songs.clone(), i, true);
}

/// The Play window on `songs[i]`, with the others before and after it. With
/// `in_list`, they are the list's, and the list follows what plays. It opens
/// in a moment, by a message of its own, when nothing holds `App`.
pub(super) fn play_songs(hwnd: HWND, songs: Vec<Song>, i: usize, in_list: bool) {
    TO_PLAY.with(|t| *t.borrow_mut() = Some((songs, i, in_list)));
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_PLAY_SONGS, WPARAM(0), LPARAM(0));
    }
}

/// What the Play window's song leaves for the main window: kept here from
/// when it opens until another does.
struct Session {
    /// Marked for the trash with Delete, by place, and those gone already.
    marked: Vec<usize>,
    gone: Vec<usize>,
    songs: Vec<(String, String)>,
    /// The settings its Extend window leaves.
    last_remix: std::rc::Rc<std::cell::RefCell<crate::remix::Remix>>,
    /// The main list still shows the songs played, and follows them.
    follows: bool,
}

thread_local! {
    static SESSION: std::cell::RefCell<Option<Session>> = const { std::cell::RefCell::new(None) };
}

fn session<R>(f: impl FnOnce(&mut Session) -> R) -> Option<R> {
    SESSION.with(|s| s.borrow_mut().as_mut().map(f))
}

/// The Play window is about to be shown again: its Extend window starts
/// from the settings last used in the main one.
pub(super) fn coming_back(app: &App) {
    session(|s| *s.last_remix.borrow_mut() = app.last_remix.clone());
}

/// The volume songs were last played at, kept for next time, as Windows keeps
/// it for downloaded songs.
pub(super) fn keep_volume(hwnd: HWND, app: &mut App) {
    let volume = crate::web::VOLUME.load(std::sync::atomic::Ordering::Relaxed);
    if volume != app.cfg.stream_volume {
        app.cfg.stream_volume = volume;
        save(hwnd, app);
    }
}

/// The Play window was closed, left with its song playing, or ended out of
/// sight (`how`, from listen.rs).
pub(super) fn play_over(hwnd: HWND, how: usize) {
    let Some(app) = (unsafe { app(hwnd) }) else {
        return;
    };
    if how == listen::OVER_UNSEEN {
        // A window may be open that still holds what is kept.
        if front(hwnd) == Front::Free {
            keep_volume(hwnd, app);
        }
        return;
    }
    keep_volume(hwnd, app);
    focus(hwnd, IDC_LIST);
    if how == listen::LEFT {
        say(
            hwnd,
            if listen::in_use() {
                "It plays on. F7 pauses it, F6 goes back to it."
            } else {
                "Left paused. F7 plays it, F6 goes back to it."
            },
        );
    }
    let marked = session(|s| {
        app.last_remix = s.last_remix.borrow().clone();
        // From now on the list is the user's: it no longer follows.
        s.follows = false;
        let marked = std::mem::take(&mut s.marked);
        s.gone.extend(&marked);
        marked.iter().map(|&i| s.songs[i].clone()).collect()
    });
    trash_marked(hwnd, app, marked.unwrap_or_default());
    next_task(hwnd, app);
}

/// Opens the Play window on what play_songs left. The song already playing
/// out of sight is gone back to, not started again.
pub(super) fn play_window(hwnd: HWND) {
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
    if in_list && listen::playing_now(&songs[i].id) {
        coming_back(app);
        listen::play_on();
        listen::ask(listen::Do::Window);
        return;
    }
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
    let trashed = app.view == View::Trash;
    let track_at = {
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
                // Moved there once the Play window closes or is left.
                let name = names[i].clone();
                t.bin = Some(Box::new(move || {
                    session(|s| {
                        if s.gone.contains(&i) {
                            format!("{name} is in the trash already.")
                        } else {
                            mark(&mut s.marked, i, &name)
                        }
                    })
                    .unwrap_or_default()
                }));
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
    // One still playing out of sight ends here, before its session does.
    listen::stop();
    SESSION.with(|s| {
        *s.borrow_mut() = Some(Session {
            marked: Vec::new(),
            gone: Vec::new(),
            songs: songs
                .iter()
                .zip(&names)
                .map(|(s, n)| (s.id.clone(), n.clone()))
                .collect(),
            last_remix: last_remix.clone(),
            follows: in_list,
        })
    });
    let first = track_at(i);
    let mut at = i;
    let step = move |next: bool| {
        let found = if next {
            (at + 1..songs.len()).find(|&j| can_play[j])
        } else {
            (0..at).rev().find(|&j| can_play[j])
        }?;
        at = found;
        // The list follows, so the song playing is the one chosen.
        if session(|s| s.follows).unwrap_or(false) {
            select_only(lb, found);
        }
        Some(track_at(found))
    };
    listen::show(
        hwnd,
        Listen {
            track: first,
            // Every song starts at normal speed (milestone 2c test).
            speed: 1.0,
            play_next,
            step: Some(Box::new(step)),
        },
    );
}

/// Delete in the Play window: marks song `i` for the trash, or takes the
/// mark off; what to say.
pub(super) fn mark(marked: &mut Vec<usize>, i: usize, name: &str) -> String {
    if let Some(at) = marked.iter().position(|&m| m == i) {
        marked.remove(at);
        return format!("{name} stays.");
    }
    marked.push(i);
    format!("{name} goes to the trash when you close or leave this window. Delete again keeps it.")
}

/// The songs marked in the Play window, by ID and name, go to the trash.
pub(super) fn trash_marked(hwnd: HWND, app: &mut App, songs: Vec<(String, String)>) {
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
pub(super) fn extend_from_here(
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
pub(super) fn song_names(songs: &[Song]) -> Vec<String> {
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
pub(super) fn ask_link(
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

pub(super) fn track(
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
pub(super) fn download(hwnd: HWND, app: &App, songs: Vec<(Song, String)>) {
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
