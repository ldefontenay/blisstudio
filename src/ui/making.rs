//! Making songs: New song, the Remix windows, stems, MIDI, sounds, speech and
//! uploads, and what happens when they are ready.

use super::*;

/// Enter: the Play window for a song that can be played here; any other
/// opens on suno.com, without asking (CLAUDE.md, constraint 6).
/// Create, New song: the Create window, then the worker makes the songs.
pub(super) fn create_song(hwnd: HWND, app: &mut App) {
    if needs_sign_in(hwnd, app) {
        return;
    }
    let start = app.last_request.clone();
    create_from(hwnd, app, start);
}

/// Create, Your voices: the list, then a voice's page on suno.com, or the
/// page for making a new one.
pub(super) fn your_voices(hwnd: HWND, app: &mut App, list: &[crate::voices::Voice]) {
    let n = list.len();
    set_text(
        hwnd,
        IDC_STATUS,
        &match n {
            0 => "You have no voices yet.".to_string(),
            1 => "You have 1 voice.".to_string(),
            n => format!("You have {n} voices."),
        },
    );
    let pick = crate::voices::show(hwnd, list);
    focus(hwnd, IDC_LIST);
    match pick {
        Some(crate::voices::Pick::Open(v)) => match crate::voices::page(&v) {
            Some(url) if browse(&url) => {
                app.voices_stale = true;
                say(
                    hwnd,
                    &format!(
                        "Opening {} on suno.com in your browser. There, its Public switch makes it public or private, Favorite this Voice loves it, Create with Voice makes a song in it, and More actions offers Edit, Share and Move to trash.",
                        v.name
                    ),
                );
            }
            Some(_) => refused(hwnd, app, "Windows could not open your browser."),
            None => refused(
                hwnd,
                app,
                "Suno gave this voice an ID BlisStudio does not understand.",
            ),
        },
        Some(crate::voices::Pick::New) => command(hwnd, app, IDM_MAKE_VOICE),
        None => say(hwnd, "Closed your voices."),
    }
}

/// What the Model and voice boxes offer.
pub(super) fn offer(app: &App) -> crate::create::Offer {
    crate::create::Offer {
        models: app
            .usage
            .as_ref()
            .map(|u| u.models.clone())
            .unwrap_or_default(),
        custom: app.custom_models.clone(),
        voices: app.voices.clone(),
        home: home(app),
    }
}

/// The workspace shown, if one is: where new songs are wanted, most likely.
pub(super) fn home(app: &App) -> Option<Group> {
    match &app.view {
        View::Workspace(id, name) => Some(Group {
            id: id.clone(),
            name: name.clone(),
            ..Group::default()
        }),
        _ => None,
    }
}

/// A window was closed without sending: `said`, and whether what was typed
/// in it is kept.
pub(super) fn closed_unsent(hwnd: HWND, said: &str, draft: &str) {
    if crate::drafts::has(draft) {
        say(
            hwnd,
            &format!("{said} What you typed is kept for next time."),
        );
    } else {
        say(hwnd, said);
    }
}

/// The Create window, starting from `start`, then the worker makes the
/// songs. Nothing is spent until the user presses Create in it.
pub(super) fn create_from(hwnd: HWND, app: &mut App, mut start: crate::create::Request) {
    let offer = offer(app);
    // A workspace shown now is where new songs are wanted, most likely.
    if let View::Workspace(id, name) = &app.view {
        start.workspace = Some(Group {
            id: id.clone(),
            name: name.clone(),
            ..Group::default()
        });
    }
    let credits = app.usage.as_ref().map(|u| u.credits);
    let key = start.draft_key();
    let asked = crate::create::ask(hwnd, &start, &offer, &app.workspaces, credits);
    focus(hwnd, IDC_LIST);
    match asked {
        Some(r) => {
            // The settings stay for the next song; the words are in the
            // draft, until these are made (test-milestone-16, step 19).
            app.last_request = crate::create::Request {
                again: None,
                ..r.without_words()
            };
            crate::history::add(&r);
            let draft = crate::drafts::ticket(&key);
            send(
                app,
                Command::Create {
                    request: Box::new(r),
                    draft,
                },
            );
        }
        None => {
            if crate::drafts::cleared() && start.again.is_none() {
                app.last_request = Default::default();
            }
            closed_unsent(hwnd, "No song created.", &key);
        }
    }
}

/// Create, Make this song again, with changes: the Create window, filled
/// in with the song's own title, lyrics, style and model, to change and
/// send. suno.com calls it "reuse prompt", which blind users found hard
/// there (log entry 23).
pub(super) fn reuse(hwnd: HWND, app: &mut App) {
    let Some(i) = remix_source(hwnd, app) else {
        return;
    };
    let song = app.songs[i].clone();
    if needs_sign_in(hwnd, app) {
        return;
    }
    // Someone else's: Suno lets apps read only the user's own, so what
    // suno.com's page said is used.
    if others(&song) {
        return reuse_song(hwnd, app, &song);
    }
    set_text(
        hwnd,
        IDC_STATUS,
        &format!("Fetching the words and style of {}.", suno::title_of(&song)),
    );
    send(app, Command::Reuse { id: song.id });
}

/// The request to start from, to make `song` again.
pub(super) fn reuse_request(
    song: &Song,
    models: &[String],
    last: &crate::create::Request,
) -> crate::create::Request {
    let lyrics = song.lyrics.trim().to_string();
    crate::create::Request {
        custom: true,
        title: song.title.trim().to_string(),
        instrumental: lyrics.is_empty(),
        lyrics,
        style: song.style.trim().to_string(),
        description: song.description.trim().to_string(),
        model: models.iter().find(|m| **m == song.model).cloned(),
        workspace: None,
        again: Some(song.id.clone()),
        ..last.clone()
    }
}

/// The Create window, filled in from `song`.
pub(super) fn reuse_song(hwnd: HWND, app: &mut App, song: &Song) {
    let models = app
        .usage
        .as_ref()
        .map(|u| u.models.clone())
        .unwrap_or_default();
    let start = reuse_request(song, &models, &app.last_request);
    set_text(
        hwnd,
        IDC_STATUS,
        &format!(
            "Making {} again: its title, lyrics and style are filled in. Change what you like, then press Create.",
            suno::title_of(song)
        ),
    );
    create_from(hwnd, app, start);
}

/// The chosen song, if it can be made into another: refused, and None, if
/// it cannot.
pub(super) fn remix_source(hwnd: HWND, app: &mut App) -> Option<usize> {
    let Some(i) = chosen_index(hwnd).filter(|&i| i < app.songs.len()) else {
        no_song(hwnd, app);
        return None;
    };
    if app.view == View::Trash {
        refused(hwnd, app, IN_TRASH);
        return None;
    }
    if not_a_song(&app.songs[i]) {
        refused(
            hwnd,
            app,
            "This is a creator or a playlist, not a song. Press Enter to see their songs, then choose one.",
        );
        return None;
    }
    if needs_sign_in(hwnd, app) {
        return None;
    }
    let song = &app.songs[i];
    let title = suno::title_of(song);
    let why = match song.status.as_str() {
        "submitted" | "queued" | "streaming" => Some(format!(
            "{title} is still being made. Suno can make something from it once it is finished."
        )),
        "error" => Some(format!(
            "Suno could not make {title}, so nothing can be made from it."
        )),
        _ => None,
    };
    if let Some(why) = why {
        refused(hwnd, app, &why);
        return None;
    }
    Some(i)
}

/// Create, Cover, Extend, Mash up or Edit with words: the Remix window for
/// the chosen song, then the worker makes the songs.
pub(super) fn remix(hwnd: HWND, app: &mut App, kind: crate::remix::Kind) {
    use crate::remix::{Kind, Source};
    let Some(i) = remix_source(hwnd, app) else {
        return;
    };
    let names = song_names(&app.songs);
    let source = |j: usize| Source {
        id: app.songs[j].id.clone(),
        name: names[j].clone(),
        duration: app.songs[j].duration,
        style: app.songs[j].style.clone(),
    };
    let me = source(i);
    // Songs it can be mashed up with: the others here that are finished.
    let others: Vec<Source> = (0..app.songs.len())
        .filter(|&j| {
            j != i
                && !trashed_playlist(&app.songs[j])
                && !matches!(
                    app.songs[j].status.as_str(),
                    "submitted" | "queued" | "streaming" | "error"
                )
        })
        .map(source)
        .collect();
    if kind == Kind::Mashup && others.is_empty() {
        return refused(
            hwnd,
            app,
            "A mashup needs a second song, from this same list. Show a list with more songs, such as My songs, then try again.",
        );
    }
    let mut start = app.last_remix.carried();
    start.kind = kind;
    // The song's own style, to change or keep.
    if matches!(kind, Kind::Cover | Kind::Extend) {
        start.style = me.style.clone();
    }
    if matches!(kind, Kind::Cover | Kind::Mashup) && app.last_remix.source.id.is_empty() {
        // The first time: the song keeps its words, as on suno.com.
        start.keep_lyrics = true;
    }
    start.source = me;
    if let View::Workspace(id, name) = &app.view {
        start.workspace = Some(Group {
            id: id.clone(),
            name: name.clone(),
            ..Group::default()
        });
    }
    let offer = offer(app);
    let credits = app.usage.as_ref().map(|u| u.credits);
    let key = start.draft_key();
    let asked = crate::remix::ask(hwnd, start, &others, &offer, &app.workspaces, credits);
    focus(hwnd, IDC_LIST);
    match asked {
        Some(r) => {
            app.last_remix = r.clone();
            let draft = crate::drafts::ticket(&key);
            send(
                app,
                Command::Remix {
                    remix: Box::new(r),
                    draft,
                },
            );
        }
        None => {
            if crate::drafts::cleared() {
                app.last_remix = Default::default();
            }
            closed_unsent(hwnd, "Nothing made.", &key);
        }
    }
}

/// Create, Get the whole song: an extension joined with all it continues.
/// It is free, so nothing is asked.
pub(super) fn whole_song(hwnd: HWND, app: &mut App) {
    let Some(i) = remix_source(hwnd, app) else {
        return;
    };
    let name = song_names(&app.songs).swap_remove(i);
    let id = app.songs[i].id.clone();
    send(app, Command::WholeSong { id, name });
}

/// Song, About the music: tempo, key, sections and what Suno hears.
pub(super) fn about_music(hwnd: HWND, app: &mut App) {
    let Some(i) = remix_source(hwnd, app) else {
        return;
    };
    let name = song_names(&app.songs).swap_remove(i);
    let id = app.songs[i].id.clone();
    send(app, Command::Analysis { id, name });
}

/// Song, Ask Suno about this song: a question, answered by Suno's music
/// agent, which listens to the song.
pub(super) fn ask_about(hwnd: HWND, app: &mut App) {
    let Some(i) = remix_source(hwnd, app) else {
        return;
    };
    let name = song_names(&app.songs).swap_remove(i);
    let id = app.songs[i].id.clone();
    let asked = question(hwnd, &name);
    focus(hwnd, IDC_LIST);
    match asked {
        Some(question) => send(app, Command::Ask { id, name, question }),
        None => say(hwnd, "Nothing asked."),
    }
}

/// The question for Ask Suno about this song, from a box over `owner`.
pub(super) fn question(owner: HWND, name: &str) -> Option<String> {
    fn check(q: &str) -> Option<String> {
        match q.trim().chars().count() {
            0 => Some(
                "Type a question first, such as: what instruments are playing? Then press Enter."
                    .into(),
            ),
            n if n > 2000 => Some(format!(
                "Suno takes a question of up to 2000 letters, and this has {n}. Shorten it, then press Enter."
            )),
            _ => None,
        }
    }
    crate::namebox::ask(
        owner,
        &format!("Ask Suno about {name} - BlisStudio"),
        "&Question, such as: what instruments are playing, or how does the chorus build?",
        "",
        check,
    )
    .map(|q| q.trim().to_string())
}

/// Create, Get stems: the chosen song split into its parts, each a song.
pub(super) fn stems(hwnd: HWND, app: &mut App) {
    let Some(i) = remix_source(hwnd, app) else {
        return;
    };
    let name = song_names(&app.songs).swap_remove(i);
    let id = app.songs[i].id.clone();
    let credits = app.usage.as_ref().map(|u| u.credits);
    let asked =
        crate::extras::ask_stems(hwnd, &name, app.last_twelve, app.last_stem_fetch, credits);
    focus(hwnd, IDC_LIST);
    match asked {
        Some((twelve, fetch)) => {
            app.last_twelve = twelve;
            app.last_stem_fetch = fetch;
            let folder = app.cfg.download_folder.clone();
            send(
                app,
                Command::Stems {
                    id,
                    name,
                    twelve,
                    fetch,
                    folder,
                },
            );
        }
        None => say(hwnd, "Nothing made."),
    }
}

/// Song, Download the stems into a folder: the stems BlisStudio made of the
/// chosen song, together in a folder, for a music program.
pub(super) fn stem_files(hwnd: HWND, app: &mut App) {
    let Some(song) = chosen(hwnd, app).cloned() else {
        return no_song(hwnd, app);
    };
    if needs_sign_in(hwnd, app) {
        return;
    }
    let Some(set) = crate::stems::of(&song.id) else {
        let title = suno::title_of(&song);
        return refused(
            hwnd,
            app,
            &format!(
                "BlisStudio has not made stems of {title}. Create, Get stems makes them. Stems made on suno.com are in My songs, as songs."
            ),
        );
    };
    let wav = app.last_stem_fetch.unwrap_or(true);
    let asked = crate::extras::ask_stem_files(hwnd, &set.name, set.stems.len(), wav);
    focus(hwnd, IDC_LIST);
    match asked {
        Some(wav) => {
            app.last_stem_fetch = Some(wav);
            let folder = app.cfg.download_folder.clone();
            send(
                app,
                Command::StemFiles {
                    set,
                    wav,
                    folder,
                    spend: crate::worker::StemSpend::Nothing,
                },
            );
        }
        None => say(hwnd, "Nothing downloaded."),
    }
}

/// Song, Save as a MIDI file: Suno transcribes the song's notes, for 10 song
/// credits, once; the file goes to the download folder.
pub(super) fn midi(hwnd: HWND, app: &mut App) {
    let Some(i) = remix_source(hwnd, app) else {
        return;
    };
    let name = song_names(&app.songs).swap_remove(i);
    let id = app.songs[i].id.clone();
    let text = format!(
        "Save {name} as a MIDI file, its notes for music software? Suno transcribes it for 10 song credits, or for nothing if it was transcribed before. Suno does this only on its Premier plan, and says so on others."
    );
    let go = message::ask(hwnd, &text, "&Transcribe", "&Not now", false);
    focus(hwnd, IDC_LIST);
    if !go {
        return say(hwnd, "Nothing transcribed.");
    }
    let folder = std::path::PathBuf::from(&app.cfg.download_folder);
    send(app, Command::Midi { id, name, folder });
}

/// Create, New song from a MIDI file: a .mid file chosen, an optional
/// description, then Suno writes a song that plays it.
pub(super) fn from_midi(hwnd: HWND, app: &mut App) {
    if needs_sign_in(hwnd, app) {
        return;
    }
    let chosen = pick_file(
        hwnd,
        "New song from a MIDI file - BlisStudio",
        "&Choose",
        ("MIDI files", "*.mid;*.midi"),
    );
    focus(hwnd, IDC_LIST);
    let Some(path) = chosen else {
        return say(hwnd, "Nothing made.");
    };
    let label = "&Describe the song, such as a synthwave track that plays my melody, or leave it blank for Suno to decide. Suno makes two songs, from your song credits:";
    let Some(description) = crate::namebox::ask(
        hwnd,
        "New song from a MIDI file - BlisStudio",
        label,
        "",
        |_| None,
    ) else {
        focus(hwnd, IDC_LIST);
        return say(hwnd, "Nothing made.");
    };
    focus(hwnd, IDC_LIST);
    send(app, Command::FromMidi { path, description });
}

/// Create, Sound effect: two short sounds from a description.
pub(super) fn effect(hwnd: HWND, app: &mut App) {
    if needs_sign_in(hwnd, app) {
        return;
    }
    let credits = app.usage.as_ref().map(|u| u.credits);
    let asked = crate::extras::ask_effect(hwnd, app.last_effect.clone(), credits);
    focus(hwnd, IDC_LIST);
    match asked {
        Some(e) => {
            app.last_effect = crate::extras::Effect {
                description: String::new(),
                title: String::new(),
                ..e.clone()
            };
            let draft = crate::drafts::ticket(crate::extras::EFFECT_DRAFT);
            send(
                app,
                Command::Effect {
                    effect: Box::new(e),
                    draft,
                },
            );
        }
        None => {
            if crate::drafts::cleared() {
                app.last_effect = Default::default();
            }
            closed_unsent(hwnd, "Nothing made.", crate::extras::EFFECT_DRAFT);
        }
    }
}

/// Create, Speech: spoken words, in a voice.
pub(super) fn speech(hwnd: HWND, app: &mut App) {
    if needs_sign_in(hwnd, app) {
        return;
    }
    let credits = app.usage.as_ref().map(|u| u.credits);
    let mut start = app.last_speech.carried();
    if start.workspace.is_none()
        && let View::Workspace(id, name) = &app.view
    {
        start.workspace = Some(Group {
            id: id.clone(),
            name: name.clone(),
            ..Group::default()
        });
    }
    let asked = crate::extras::ask_speech(
        hwnd,
        start,
        &app.voices,
        &app.workspaces,
        home(app),
        credits,
    );
    focus(hwnd, IDC_LIST);
    match asked {
        Some(s) => {
            app.last_speech = s.clone();
            let draft = crate::drafts::ticket(crate::extras::SPEECH_DRAFT);
            send(
                app,
                Command::Speech {
                    speech: Box::new(s),
                    draft,
                },
            );
        }
        None => {
            if crate::drafts::cleared() {
                app.last_speech = Default::default();
            } else if crate::drafts::emptied() {
                app.last_speech.style.clear();
                app.last_speech.avoid.clear();
            }
            closed_unsent(hwnd, "Nothing made.", crate::extras::SPEECH_DRAFT);
        }
    }
}

/// Create, Upload your own audio: a file chosen, then sent to Suno, where it
/// becomes a song like any other, to cover, extend or mash up.
pub(super) fn upload(hwnd: HWND, app: &mut App) {
    if needs_sign_in(hwnd, app) {
        return;
    }
    let chosen = pick_audio(hwnd);
    focus(hwnd, IDC_LIST);
    let Some(path) = chosen else {
        return say(hwnd, "Nothing sent.");
    };
    let title = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "your audio".into());
    send(app, Command::Upload { path, title });
}

/// Windows' own Open window, for an audio file: its path, or None if
/// cancelled.
pub(super) fn pick_audio(owner: HWND) -> Option<std::path::PathBuf> {
    pick_file(
        owner,
        "Upload your own audio - BlisStudio",
        "&Upload",
        (
            "Audio files",
            "*.mp3;*.wav;*.m4a;*.aac;*.flac;*.ogg;*.opus;*.webm;*.wma;*.aif;*.aiff",
        ),
    )
}

/// Windows' own Open window, titled `title`, with `button` for Open and
/// `kind` (a name and its patterns) as the first type: the path chosen, or
/// None if cancelled.
pub(super) fn pick_file(
    owner: HWND,
    title: &str,
    button: &str,
    kind: (&str, &str),
) -> Option<std::path::PathBuf> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
    };
    let names = [wide(kind.0), wide(kind.1), wide("All files"), wide("*.*")];
    let types = [
        COMDLG_FILTERSPEC {
            pszName: PCWSTR(names[0].as_ptr()),
            pszSpec: PCWSTR(names[1].as_ptr()),
        },
        COMDLG_FILTERSPEC {
            pszName: PCWSTR(names[2].as_ptr()),
            pszSpec: PCWSTR(names[3].as_ptr()),
        },
    ];
    unsafe {
        let d: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetFileTypes(&types).ok()?;
        d.SetTitle(&HSTRING::from(title)).ok()?;
        d.SetOkButtonLabel(&HSTRING::from(button)).ok()?;
        let options = d.GetOptions().ok()?;
        d.SetOptions(options | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)
            .ok()?;
        d.Show(Some(owner)).ok()?;
        let item = d.GetResult().ok()?;
        let p = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        path.map(std::path::PathBuf::from)
    }
}

/// The songs that can be heard.
pub(super) fn ready_of(songs: &[Song]) -> Vec<Song> {
    songs
        .iter()
        .filter(|s| matches!(s.status.as_str(), "streaming" | "complete"))
        .cloned()
        .collect()
}

/// What is said of new songs: which are ready, and any that failed, or why
/// none could be made.
pub(super) fn made_words(songs: &[Song], what: &str) -> (Sound, String) {
    let ready = ready_of(songs);
    // Suno's reason, such as "Prompt likely malformed" for speech whose
    // words Suno was to write (log entry 16).
    let why = songs
        .iter()
        .map(|s| s.error.trim())
        .find(|e| !e.is_empty())
        .map(|e| {
            if e.contains("not found") {
                " Suno dropped them. A song from a MIDI file is dropped when its notes match a known work, which Suno checks for; nothing is charged for that.".to_string()
            } else {
                format!(" Suno said: {e}. Try again with other words.")
            }
        });
    if ready.is_empty() {
        let why = why.unwrap_or_else(|| {
            " Suno may be taking too long: Refresh, with F5, shows them if they come later.".into()
        });
        return (Sound::Refused, format!("Suno could not make {what}.{why}"));
    }
    let names = song_names(&ready);
    let list = match names.as_slice() {
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        // Twelve stems make 24 songs: their names would take a minute to hear.
        more if more.len() > 4 => format!("{what}, {} in all, from {}", more.len(), more[0]),
        more => more.join(", "),
    };
    let failed = songs.iter().filter(|s| s.status == "error").count();
    let failed = match failed {
        0 => String::new(),
        n => format!(" {n} of the {} could not be made.", songs.len()),
    };
    (Sound::SongReady, format!("Ready: {list}.{failed}"))
}

/// New songs have been made: an earcon, what is ready, the list brought up
/// to date, and, with Play new songs when ready, the first played. `told`:
/// their arrival was said already, while another window was open.
pub(super) fn created(hwnd: HWND, app: &mut App, songs: Vec<Song>, what: &str, told: bool) {
    let ready = ready_of(&songs);
    let (sound, said) = made_words(&songs, what);
    if ready.is_empty() {
        if !told {
            play(app, sound);
            say(hwnd, &said);
        }
        return;
    }
    if !told {
        play(app, sound);
    }
    // A line already in the list, put there while the song was being made,
    // now says it is ready (milestone 5 test).
    let mut changed = false;
    for s in &ready {
        if let Some(old) = app.songs.iter_mut().find(|o| o.id == s.id) {
            *old = s.clone();
            changed = true;
        }
    }
    if changed {
        fill_list(hwnd, app, false);
    }
    let can_play = playable(app, &ready[0]);
    let how = if listen::is_open() {
        "They are at the top of My songs."
    } else if can_play && app.cfg.play_new_songs {
        "Playing the first."
    } else if can_play {
        "They are at the top of My songs."
    } else {
        "They are at the top of My songs, where Enter opens them on suno.com, or Options, Stream songs using internal browser, plays them here."
    };
    if !told {
        say(hwnd, &format!("{said} {how}"));
    }
    // My songs, left for another list, holds them too when gone back to.
    left_changed(app, |v| *v == View::Mine);
    // Put at the top of My songs at once: Suno's own list may not hold
    // them yet, so fetching it afresh showed nothing new (milestone 4 test).
    if app.view == View::Mine {
        let fresh: Vec<Song> = ready
            .iter()
            .filter(|s| !app.songs.iter().any(|o| o.id == s.id))
            .cloned()
            .collect();
        if !fresh.is_empty() {
            app.songs.splice(0..0, fresh);
            fill_list(hwnd, app, false);
        }
    }
    send(app, Command::Groups);
    if can_play && app.cfg.play_new_songs {
        app.play_new = ready;
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_PLAY_NEW, WPARAM(0), LPARAM(0));
        }
    }
}
