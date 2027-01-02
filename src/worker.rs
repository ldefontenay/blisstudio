//! The worker thread: network work, off the interface thread.
//!
//! From NoteFetch's `worker.rs` (same author, MIT), much smaller. The window
//! sends [`Command`]s over a channel. The worker runs each as a task on its
//! own tokio runtime and puts [`UiEvent`]s in a queue, then posts
//! [`WM_APP_EVENTS`] to the window as a signal that events are waiting. The
//! window drains the queue on its own thread, which is the only thread that
//! touches windows.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::io::AsyncWriteExt;
use tokio::sync::{Mutex as AsyncMutex, mpsc};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::cancel::Cancel;
use crate::error::Error;
use crate::mcp::Client;
use crate::sound::Sound;
use crate::suno::{self, Group, Link, Me, Song, Usage, View};

/// Posted to the window when events are waiting in the queue.
pub const WM_APP_EVENTS: u32 = WM_APP + 10;

/// The most pages of songs one list fetches: 2,000 songs.
const MOST_PAGES: usize = 40;

/// How long a link to play is used again. Suno's last an hour; one that has
/// failed is asked for afresh anyway.
const LINK_KEPT: Duration = Duration::from_secs(40 * 60);

/// Where a link to play is sent: the link, or why there is none, in words.
pub type LinkReply = std::sync::mpsc::Sender<Result<String, String>>;

// A song is a few hundred bytes, and commands are few: not worth a box.
#[allow(clippy::large_enum_variant)]
/// A change to playlists or workspaces, for one song. None spends a credit.
#[derive(Clone)]
pub enum Change {
    AddToPlaylist(Group),
    /// A new private playlist, by this name, with the song in it.
    NewPlaylist(String),
    RemoveFromPlaylist(Group),
    MoveToWorkspace(Group),
    /// A new workspace, by this name, with the song moved into it.
    NewWorkspace(String),
    OutOfWorkspace(Group),
    /// Publish the song, or make it private: true for public.
    Visibility(bool),
}

pub enum Command {
    /// Looks on GitHub for a newer BlisStudio; `asked`: the user chose to.
    /// `betas`: test versions count too.
    Newer {
        asked: bool,
        betas: bool,
    },
    /// Installs a newer BlisStudio in place of this one.
    Install {
        release: crate::newer::Release,
    },
    /// Connect with the saved sign-in, then fetch the account, the user's
    /// songs, their playlists and workspaces, and which songs can be played.
    Start,
    /// Sign in through the browser, then as Start.
    /// `list` numbers the list of songs it fetches afterwards.
    SignIn {
        list: u64,
    },
    SignOut,
    /// The plan and credits. `asked` when the user chose it, so it is heard.
    Account {
        asked: bool,
    },
    /// The page on suno.com where more credits are bought.
    MoreCredits,
    /// The songs in a view. `list` is the window's count of lists asked for,
    /// so pages of a list no longer wanted are left alone.
    Show {
        view: View,
        list: u64,
        asked: bool,
    },
    /// The playlists and workspaces, for the Show tree.
    Groups,
    /// A link to play the song, without spending anything: one fetched in
    /// the last 40 minutes, or, with `fresh`, a new one, as the last failed.
    Link {
        id: String,
        fresh: bool,
        reply: LinkReply,
    },
    /// Fetch a link to play the song, and keep it, so that Enter plays at
    /// once. Nothing is said, whatever happens.
    Prefetch {
        id: String,
    },
    /// Download the songs into `folder`, one after another. Without `spend`,
    /// those that need a download credit are left, and the window asks about
    /// them all at once.
    Download {
        /// Each with what the list calls it, such as "Bubu-Bubu v2": the
        /// file's name.
        songs: Vec<(Song, String)>,
        folder: PathBuf,
        spend: bool,
    },
    /// The song in full, for the Song details window.
    Details {
        id: String,
    },
    /// A song, fetched to make again with changes.
    Reuse {
        id: String,
    },
    /// A song, fetched to edit its text.
    EditSong {
        id: String,
    },
    /// The user's voices and custom models, fetched again.
    Voices,
    /// suno.com's page for making a voice of the user's own.
    VoicePage,
    /// The user's voices, for the Your voices window.
    VoiceList,
    /// The song's text changed: only what is given.
    SaveSong {
        id: String,
        changes: crate::songedit::Changes,
    },
    /// Make two new songs, spending song credits: the user pressed Create.
    Create {
        request: Box<crate::create::Request>,
        /// Its draft (drafts::ticket), no longer needed once it is made.
        draft: String,
    },
    /// A cover, extension, mashup or edit of a song, spending song credits:
    /// the user pressed Create in the Remix window.
    Remix {
        remix: Box<crate::remix::Remix>,
        draft: String,
    },
    /// An extension joined with all it continues, into one song: free.
    WholeSong {
        id: String,
        name: String,
    },
    /// The song split into stems, spending 10 or 50 song credits.
    Stems {
        id: String,
        name: String,
        twelve: bool,
        /// Then downloaded into `folder`: as WAV (true) or MP3.
        fetch: Option<bool>,
        folder: PathBuf,
    },
    /// The stems downloaded into a folder of their own in `folder`. Each
    /// may need a download credit: spent only with `spend`.
    StemFiles {
        set: crate::stems::Set,
        wav: bool,
        folder: PathBuf,
        spend: StemSpend,
    },
    /// The song transcribed to a MIDI file, saved in `folder`: 10 song
    /// credits, once.
    Midi {
        id: String,
        name: String,
        folder: PathBuf,
    },
    /// A new song that plays the MIDI file at `path`, described in
    /// `description` or not at all.
    FromMidi {
        path: PathBuf,
        description: String,
    },
    /// The song's lyrics with their times, for the Play window. Free.
    Lines {
        id: String,
    },
    /// Tempo, key, sections and what the song sounds like. Free.
    Analysis {
        id: String,
        name: String,
    },
    /// A question about the song, for Suno's music agent. Free.
    Ask {
        id: String,
        name: String,
        question: String,
    },
    /// Two sound effects, 1 song credit each.
    Effect {
        effect: Box<crate::extras::Effect>,
        draft: String,
    },
    /// Two takes of speech, 5 song credits each.
    Speech {
        speech: Box<crate::extras::Speech>,
        draft: String,
    },
    /// The user's own audio file, sent to Suno to become a song there.
    Upload {
        path: std::path::PathBuf,
        title: String,
    },
    /// A change to playlists or workspaces. With `leaves`, the song leaves
    /// list `list` if it works.
    Change {
        change: Change,
        id: String,
        title: String,
        list: u64,
        leaves: bool,
        /// With a new playlist or workspace: the other songs chosen, by ID
        /// and title, put in it after the first.
        also: Vec<(String, String)>,
    },
    Like {
        id: String,
        title: String,
        on: bool,
    },
}

pub enum UiEvent {
    /// What GitHub said of a newer BlisStudio.
    Newer {
        asked: bool,
        answer: std::result::Result<Option<crate::newer::Release>, String>,
    },
    /// A newer BlisStudio is in place, to be started; or why not.
    Installed {
        tag: String,
        done: std::result::Result<PathBuf, String>,
    },
    /// For the Status box and the screen reader, with a sound if one fits.
    Say(String, Option<Sound>),
    /// For the Status box alone.
    Note(String),
    /// Sign-in has finished, one way or another, so Escape has nothing to cancel.
    SignInEnded,
    /// Suno's sign-in page, to show. It holds the client ID: never logged.
    SignInPage(String),
    /// Who is signed in, and the list their songs come in: the one given
    /// with SignIn, or 0 at start.
    SignedIn(Me, u64),
    /// Suno has taken what was sent with this draft (drafts.rs).
    Used(String),
    SignedOut,
    /// The sign-in is missing or no longer works, so the window offers to
    /// sign in. True if there was one and it has expired.
    SignInNeeded(bool),
    Usage(Usage),
    /// A page of a list. `first` starts it afresh.
    Songs {
        list: u64,
        songs: Vec<Song>,
        first: bool,
    },
    /// The whole list has arrived: how many songs, and whether there were
    /// more than BlisStudio fetches.
    ListDone {
        list: u64,
        count: usize,
        asked: bool,
        more: bool,
        failed: bool,
    },
    Groups {
        playlists: Vec<Group>,
        workspaces: Vec<Group>,
    },
    /// The user's suno.com voices, for Speech, Create and Remix.
    Voices(Vec<Group>),
    /// The user's custom models, for Create and Remix.
    CustomModels(Vec<Group>),
    /// The address of suno.com's page for making a voice.
    VoicePage(String),
    /// The user's voices, for the Your voices window.
    VoiceList(Vec<crate::voices::Voice>),
    /// A song's timed lyrics, or none, with Suno's status, such as
    /// "unavailable".
    Lines {
        id: String,
        lines: Vec<suno::Line>,
        status: String,
    },
    /// Long text to read through, with what to say as it comes.
    Report {
        said: String,
        heading: String,
        text: String,
    },
    /// The songs downloaded once, which can be played in BlisStudio.
    Downloaded(HashSet<String>),
    /// `need` of the stems need a download credit each; the user has
    /// `credits`. The download, to send again with `spend` if they agree.
    StemsNeedCredit {
        set: crate::stems::Set,
        wav: bool,
        folder: PathBuf,
        need: usize,
        credits: i64,
    },
    /// These songs, of the `of` asked for, need a download credit each; the
    /// user has this many.
    NeedsCredit {
        songs: Vec<(Song, String)>,
        of: usize,
        credits: i64,
    },
    /// New songs, as far as they have got: each can be heard, or failed,
    /// or is still being made after Suno was waited for as long as is
    /// sensible. `what` is the few words said when they were asked for.
    Created {
        songs: Vec<Song>,
        what: String,
    },
    /// The song has left list `list`: out of its playlist or workspace.
    /// A song is now public, or private.
    Published {
        id: String,
        public: bool,
    },
    Removed {
        list: u64,
        id: String,
    },
    /// The song was downloaded and can be played from now on.
    Saved {
        id: String,
    },
    Details(Song),
    /// A song to make again with changes, as Suno has it.
    Reuse(Song),
    /// A song to edit the text of, as Suno has it.
    EditSong(Song),
    /// A song's text is changed.
    Edited {
        id: String,
        title: Option<String>,
        lyrics: Option<String>,
    },
    Liked {
        id: String,
        on: bool,
    },
    Browse(String),
}

#[derive(Clone)]
struct Sink {
    queue: Arc<Mutex<VecDeque<UiEvent>>>,
    /// The window, as a number: a window handle cannot cross threads, but the
    /// number can, and posting to it is safe from any thread.
    hwnd: isize,
}

impl Sink {
    fn send(&self, event: UiEvent) {
        if let Ok(mut q) = self.queue.lock() {
            q.push_back(event);
        }
        // SAFETY: PostMessageW may be called from any thread; a window that
        // has gone away makes it fail harmlessly.
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.hwnd as *mut _)),
                WM_APP_EVENTS,
                WPARAM(0),
                LPARAM(0),
            );
        }
    }

    /// List `list` is not coming, for a reason already said.
    fn no_list(&self, list: u64) {
        self.send(UiEvent::ListDone {
            list,
            count: 0,
            asked: false,
            more: false,
            failed: true,
        });
    }

    fn say(&self, text: impl Into<String>, sound: Option<Sound>) {
        self.send(UiEvent::Say(text.into(), sound));
    }

    /// Say an error, with the Refused sound, and offer to sign in if that is
    /// what it needs. Something going wrong is heard even when BlisStudio was
    /// doing it by itself.
    fn error(&self, e: Error) {
        let needed = match e {
            Error::NotSignedIn => Some(false),
            Error::SignInExpired => Some(true),
            _ => None,
        };
        self.say(e.to_string(), Some(Sound::Refused));
        if let Some(expired) = needed {
            self.send(UiEvent::SignInNeeded(expired));
        }
    }
}

#[derive(Clone)]
pub struct Worker {
    tx: mpsc::UnboundedSender<(Command, Cancel)>,
}

impl Worker {
    /// Start the worker for the window `hwnd`, delivering events into `queue`.
    pub fn start(hwnd: HWND, queue: Arc<Mutex<VecDeque<UiEvent>>>) -> Worker {
        let (tx, rx) = mpsc::unbounded_channel();
        let sink = Sink {
            queue,
            hwnd: hwnd.0 as isize,
        };
        std::thread::spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
            {
                Ok(r) => r,
                Err(_) => {
                    sink.say(
                        "BlisStudio could not start its background worker, so it cannot reach Suno. Close BlisStudio and open it again.",
                        Some(Sound::Refused),
                    );
                    return;
                }
            };
            runtime.block_on(run(rx, sink));
        });
        Worker { tx }
    }

    pub fn send(&self, command: Command, cancel: Cancel) {
        let _ = self.tx.send((command, cancel));
    }
}

/// The connection to Suno, made once and kept until sign-out, and the links
/// to play fetched lately, by song.
#[derive(Default)]
struct Shared {
    client: AsyncMutex<Option<Arc<Client>>>,
    links: Mutex<HashMap<String, (String, Instant)>>,
}

impl Shared {
    /// Another account may come next: none of this one's links stay.
    fn forget_links(&self) {
        if let Ok(mut links) = self.links.lock() {
            links.clear();
        }
    }

    fn kept_link(&self, id: &str) -> Option<String> {
        let links = self.links.lock().ok()?;
        links
            .get(id)
            .filter(|(_, when)| when.elapsed() < LINK_KEPT)
            .map(|(url, _)| url.clone())
    }

    /// A link to play `id`: kept, unless `fresh`, or fetched now and kept.
    async fn link(&self, id: &str, fresh: bool) -> Result<String, String> {
        if !fresh && let Some(url) = self.kept_link(id) {
            return Ok(url);
        }
        let c = client_quietly(self).await.map_err(|e| e.to_string())?;
        match suno::link(&c, id, false).await {
            Ok(Link::Ready(url)) => {
                if let Ok(mut links) = self.links.lock() {
                    links.retain(|_, (_, when)| when.elapsed() < LINK_KEPT);
                    links.insert(id.to_string(), (url.clone(), Instant::now()));
                }
                Ok(url)
            }
            Ok(Link::NeedsCredit(_)) => Err(
                "it has not been downloaded yet, so for now it can only be played on suno.com. Downloading it once, with Ctrl+D, lets BlisStudio play it from then on."
                    .to_string(),
            ),
            Err(e) => Err(e.to_string()),
        }
    }
}

async fn run(mut rx: mpsc::UnboundedReceiver<(Command, Cancel)>, sink: Sink) {
    let shared = Arc::new(Shared::default());
    // Downloads, and changes to songs and playlists, go one after another,
    // in the order asked for: songs would otherwise go into a playlist in
    // any order, and Suno refuses many at once (log entry 27, item 13).
    let lane = || {
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(one_by_one(rx, shared.clone(), sink.clone()));
        tx
    };
    let (downloads, changes) = (lane(), lane());
    while let Some((command, cancel)) = rx.recv().await {
        let under_way = UnderWay::new(&command);
        match command {
            Command::Download { .. } | Command::StemFiles { .. } => {
                let _ = downloads.send((command, cancel, under_way));
            }
            Command::Change { .. } | Command::Like { .. } => {
                let _ = changes.send((command, cancel, under_way));
            }
            _ => {
                let work = task(shared.clone(), command, cancel, sink.clone());
                tokio::spawn(async move {
                    work.await;
                    drop(under_way);
                });
            }
        }
    }
}

type Queued = (Command, Cancel, Option<UnderWay>);

/// Does what comes one at a time. The playlists and workspaces are fetched
/// again once the changes waiting are all made, not after each.
async fn one_by_one(mut rx: mpsc::UnboundedReceiver<Queued>, shared: Arc<Shared>, sink: Sink) {
    let mut changed = false;
    while let Some((command, cancel, under_way)) = rx.recv().await {
        changed |= matches!(
            &command,
            Command::Change { change, .. } if !matches!(change, Change::Visibility(_))
        );
        task(shared.clone(), command, cancel, sink.clone()).await;
        drop(under_way);
        if changed && rx.is_empty() {
            changed = false;
            if let Ok(c) = client_quietly(&shared).await {
                groups(&c, &sink).await;
            }
        }
    }
}

/// One thing under way: what closing BlisStudio would cut short, in a word
/// or two, if it would; what it is, in full; and since when.
struct Doing {
    number: u64,
    cut: Option<&'static str>,
    words: String,
    since: std::time::Instant,
}

static UNDER_WAY: Mutex<Vec<Doing>> = Mutex::new(Vec::new());

/// Counts something as under way until it is dropped.
struct UnderWay(u64);

impl UnderWay {
    /// None for what is over in a moment, such as fetching a list. What
    /// Suno goes on with by itself, such as making a song, is not cut short
    /// by closing.
    fn new(command: &Command) -> Option<UnderWay> {
        let songs = |n: usize, one: &str| {
            if n == 1 {
                one.to_string()
            } else {
                format!("{n} songs")
            }
        };
        let (cut, words) = match command {
            Command::Download { songs: all, .. } => (
                Some("a download"),
                format!(
                    "Downloading {}",
                    songs(all.len(), all.first().map_or("a song", |s| &s.1))
                ),
            ),
            Command::StemFiles { .. } => (Some("a download"), "Downloading stems".into()),
            Command::Midi { name, .. } => {
                (Some("a download"), format!("Writing {name} as a MIDI file"))
            }
            Command::Upload { title, .. } => (Some("an upload"), format!("Uploading {title}")),
            Command::FromMidi { .. } => {
                (Some("an upload"), "Making a song from a MIDI file".into())
            }
            Command::Change { title, .. } => (
                Some("a change to your songs"),
                format!("Changing where {title} is kept"),
            ),
            Command::Like { title, .. } => {
                (Some("a change to your songs"), format!("Liking {title}"))
            }
            Command::SaveSong { .. } => (
                Some("a change to your songs"),
                "Saving a song's text".into(),
            ),
            Command::Create { request, .. } => (None, format!("Making {}", request.summary())),
            Command::Remix { remix, .. } => (None, format!("Making {}", remix.summary())),
            Command::Effect { effect, .. } => (None, format!("Making {}", effect.summary())),
            Command::Speech { speech, .. } => (None, format!("Making {}", speech.summary())),
            Command::WholeSong { name, .. } => (None, format!("Joining the whole of {name}")),
            Command::Stems { name, .. } => (None, format!("Getting the stems of {name}")),
            Command::Analysis { name, .. } => (None, format!("Analysing {name}")),
            Command::Ask { name, .. } => (None, format!("Asking Suno about {name}")),
            _ => return None,
        };
        UnderWay::begin(cut, words)
    }

    fn begin(cut: Option<&'static str>, words: String) -> Option<UnderWay> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        UNDER_WAY.lock().ok()?.push(Doing {
            number,
            cut,
            words,
            since: std::time::Instant::now(),
        });
        Some(UnderWay(number))
    }
}

impl Drop for UnderWay {
    fn drop(&mut self) {
        if let Ok(mut all) = UNDER_WAY.lock() {
            all.retain(|d| d.number != self.0);
        }
    }
}

/// What closing BlisStudio now would cut short, each kind once.
pub fn under_way() -> Vec<&'static str> {
    let mut all: Vec<&'static str> = UNDER_WAY
        .lock()
        .map(|w| w.iter().filter_map(|d| d.cut).collect())
        .unwrap_or_default();
    all.sort_unstable();
    all.dedup();
    all
}

/// Everything under way, in words, oldest first, such as "Making Night, for
/// 2 minutes so far" (log entry 27, item 31).
pub fn doing() -> Vec<String> {
    UNDER_WAY
        .lock()
        .map(|w| {
            w.iter()
                .map(|d| format!("{}{}", d.words, so_far(d.since.elapsed().as_secs())))
                .collect()
        })
        .unwrap_or_default()
}

/// ", for 2 minutes so far"; nothing for less than half a minute.
fn so_far(secs: u64) -> String {
    match secs {
        0..30 => String::new(),
        30..90 => ", for a minute so far".into(),
        _ => format!(", for {} minutes so far", (secs + 30) / 60),
    }
}

async fn task(shared: Arc<Shared>, command: Command, cancel: Cancel, sink: Sink) {
    match command {
        Command::SignIn { list } => return sign_in(&shared, cancel, &sink, list).await,
        Command::SignOut => return sign_out(&shared, &sink).await,
        // A link answers through its own channel, which the Play window
        // waits on, and never offers to sign in from behind that window.
        Command::Link { id, fresh, reply } => {
            let _ = reply.send(shared.link(&id, fresh).await);
            return;
        }
        Command::Prefetch { id } => {
            let _ = shared.link(&id, false).await;
            return;
        }
        Command::Newer { asked, betas } => {
            let answer = crate::newer::latest(betas)
                .await
                .map(|r| r.filter(|r| crate::newer::is_newer(&r.tag, env!("CARGO_PKG_VERSION"))));
            sink.send(UiEvent::Newer { asked, answer });
            return;
        }
        Command::Install { release } => {
            let tag = release.tag.clone();
            let done = crate::newer::install(&release).await;
            sink.send(UiEvent::Installed { tag, done });
            return;
        }
        _ => {}
    }
    let Some(client) = client(&shared, &sink).await else {
        // The window waits for the list: it must hear that none comes.
        match command {
            Command::Start => sink.no_list(0),
            Command::Show { list, .. } => sink.no_list(list),
            _ => {}
        }
        return;
    };
    match command {
        Command::Start => everything(&client, &sink, false, 0).await,
        Command::Account { asked } => match suno::usage(&client).await {
            Ok(u) => {
                if asked {
                    sink.say(u.summary(), None);
                }
                sink.send(UiEvent::Usage(u));
            }
            Err(e) => sink.error(e),
        },
        Command::Show { view, list, asked } => show(&client, &sink, &view, list, asked).await,
        Command::Groups => groups(&client, &sink).await,
        Command::MoreCredits => match suno::upgrade_url(&client).await {
            Ok(url) => sink.send(UiEvent::Browse(url)),
            Err(e) => sink.error(e),
        },
        Command::Download {
            songs,
            folder,
            spend,
        } => downloads(&client, &sink, songs, &folder, spend).await,
        Command::Reuse { id } => match suno::song(&client, &id).await {
            Ok(s) => sink.send(UiEvent::Reuse(s)),
            Err(e) => sink.error(e),
        },
        Command::Voices => voices(&client, &sink).await,
        Command::VoiceList => match suno::voice_list(&client).await {
            Ok(v) => sink.send(UiEvent::VoiceList(v)),
            Err(e) => sink.error(e),
        },
        Command::VoicePage => match suno::voice_page(&client).await {
            Ok(url) if url.starts_with("https://") => sink.send(UiEvent::VoicePage(url)),
            Ok(_) => sink.send(UiEvent::VoicePage("https://suno.com/create/voice".into())),
            Err(e) => sink.error(e),
        },
        Command::EditSong { id } => match suno::song(&client, &id).await {
            Ok(s) => sink.send(UiEvent::EditSong(s)),
            Err(e) => sink.error(e),
        },
        Command::SaveSong { id, changes } => {
            let c = &changes;
            match suno::edit(
                &client,
                &id,
                c.title.as_deref(),
                c.lyrics.as_deref(),
                c.caption.as_deref(),
            )
            .await
            {
                Ok(()) => sink.send(UiEvent::Edited {
                    id,
                    title: changes.title,
                    lyrics: changes.lyrics,
                }),
                Err(e) => sink.error(e),
            }
        }
        Command::Details { id } => match suno::song(&client, &id).await {
            Ok(s) => sink.send(UiEvent::Details(s)),
            Err(e) => sink.error(e),
        },
        Command::Create { request, draft } => create(&client, &sink, &request, &draft).await,
        Command::Remix { remix, draft } => make_remix(&client, &sink, &remix, &draft).await,
        Command::WholeSong { id, name } => {
            make(
                &client,
                &sink,
                "audio-full-song",
                serde_json::json!({ "id": id }),
                format!("Joining {name} with the songs it continues, into one song. It costs nothing. You will hear when it is ready."),
                format!("the whole of {name}"),
                None,
            )
            .await
        }
        Command::Upload { path, title } => upload(&client, &sink, &path, &title).await,
        Command::Stems {
            id,
            name,
            twelve,
            fetch,
            folder,
        } => stems(&client, &sink, &id, &name, twelve, fetch, folder).await,
        Command::StemFiles {
            set,
            wav,
            folder,
            spend,
        } => stem_files(&client, &sink, set, wav, folder, spend).await,
        Command::Midi { id, name, folder } => midi(&client, &sink, &id, &name, &folder).await,
        Command::FromMidi { path, description } => {
            from_midi(&client, &sink, &path, &description).await
        }
        Command::Lines { id } => lines(&client, &sink, &id).await,
        Command::Analysis { id, name } => analysis(&client, &sink, &id, &name).await,
        Command::Ask { id, name, question } => ask(&client, &sink, &id, &name, &question).await,
        Command::Effect { effect, draft } => {
            let what = effect.summary();
            make(
                &client,
                &sink,
                "sounds-create",
                effect.args(),
                format!("Making {what}. You will hear when they are ready."),
                what,
                Some(&draft),
            )
            .await
        }
        Command::Speech { speech, draft } => {
            let what = speech.summary();
            make(
                &client,
                &sink,
                "speech-create",
                speech.args(),
                format!("Making {what}. You will hear when they are ready."),
                what,
                Some(&draft),
            )
            .await
        }
        Command::Change {
            change,
            id,
            title,
            list,
            leaves,
            also,
        } => {
            let published = match change {
                Change::Visibility(p) => Some(p),
                _ => None,
            };
            match change_one(&client, change, &id, &title, &also).await {
                Ok((said, worked)) => {
                    if worked && leaves {
                        for (other, _) in &also {
                            sink.send(UiEvent::Removed {
                                list,
                                id: other.clone(),
                            });
                        }
                    }
                    if worked && let Some(public) = published {
                        sink.send(UiEvent::Published {
                            id: id.clone(),
                            public,
                        });
                    }
                    if worked && leaves {
                        sink.send(UiEvent::Removed { list, id });
                    }
                    let s = if worked { Sound::Done } else { Sound::Refused };
                    sink.say(said, Some(s));
                }
                Err(e) => sink.error(e),
            }
        }
        Command::Like { id, title, on } => match suno::like(&client, &id, on).await {
            Ok(()) => {
                sink.send(UiEvent::Liked { id, on });
                let said = if on {
                    format!("Liked {title}.")
                } else {
                    format!("No longer liking {title}.")
                };
                sink.say(said, Some(Sound::Done));
            }
            Err(e) => sink.error(e),
        },
        Command::SignIn { .. }
        | Command::SignOut
        | Command::Link { .. }
        | Command::Prefetch { .. }
        | Command::Newer { .. }
        | Command::Install { .. } => {}
    }
}

/// The connection, made now if there is none yet.
async fn client_quietly(shared: &Shared) -> Result<Arc<Client>, Error> {
    let mut slot = shared.client.lock().await;
    if let Some(c) = &*slot {
        return Ok(c.clone());
    }
    let c = Arc::new(connect().await?);
    *slot = Some(c.clone());
    Ok(c)
}

/// The connection, made now if there is none yet. `None` after saying why not.
async fn client(shared: &Shared, sink: &Sink) -> Option<Arc<Client>> {
    match client_quietly(shared).await {
        Ok(c) => Some(c),
        Err(e) => {
            sink.error(e);
            None
        }
    }
}

async fn connect() -> Result<Client, Error> {
    let tokens = crate::auth::load()?.ok_or(Error::NotSignedIn)?;
    Client::connect(crate::http_client()?, tokens).await
}

/// Who is signed in and the credits, the user's songs, their playlists and
/// workspaces, and which songs can be played: all that is wanted at start,
/// asked for together, as one after another took several seconds (log entry
/// 27, item 36). Only who is signed in comes first: if Suno will not say, it
/// is said once, and the songs need it to tell the user's own from others'.
async fn everything(client: &Client, sink: &Sink, asked: bool, list: u64) {
    let first = suno::songs(client, &View::Mine, None);
    let (me, first) = tokio::join!(suno::me(client), first);
    match me {
        Ok(me) => sink.send(UiEvent::SignedIn(me, list)),
        Err(e) => {
            sink.error(e);
            return sink.no_list(list);
        }
    }
    let credits = async {
        match suno::usage(client).await {
            Ok(u) => {
                if asked {
                    sink.send(UiEvent::Note(u.summary()));
                }
                sink.send(UiEvent::Usage(u));
            }
            Err(e) => sink.error(e),
        }
    };
    tokio::join!(
        show_from(client, sink, &View::Mine, list, false, Some(first)),
        credits,
        downloaded(client, sink),
        groups(client, sink),
    );
}

/// Every page of the songs in `view`, each shown as it arrives.
async fn show(client: &Client, sink: &Sink, view: &View, list: u64, asked: bool) {
    show_from(client, sink, view, list, asked, None).await
}

/// `show`, with the first page already asked for, if given.
async fn show_from(
    client: &Client,
    sink: &Sink,
    view: &View,
    list: u64,
    asked: bool,
    mut first: Option<Result<suno::Page, Error>>,
) {
    let mut cursor: Option<String> = None;
    let mut count = 0;
    let mut failed = false;
    for page in 0..MOST_PAGES {
        let got = match first.take() {
            Some(got) => got,
            None => suno::songs(client, view, cursor.as_deref()).await,
        };
        match got {
            Ok(p) => {
                count += p.songs.len();
                cursor = p.next_cursor;
                sink.send(UiEvent::Songs {
                    list,
                    songs: p.songs,
                    first: page == 0,
                });
                if cursor.is_none() {
                    break;
                }
            }
            Err(e) => {
                failed = true;
                sink.error(e);
                break;
            }
        }
    }
    sink.send(UiEvent::ListDone {
        list,
        count,
        asked,
        more: cursor.is_some(),
        failed,
    });
}

/// How often Suno is waited for, about 50 seconds each: ten minutes.
const MOST_WAITS: usize = 12;

/// Makes two songs, says it has begun, then waits until they can be heard.
async fn create(client: &Client, sink: &Sink, request: &crate::create::Request, draft: &str) {
    let what = request.summary();
    make(
        client,
        sink,
        "audio-create",
        request.args(),
        format!("Creating two songs: {what}. You will hear when they are ready."),
        what,
        Some(draft),
    )
    .await
}

/// A remix: the song's own lyrics or length fetched first if needed, then
/// made as any new song is.
async fn make_remix(client: &Client, sink: &Sink, r: &crate::remix::Remix, draft: &str) {
    let mut lyrics = String::new();
    let mut end = r.source.duration;
    if r.needs_lyrics() || r.needs_length() {
        match suno::song(client, &r.source.id).await {
            Ok(s) => {
                lyrics = s.lyrics;
                if end <= 0.0 {
                    end = s.duration;
                }
            }
            Err(e) => return sink.error(e),
        }
    }
    // A mashup sings the first song's lyrics, then the second's.
    if r.needs_lyrics()
        && let Some(other) = &r.other
    {
        match suno::song(client, &other.id).await {
            Ok(s) if !s.lyrics.trim().is_empty() => {
                lyrics = if lyrics.trim().is_empty() {
                    s.lyrics
                } else {
                    format!("{}\n\n{}", lyrics.trim(), s.lyrics.trim())
                };
            }
            Ok(_) => {}
            Err(e) => return sink.error(e),
        }
    }
    let name = &r.source.name;
    if r.kind == crate::remix::Kind::Extend && r.at.is_none() && end <= 0.0 {
        return sink.say(
            format!("Suno did not say how long {name} is, so it cannot be extended from its end. Choose Extend again, and type the time to continue from, such as 2:30."),
            Some(Sound::Refused),
        );
    }
    let what = r.summary();
    make(
        client,
        sink,
        r.kind.tool(),
        r.args(&lyrics, end),
        format!("Making {what}. You will hear when it is ready."),
        what,
        Some(draft),
    )
    .await
}

/// Starts `tool` making songs, says `begun`, then waits until they can be
/// heard; `what` is said when they are ready. `draft`: what was typed for
/// it, no longer needed once the songs are made.
async fn make(
    client: &Client,
    sink: &Sink,
    tool: &str,
    args: serde_json::Value,
    begun: String,
    what: String,
    draft: Option<&str>,
) {
    sink.say(begun, Some(Sound::Done));
    // What is there before, to tell what is new should the answer be lost,
    // and the credits, to know afterwards what it cost.
    let measure = crate::costs::Measure::begin();
    let max = args["max_mode"] == true;
    let (before, had) = tokio::join!(newest(client), suno::usage(client));
    let ids = match suno::create(client, tool, args).await {
        Ok(ids) => ids,
        Err(Error::Unsure) => match look_for_new(client, sink, before).await {
            Some(ids) => ids,
            None => return,
        },
        // Suno's own words were "Audio is not an extension" (milestone 5
        // test): said plainly, with what to do instead.
        Err(e) if tool == "audio-full-song" && e.to_string().contains("not an extension") => {
            return sink.say(
                "That song is not an extension, so there is nothing to join. Get the whole song works on a song that Extend made: choose one of those, then try again.",
                Some(Sound::Refused),
            );
        }
        Err(e) => return sink.error(e),
    };
    // The credits are fewer now.
    if let Ok(u) = suno::usage(client).await {
        sink.send(UiEvent::Usage(u));
    }
    let kind = if max {
        format!("{tool}+max")
    } else {
        tool.to_string()
    };
    let cost = had.ok().map(|u| (&measure, kind.as_str(), u.credits));
    wait_for(client, sink, &ids, what, draft, cost).await;
}

/// The newest songs in the library, by ID; None if Suno would not say.
async fn newest(client: &Client) -> Option<HashSet<String>> {
    let page = suno::songs(client, &View::Mine, None).await.ok()?;
    Some(page.songs.into_iter().map(|s| s.id).collect())
}

/// The connection was lost before Suno said whether it is making songs: the
/// library is looked in, for up to a minute, for songs that were not there
/// `before`. Says what it found; the new songs, if any.
async fn look_for_new(
    client: &Client,
    sink: &Sink,
    before: Option<HashSet<String>>,
) -> Option<Vec<String>> {
    let Some(before) = before else {
        sink.error(Error::Unsure);
        return None;
    };
    sink.say(
        "The connection was lost before Suno answered. Looking in your library to see whether it is making it.",
        None,
    );
    let mut looked = false;
    for _ in 0..4 {
        tokio::time::sleep(Duration::from_secs(15)).await;
        let Some(now) = newest(client).await else {
            continue;
        };
        looked = true;
        let new: Vec<String> = now.difference(&before).cloned().collect();
        if !new.is_empty() {
            sink.say(
                "Suno did get it, and is making it. You will hear when it is ready.",
                Some(Sound::Done),
            );
            return Some(new);
        }
    }
    if looked {
        sink.say(
            "Nothing new has appeared in your library, so Suno most likely did not get it. It was not sent again, so that nothing is paid for twice. Ctrl+I says your credits; if they are as before, try again.",
            Some(Sound::Refused),
        );
    } else {
        sink.error(Error::Unsure);
    }
    None
}

/// How many times in a row Suno may fail to answer while it is waited for,
/// before giving up: what it is making goes on meanwhile.
const MOST_MISSES: u32 = 6;

/// Whether waiting may go on after this error: a lost connection may come
/// back, but a sign-in that has expired will not.
fn may_pass(e: &Error) -> bool {
    matches!(
        e,
        Error::Network(_) | Error::Suno(_) | Error::Unreadable | Error::Unsure
    )
}

/// Waits until the songs are finished or have failed, then says so. The
/// `draft` is used up, unless Suno made none of them: then its words stay,
/// to be changed and sent again.
async fn wait_for(
    client: &Client,
    sink: &Sink,
    ids: &[String],
    what: String,
    draft: Option<&str>,
    // What began it, and the credits before, to learn what it cost.
    cost: Option<(&crate::costs::Measure, &str, i64)>,
) {
    let used = || {
        if let Some(d) = draft {
            sink.send(UiEvent::Used(d.to_string()));
        }
    };
    let mut songs = Vec::new();
    let mut misses = 0;
    for _ in 0..MOST_WAITS {
        match suno::wait(client, ids).await {
            Ok(s) => {
                misses = 0;
                let done = !s.is_empty() && s.iter().all(suno::settled);
                songs = s;
                if done {
                    break;
                }
            }
            Err(e) => {
                misses += 1;
                if !may_pass(&e) || misses >= MOST_MISSES {
                    used();
                    sink.error(e);
                    return sink.say(
                        format!("BlisStudio stopped waiting for {what}. Suno goes on making it, and F5 shows it in My songs once it is done."),
                        None,
                    );
                }
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
        }
    }
    // Suno takes the credits once the songs are made, so they are asked for
    // again now (milestone 4 test: the credits shown lagged behind).
    if let Ok(u) = suno::usage(client).await {
        // Learnt only from songs that were all made: Suno may give back
        // what a failed one took.
        if let Some((measure, tool, had)) = cost
            && !songs.is_empty()
            && songs
                .iter()
                .all(|s| suno::settled(s) && s.status != "error")
        {
            measure.end(tool, had, u.credits);
        }
        sink.send(UiEvent::Usage(u));
    }
    if songs.iter().any(|s| s.status != "error") {
        used();
    }
    sink.send(UiEvent::Created { songs, what });
}

/// Upload audio: a session from Suno, the file sent to its storage in one
/// PUT, then Suno told it has arrived, as audio-upload-create describes. The
/// upload link is a credential: it is never said or logged, and reqwest's
/// errors are turned into words without it (error.rs).
async fn upload(client: &Client, sink: &Sink, path: &std::path::Path, title: &str) {
    let bytes = match tokio::fs::read(path).await {
        Ok(b) => b,
        Err(e) => return sink.error(crate::error::disk("read", path, &e)),
    };
    if bytes.is_empty() {
        return sink.say(
            format!("{title} is empty, so there is nothing to send. Choose another file."),
            Some(Sound::Refused),
        );
    }
    sink.say(
        format!(
            "Sending {title} to Suno, {}. You will hear when it is ready.",
            megabytes(bytes.len())
        ),
        Some(Sound::Done),
    );
    let session = match client
        .call_tool("audio-upload-create", serde_json::json!({ "title": title }))
        .await
    {
        Ok(v) => v,
        Err(e) => return sink.error(e),
    };
    let id = suno::text(&session["id"]);
    let Some(url) = session["upload_url"].as_str().filter(|u| !u.is_empty()) else {
        return sink.error(Error::Unreadable);
    };
    if id.is_empty() {
        return sink.error(Error::Unreadable);
    }
    let http = match crate::upload_client(bytes.len()) {
        Ok(h) => h,
        Err(e) => return sink.error(e),
    };
    match http.put(url).body(bytes).send().await {
        Ok(r) if r.status().is_success() => {}
        Ok(r) => {
            return sink.say(
                format!(
                    "Suno's storage did not take {title} (it answered {}). Try again; if it fails again, the file may be of a kind Suno does not take.",
                    r.status().as_u16()
                ),
                Some(Sound::Refused),
            );
        }
        Err(e) => return sink.error(e.into()),
    }
    let done = match client
        .call_tool("audio-upload-complete", serde_json::json!({ "id": id }))
        .await
    {
        Ok(v) => v,
        Err(e) => return sink.error(e),
    };
    // The answer is the song the upload became; failing that, the song the
    // session said it would become.
    let mut ids = suno::clip_ids(&done);
    if ids.is_empty() {
        ids = upload_clip(&session).into_iter().collect();
    }
    if ids.is_empty() {
        return sink.error(Error::Unreadable);
    }
    sink.say(
        format!("Suno has {title}, and is reading it. You will hear when it is ready."),
        None,
    );
    wait_for(
        client,
        sink,
        &ids,
        format!("your upload {title}"),
        None,
        None,
    )
    .await;
}

/// Get stems: the split started, then asked after every 5 seconds until it
/// is no longer pending (a 30-second song took under a minute, log entry
/// 16), then the stems shown as new songs.
async fn stems(
    client: &Client,
    sink: &Sink,
    id: &str,
    name: &str,
    twelve: bool,
    fetch: Option<bool>,
    folder: PathBuf,
) {
    let (mode, parts, cost) = if twelve {
        ("twelve", "twelve parts", 50)
    } else {
        ("two", "vocals and instrumental", 10)
    };
    sink.say(
        format!("Separating {name} into {parts}, for {cost} song credits. You will hear when the stems are ready."),
        Some(Sound::Done),
    );
    let group = match client
        .call_tool(
            "audio-stems-create",
            serde_json::json!({ "id": id, "mode": mode }),
        )
        .await
    {
        Ok(v) => v,
        Err(e) => return sink.error(e),
    };
    let group_id = suno::text(&group["id"]);
    if group_id.is_empty() {
        return sink.error(Error::Unreadable);
    }
    let mut last = group;
    let mut misses = 0;
    for _ in 0..180 {
        if suno::text(&last["status"]) != "pending" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        match client
            .call_tool(
                "audio-stems-retrieve",
                serde_json::json!({ "id": id, "group_id": group_id }),
            )
            .await
        {
            Ok(v) => {
                misses = 0;
                last = v;
            }
            Err(e) => {
                misses += 1;
                if !may_pass(&e) || misses >= MOST_MISSES {
                    return sink.error(e);
                }
            }
        }
    }
    let ids = stem_ids(&last);
    if ids.is_empty() {
        return sink.say(
            format!("Suno could not separate {name} into stems. Nothing is charged for a take that fails."),
            Some(Sound::Refused),
        );
    }
    if let Ok(u) = suno::usage(client).await {
        sink.send(UiEvent::Usage(u));
    }
    // Remembered, so they stay out of My songs and can be downloaded
    // together (log entry 17, Q1).
    let set = crate::stems::from_group(id, name, &last);
    crate::stems::record(&set);
    if let Err(e) = suno::wait(client, &ids).await {
        return sink.error(e);
    }
    let parts = crate::stems::parts_words(&set);
    match fetch {
        None => sink.say(
            format!("Ready: the stems of {name}: {parts}. Song, Download the stems into a folder, saves them."),
            Some(Sound::Finished),
        ),
        Some(wav) => {
            sink.say(
                format!("Ready: the stems of {name}: {parts}."),
                Some(Sound::Finished),
            );
            stem_files(client, sink, set, wav, folder, StemSpend::Nothing).await;
        }
    }
}

/// The stems of a song, downloaded into "<name> stems" in `folder`. Any
/// that needs a download credit is asked about first, for them all.
/// What the user agreed to spend download credits on, to get a song's
/// stems (log entry 20, Q3: "I'd rather be asked").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemSpend {
    /// Nothing: only stems that are free.
    Nothing,
    /// One credit, on the song itself, which makes all its stems free (log
    /// entry 19: proven). The song is saved like any download.
    Song,
    /// A credit for each stem that needs one.
    Stems,
}

async fn stem_files(
    client: &Client,
    sink: &Sink,
    set: crate::stems::Set,
    wav: bool,
    folder: PathBuf,
    spend: StemSpend,
) {
    let ext = if wav { "wav" } else { "mp3" };
    // Said first, as it is slow (test-milestone-10, step 12: "a message
    // saying that it may take a minute could be helpful").
    sink.send(UiEvent::Note(format!(
        "Downloading the {} stems of {}. This may take a minute or two, as suno.com sends them a few at a time. You will hear when they are done.",
        set.stems.len(),
        set.name
    )));
    if spend == StemSpend::Song {
        let url = match suno::link(client, &set.parent, true).await {
            Ok(Link::Ready(url)) => url,
            Ok(Link::NeedsCredit(credits)) => {
                return sink.say(
                    format!(
                        "Suno would not let {} be downloaded. You have {credits} download credits left.",
                        set.name
                    ),
                    Some(Sound::Refused),
                );
            }
            Err(e) => return sink.error(e),
        };
        sink.send(UiEvent::Note(format!("Downloading {}.", set.name)));
        let file = file_name_with(&set.name, "x");
        match save(&url, &folder, file.trim_end_matches(".x")).await {
            Ok(path) => {
                crate::copies::record(&set.parent, &path);
                sink.send(UiEvent::Saved {
                    id: set.parent.clone(),
                });
            }
            Err(e) => return sink.error(e),
        }
        tokio::time::sleep(STEM_PACE).await;
    }
    let mut links = Vec::new();
    let mut need = 0;
    let mut credits = 0;
    for (i, stem) in set.stems.iter().enumerate() {
        if i > 0 {
            tokio::time::sleep(STEM_PACE).await;
        }
        match paced_link(client, &stem.id, spend == StemSpend::Stems, ext).await {
            Ok(Link::Ready(url)) => links.push((stem.clone(), url)),
            Ok(Link::NeedsCredit(c)) => {
                need += 1;
                credits = c;
            }
            Err(e) => return sink.error(e),
        }
    }
    if need > 0 {
        if spend == StemSpend::Song {
            return sink.say(
                format!(
                    "{} is downloaded, but Suno still wants a download credit for {need} of its stems, so nothing more was spent. You have {credits} download credits left.",
                    set.name
                ),
                Some(Sound::Refused),
            );
        }
        if spend == StemSpend::Stems {
            return sink.say(
                format!(
                    "Suno would not let the stems of {} be downloaded. You have {credits} download credits left.",
                    set.name
                ),
                Some(Sound::Refused),
            );
        }
        return sink.send(UiEvent::StemsNeedCredit {
            set,
            wav,
            folder,
            need,
            credits,
        });
    }
    let dir_name = file_name_with(&format!("{} stems", set.name), "x");
    let dir = folder.join(dir_name.trim_end_matches(".x"));
    let kind = if wav { "WAV" } else { "MP3" };
    sink.send(UiEvent::Note(format!(
        "Downloading the {} stems of {}, as {kind} files.",
        links.len(),
        set.name
    )));
    let takes = set.stems.iter().any(|s| s.take > 1);
    for (i, (stem, url)) in links.iter().enumerate() {
        if i > 0 {
            tokio::time::sleep(STEM_PACE).await;
        }
        let title = crate::stems::file_title(&set.name, stem, takes);
        match save_as(url, &dir, &title, ext).await {
            Ok(path) => crate::copies::record(&stem.id, &path),
            Err(e) => {
                let saved = if i == 0 {
                    String::new()
                } else {
                    format!(
                        " {i} of the {} stems were saved first, in the folder {}.",
                        links.len(),
                        dir.display()
                    )
                };
                return sink.say(
                    format!("{e}{saved} Song, Download the stems into a folder, tries again."),
                    Some(Sound::Refused),
                );
            }
        }
    }
    sink.say(
        format!(
            "Saved the {} stems of {}, as {kind} files, in the folder {}.",
            links.len(),
            set.name,
            dir.display()
        ),
        Some(Sound::Finished),
    );
}

/// The pause between one stem's download link and the next: Suno refuses
/// several at once (milestone 8 test: "Woah, too many downloads at once.
/// Take a beat and try again.").
const STEM_PACE: std::time::Duration = std::time::Duration::from_millis(2500);

/// A download link, asked again after a pause, longer each time, while Suno
/// says there are too many downloads at once: up to about a minute and a
/// half in all.
async fn paced_link(
    client: &Client,
    id: &str,
    spend: bool,
    ext: &str,
) -> crate::error::Result<Link> {
    let mut wait = 4;
    loop {
        match suno::link_as(client, id, spend, ext).await {
            Err(crate::error::Error::Suno(why)) if too_many(&why) && wait <= 32 => {
                tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
                wait *= 2;
            }
            other => return other,
        }
    }
}

/// Suno's words for "slow down".
fn too_many(why: &str) -> bool {
    let w = why.to_lowercase();
    w.contains("too many") || w.contains("take a beat") || w.contains("rate limit")
}

/// The finished stems of a stem group, by their song IDs.
fn stem_ids(group: &serde_json::Value) -> Vec<String> {
    group["stems"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| suno::text(&s["status"]) == "complete")
        .map(|s| suno::text(&s["audio_id"]))
        .filter(|t| !t.is_empty())
        .collect()
}

/// Save as a MIDI file: asked again every 3 seconds while Suno transcribes,
/// then the file saved under a temporary name and renamed when whole. The
/// link is a credential: never said or logged.
async fn midi(client: &Client, sink: &Sink, id: &str, name: &str, folder: &Path) {
    sink.say(
        format!("Transcribing {name} into a MIDI file. You will hear when it is saved."),
        Some(Sound::Done),
    );
    let mut answer = serde_json::Value::Null;
    for i in 0..100 {
        if i > 0 {
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        }
        answer = match client
            .call_tool("audio-midi", serde_json::json!({ "id": id }))
            .await
        {
            Ok(v) => v,
            Err(e) => return sink.error(e),
        };
        if suno::text(&answer["status"]) != "processing" {
            break;
        }
    }
    let status = suno::text(&answer["status"]);
    let url = match answer["url"].as_str() {
        Some(u) if status == "ok" && !u.is_empty() => u.to_string(),
        _ if status == "processing" => {
            return sink.say(
                format!("Suno is still transcribing {name}. Choose Save as a MIDI file again in a few minutes; it is not charged twice."),
                Some(Sound::Refused),
            );
        }
        _ => {
            return sink.say(
                format!("Suno could not transcribe {name} into MIDI, and charged nothing for it."),
                Some(Sound::Refused),
            );
        }
    };
    if let Ok(u) = suno::usage(client).await {
        sink.send(UiEvent::Usage(u));
    }
    let path = match save_as(&url, folder, name, "mid").await {
        Ok(p) => p,
        Err(e) => return sink.error(e),
    };
    let file = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    sink.say(
        format!(
            "Saved the MIDI of {name}, as {file} in {}. {}",
            folder.display(),
            instruments(&answer)
        ),
        Some(Sound::Finished),
    );
}

/// A song from a MIDI file: midi-upload-create, the file posted as a form
/// to its `upload_url` (every `upload_fields` entry first, the file last),
/// midi-upload-complete, then audio-create with the upload. The upload's
/// link and fields are credentials: never said or logged.
async fn from_midi(client: &Client, sink: &Sink, path: &Path, description: &str) {
    let name = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "your MIDI file".into());
    let bytes = match tokio::fs::read(path).await {
        Ok(b) => b,
        Err(e) => return sink.error(crate::error::disk("read", path, &e)),
    };
    if bytes.len() > 256 * 1024 || !bytes.starts_with(b"MThd") {
        return sink.say(
            format!("{name} is not a MIDI file Suno can take: it must be a .mid file of up to 256 kilobytes. Choose another."),
            Some(Sound::Refused),
        );
    }
    sink.say(
        format!("Sending {name} to Suno. You will hear when the song is ready."),
        Some(Sound::Done),
    );
    let session = match client
        .call_tool("midi-upload-create", serde_json::json!({}))
        .await
    {
        Ok(v) => v,
        Err(e) => return sink.error(e),
    };
    let upload = suno::text(&session["midi_upload_id"]);
    let Some(url) = session["upload_url"].as_str().filter(|u| !u.is_empty()) else {
        return sink.error(Error::Unreadable);
    };
    if upload.is_empty() {
        return sink.error(Error::Unreadable);
    }
    let mut form = reqwest::multipart::Form::new();
    if let Some(fields) = session["upload_fields"].as_object() {
        for (k, v) in fields {
            let v = v
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| v.to_string());
            form = form.text(k.clone(), v);
        }
    }
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "score.mid".into());
    let part = match reqwest::multipart::Part::bytes(bytes)
        .file_name(file_name)
        .mime_str("audio/midi")
    {
        Ok(p) => p,
        Err(e) => return sink.error(e.into()),
    };
    form = form.part("file", part);
    let http = match crate::http_client() {
        Ok(h) => h,
        Err(e) => return sink.error(e),
    };
    match http.post(url).multipart(form).send().await {
        Ok(r) if r.status().is_success() => {}
        Ok(r) => {
            return sink.say(
                format!(
                    "Suno's storage did not take {name} (it answered {}). Try again.",
                    r.status().as_u16()
                ),
                Some(Sound::Refused),
            );
        }
        Err(e) => return sink.error(e.into()),
    }
    if let Err(e) = client
        .call_tool("midi-upload-complete", serde_json::json!({ "id": upload }))
        .await
    {
        return sink.error(e);
    }
    let mut args = serde_json::json!({ "midi_upload_id": upload, "title": name });
    if !description.trim().is_empty() {
        args["description"] = serde_json::json!(description.trim());
    }
    make(
        client,
        sink,
        "audio-create",
        args,
        format!("Suno has {name}. Making a song that plays it: Suno checks the notes first, so it takes longer than most."),
        format!("the song from {name}"),
        None,
    )
    .await
}

/// A song's timed lyrics. Suno times a song's lyrics on first asking,
/// which may take ten minutes, so it is asked again every 15 seconds for
/// as long.
async fn lines(client: &Client, sink: &Sink, id: &str) {
    let mut v = serde_json::Value::Null;
    for i in 0..41 {
        if i > 0 {
            tokio::time::sleep(std::time::Duration::from_secs(15)).await;
            // Skipped, or the Play window closed: asked again if the song
            // is played again (log entry 27, item 37).
            if !crate::listen::playing_now(id) {
                v = serde_json::json!({ "status": "processing" });
                break;
            }
        }
        v = match client
            .call_tool("audio-lyrics-alignment", serde_json::json!({ "id": id }))
            .await
        {
            Ok(v) => v,
            // Not worth a message: the Play window says there are no lines.
            Err(_) => serde_json::json!({ "status": "unavailable" }),
        };
        if suno::text(&v["status"]) != "processing" {
            break;
        }
    }
    sink.send(UiEvent::Lines {
        id: id.to_string(),
        lines: suno::parse_lines(&v),
        status: suno::text(&v["status"]),
    });
}

/// Song, About the music: asked every 5 seconds while Suno analyses it,
/// for up to three minutes, then shown.
async fn analysis(client: &Client, sink: &Sink, id: &str, name: &str) {
    sink.say(
        format!("Asking Suno about the music of {name}."),
        Some(Sound::Done),
    );
    let mut v = serde_json::Value::Null;
    for i in 0..37 {
        if i > 0 {
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        }
        v = match client
            .call_tool("audio-analysis", serde_json::json!({ "id": id }))
            .await
        {
            Ok(v) => v,
            Err(e) => return sink.error(e),
        };
        if suno::text(&v["status"]) != "processing" {
            break;
        }
    }
    sink.send(UiEvent::Report {
        said: format!("The music of {name}."),
        heading: "&About the music:".into(),
        text: suno::analysis_text(name, &v),
    });
}

/// Song, Ask Suno about this song: the question asked, then its answer
/// waited for, up to about four minutes.
async fn ask(client: &Client, sink: &Sink, id: &str, name: &str, question: &str) {
    sink.say(format!("Asking Suno about {name}."), Some(Sound::Done));
    let asked = match client
        .call_tool(
            "audio-listen",
            serde_json::json!({ "id": id, "question": question }),
        )
        .await
    {
        Ok(v) => v,
        Err(e) => return sink.error(e),
    };
    let listen = suno::text(&asked["id"]);
    if listen.is_empty() {
        return sink.error(Error::Unreadable);
    }
    for _ in 0..5 {
        let v = match client
            .call_tool("audio-listen-wait", serde_json::json!({ "id": listen }))
            .await
        {
            Ok(v) => v,
            Err(e) => return sink.error(e),
        };
        match suno::text(&v["status"]).as_str() {
            "complete" => {
                return sink.send(UiEvent::Report {
                    said: format!("Suno answered about {name}."),
                    heading: "Suno's &answer:".into(),
                    text: format!(
                        "You asked about {name}: {question}\r\n\r\n{}",
                        suno::text(&v["answer"]).replace('\n', "\r\n")
                    ),
                });
            }
            "error" => {
                let why = suno::text(&v["error"]);
                return sink.say(
                    format!("Suno could not answer about {name}: {why}"),
                    Some(Sound::Refused),
                );
            }
            _ => {}
        }
    }
    sink.say(
        format!("Suno has not answered about {name} yet. Ask again later."),
        Some(Sound::Refused),
    );
}

/// The tracks of a MIDI transcription in words, such as "Its tracks: piano,
/// 320 notes; bass, 96 notes."
fn instruments(answer: &serde_json::Value) -> String {
    let parts: Vec<String> = answer["instruments"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| {
            let name = ["name", "instrument", "program_name"]
                .iter()
                .map(|k| suno::text(&t[*k]))
                .find(|n| !n.is_empty())
                .unwrap_or_else(|| suno::text(t));
            let notes = ["notes", "note_count", "num_notes"]
                .iter()
                .find_map(|k| t[*k].as_i64());
            match notes {
                Some(n) => format!("{name}, {n} notes"),
                None => name,
            }
        })
        .filter(|p| !p.is_empty())
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!("Its tracks: {}.", parts.join("; "))
    }
}

/// The song an upload session will become, under whichever name it has.
fn upload_clip(session: &serde_json::Value) -> Option<String> {
    ["clip_id", "audio_id"]
        .iter()
        .map(|k| suno::text(&session[k]))
        .chain([suno::text(&session["clip"]["id"])])
        .find(|t| !t.is_empty())
}

#[cfg(test)]
mod upload_tests {
    use super::*;

    #[test]
    fn stems_and_midi_words() {
        // As Suno answered on 3 December 2026 (log entry 16).
        let g = serde_json::json!({ "id": "stemgrp_1", "status": "partial", "stems": [
            { "name": "vocals", "audio_id": "a1", "take": 1, "status": "complete" },
            { "name": "instrumental", "audio_id": "a2", "take": 1, "status": "error" },
        ]});
        assert_eq!(stem_ids(&g), vec!["a1".to_string()]);
        let m = serde_json::json!({ "status": "ok", "instruments": [
            { "name": "piano", "notes": 320 }, { "name": "bass" }
        ]});
        assert_eq!(instruments(&m), "Its tracks: piano, 320 notes; bass.");
        assert_eq!(instruments(&serde_json::json!({})), "");
        assert_eq!(file_name_with("Night: v2", "mid"), "Night v2.mid");
    }

    #[test]
    fn upload_words() {
        assert_eq!(megabytes(4_404_019), "4.2 megabytes");
        assert_eq!(megabytes(1000), "under 0.1 megabytes");
        let s = serde_json::json!({ "id": "sess", "clip_id": "c1" });
        assert_eq!(upload_clip(&s).as_deref(), Some("c1"));
        let s = serde_json::json!({ "id": "sess", "clip": { "id": "c2" } });
        assert_eq!(upload_clip(&s).as_deref(), Some("c2"));
        assert_eq!(upload_clip(&serde_json::json!({ "id": "sess" })), None);
    }
}

/// A file's size in words, such as "4.2 megabytes".
fn megabytes(bytes: usize) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb < 0.1 {
        "under 0.1 megabytes".into()
    } else {
        format!("{mb:.1} megabytes")
    }
}

/// Makes the change: what to say, and whether it worked.
async fn change_one(
    client: &Client,
    change: Change,
    id: &str,
    title: &str,
    also: &[(String, String)],
) -> Result<(String, bool), Error> {
    Ok(match change {
        Change::AddToPlaylist(g) => match suno::add_to_playlist(client, &g.id, id).await? {
            None => (format!("Added {title} to playlist {}.", g.name), true),
            Some(why) => (
                format!("Suno did not add {title} to playlist {}: {why}.", g.name),
                false,
            ),
        },
        Change::NewPlaylist(name) => {
            let playlist = suno::make_group(client, true, &name).await?;
            match suno::add_to_playlist(client, &playlist, id).await? {
                None if !also.is_empty() => {
                    let mut missed = Vec::new();
                    for (other, other_title) in also {
                        if suno::add_to_playlist(client, &playlist, other)
                            .await?
                            .is_some()
                        {
                            missed.push(other_title.clone());
                        }
                    }
                    let n = also.len() + 1 - missed.len();
                    if missed.is_empty() {
                        (
                            format!("Made the private playlist {name}, with {n} songs in it."),
                            true,
                        )
                    } else {
                        (
                            format!(
                                "Made the private playlist {name}, with {n} songs in it. Suno did not add {}.",
                                missed.join(", ")
                            ),
                            true,
                        )
                    }
                }
                None => (
                    format!("Made the private playlist {name}, with {title} in it."),
                    true,
                ),
                Some(why) => (
                    format!(
                        "Made the private playlist {name}, but Suno did not add {title} to it: {why}."
                    ),
                    false,
                ),
            }
        }
        Change::RemoveFromPlaylist(g) => {
            suno::remove_from_playlist(client, &g.id, id).await?;
            (
                format!(
                    "Removed {title} from playlist {}. Add to playlist puts it back, at the end.",
                    g.name
                ),
                true,
            )
        }
        Change::MoveToWorkspace(g) => match suno::file_in_workspace(client, &g.id, id, true).await?
        {
            None => (format!("Moved {title} to workspace {}.", g.name), true),
            Some(why) => (format!("Suno left {title} where it was: {why}."), false),
        },
        Change::NewWorkspace(name) => {
            let workspace = suno::make_group(client, false, &name).await?;
            match suno::file_in_workspace(client, &workspace, id, true).await? {
                None if !also.is_empty() => {
                    let mut missed = Vec::new();
                    for (other, other_title) in also {
                        if suno::file_in_workspace(client, &workspace, other, true)
                            .await?
                            .is_some()
                        {
                            missed.push(other_title.clone());
                        }
                    }
                    let n = also.len() + 1 - missed.len();
                    if missed.is_empty() {
                        (
                            format!("Made the workspace {name}, and moved {n} songs into it."),
                            true,
                        )
                    } else {
                        (
                            format!(
                                "Made the workspace {name}, and moved {n} songs into it. Suno left {} where they were.",
                                missed.join(", ")
                            ),
                            true,
                        )
                    }
                }
                None => (
                    format!("Made the workspace {name}, and moved {title} into it."),
                    true,
                ),
                Some(why) => (
                    format!(
                        "Made the workspace {name}, but Suno left {title} where it was: {why}."
                    ),
                    false,
                ),
            }
        }
        Change::OutOfWorkspace(g) => match suno::file_in_workspace(client, &g.id, id, false).await?
        {
            None => (format!("Took {title} out of workspace {}.", g.name), true),
            Some(why) => (format!("Suno left {title} where it was: {why}."), false),
        },
        Change::Visibility(public) => {
            let (now, pending) = suno::set_visibility(client, id, public).await?;
            if public && pending {
                (
                    format!("{title} will be public as soon as Suno has finished making it."),
                    true,
                )
            } else if public && now != "private" {
                (
                    format!(
                        "{title} is now public: anyone can find it on your profile and in search."
                    ),
                    true,
                )
            } else if !public && now != "public" {
                (format!("{title} is now private."), true)
            } else {
                (format!("Suno left {title} {now}."), false)
            }
        }
    })
}

async fn groups(client: &Client, sink: &Sink) {
    let playlists = suno::groups(client, true).await;
    let workspaces = suno::groups(client, false).await;
    match (playlists, workspaces) {
        (Ok(playlists), Ok(workspaces)) => sink.send(UiEvent::Groups {
            playlists,
            workspaces,
        }),
        (Err(e), _) | (_, Err(e)) => sink.error(e),
    }
    voices(client, sink).await;
}

/// The user's voices and custom models. Not every plan has them; without
/// them, the windows offer Suno's own.
async fn voices(client: &Client, sink: &Sink) {
    if let Ok(v) = suno::voices(client).await {
        sink.send(UiEvent::Voices(v));
    }
    if let Ok(m) = suno::custom_models(client).await {
        sink.send(UiEvent::CustomModels(m));
    }
}

/// Which songs have been downloaded once, and so can be played here.
async fn downloaded(client: &Client, sink: &Sink) {
    let mut ids = HashSet::new();
    let mut cursor: Option<String> = None;
    for _ in 0..MOST_PAGES {
        match suno::songs(client, &View::Downloaded, cursor.as_deref()).await {
            Ok(p) => {
                ids.extend(p.songs.into_iter().map(|s| s.id));
                cursor = p.next_cursor;
                if cursor.is_none() {
                    break;
                }
            }
            Err(e) => return sink.error(e),
        }
    }
    sink.send(UiEvent::Downloaded(ids));
}

/// Downloads `songs` one after another, each to its own name in `folder`,
/// then asks the window about any that need a download credit.
async fn downloads(
    client: &Client,
    sink: &Sink,
    songs: Vec<(Song, String)>,
    folder: &Path,
    spend: bool,
) {
    let of = songs.len();
    let mut need = Vec::new();
    let mut credits = 0;
    let mut done = 0;
    for (i, (song, name)) in songs.into_iter().enumerate() {
        let title = crate::suno::title_of(&song);
        let url = match suno::link(client, &song.id, spend).await {
            Ok(Link::Ready(url)) => url,
            Ok(Link::NeedsCredit(left)) if spend => {
                // Asked to spend, and still refused: say so rather than ask again.
                sink.say(
                    format!("Suno would not let {title} be downloaded. You have {left} download credits left."),
                    Some(Sound::Refused),
                );
                continue;
            }
            Ok(Link::NeedsCredit(left)) => {
                credits = left;
                need.push((song, name));
                continue;
            }
            Err(e) => {
                let stop = matches!(e, Error::NotSignedIn | Error::SignInExpired);
                sink.error(e);
                if stop {
                    return;
                }
                continue;
            }
        };
        sink.send(UiEvent::Note(format!("Downloading {title}.")));
        let _now = (of > 1)
            .then(|| UnderWay::begin(None, format!("{title}, {} of {of}", i + 1)))
            .flatten();
        let path = match save(&url, folder, &name).await {
            Ok(p) => p,
            Err(e) => {
                // A full disk or a folder gone would stop the rest too.
                let stop = matches!(e, Error::Disk(_));
                sink.error(e);
                if stop {
                    return;
                }
                continue;
            }
        };
        // Downloaded once: playable here from now on, from this file.
        crate::copies::record(&song.id, &path);
        sink.send(UiEvent::Saved {
            id: song.id.clone(),
        });
        done += 1;
        if of > 1 {
            sink.say(
                format!("Downloaded {title}, {} of {of}.", i + 1),
                Some(Sound::Done),
            );
            continue;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        sink.say(
            format!(
                "Downloaded {title}, as {name} in {}. From now on it plays from this local copy.",
                folder.display()
            ),
            Some(Sound::Finished),
        );
    }
    if of > 1 && done > 0 {
        let n = if done == 1 {
            "1 song".to_string()
        } else {
            format!("{done} songs")
        };
        sink.say(
            format!(
                "Downloaded {n} to {}. They play from these local copies from now on.",
                folder.display()
            ),
            Some(Sound::Finished),
        );
    }
    if !need.is_empty() {
        sink.send(UiEvent::NeedsCredit {
            songs: need,
            of,
            credits,
        });
    }
}

/// Saved as `name`, with " (2)" and so on after it if that is taken.
async fn save(url: &str, folder: &Path, name: &str) -> Result<PathBuf, Error> {
    save_as(url, folder, name, "mp3").await
}

/// Saved as `name` with the ending `ext`, such as "mid".
async fn save_as(url: &str, folder: &Path, name: &str, ext: &str) -> Result<PathBuf, Error> {
    tokio::fs::create_dir_all(folder)
        .await
        .map_err(|e| crate::error::disk("create the folder", folder, &e))?;
    let path = free_name(folder, &file_name_with(name, ext));
    let part = path.with_extension(format!("{ext}.part"));
    let result = async {
        let mut resp = crate::http_client()?.get(url).send().await?;
        if !resp.status().is_success() {
            return Err(Error::Suno(format!(
                "it would not send the song (HTTP {}). Try again.",
                resp.status().as_u16()
            )));
        }
        let mut file = tokio::fs::File::create(&part)
            .await
            .map_err(|e| crate::error::disk("write", &part, &e))?;
        while let Some(chunk) = resp.chunk().await? {
            file.write_all(&chunk)
                .await
                .map_err(|e| crate::error::disk("write", &part, &e))?;
        }
        file.flush()
            .await
            .map_err(|e| crate::error::disk("write", &part, &e))?;
        drop(file);
        tokio::fs::rename(&part, &path)
            .await
            .map_err(|e| crate::error::disk("save", &path, &e))?;
        Ok(path)
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&part).await;
    }
    result
}

/// A file name for the song: its name in the list, such as "Bubu-Bubu v2"
/// (log entry 3, Q3), with what Windows does not allow in a name taken out.
#[cfg(test)]
fn file_name(title: &str) -> String {
    file_name_with(title, "mp3")
}

/// As `file_name`, with the ending `ext`.
pub fn file_name_with(title: &str, ext: &str) -> String {
    let clean: String = title
        .chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_end_matches(['.', ' ']);
    let clean: String = clean.chars().take(120).collect();
    format!(
        "{}.{ext}",
        if clean.is_empty() { "Untitled" } else { &clean }
    )
}

/// `name` in `folder`, or "name (2)" and so on if that is taken.
pub(crate) fn free_name(folder: &Path, name: &str) -> PathBuf {
    let first = folder.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "mp3"));
    (2..)
        .map(|n| folder.join(format!("{stem} ({n}).{ext}")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

/// Sign in through the browser. Escape cancels; it gives up by itself after
/// five minutes.
async fn sign_in(shared: &Shared, cancel: Cancel, sink: &Sink, list: u64) {
    sink.say("Signing in to Suno. Opening Suno's sign-in page.", None);
    let result = async {
        let http = crate::http_client()?;
        let open = |url: String| sink.send(UiEvent::SignInPage(url));
        crate::auth::sign_in(&http, &cancel, &open).await?;
        connect().await
    }
    .await;
    sink.send(UiEvent::SignInEnded);
    match result {
        Ok(c) => {
            let c = Arc::new(c);
            *shared.client.lock().await = Some(c.clone());
            shared.forget_links();
            sink.say("Signed in to Suno.", Some(Sound::Finished));
            everything(&c, sink, true, list).await;
        }
        Err(Error::Cancelled) => sink.say(
            "Sign-in cancelled. You can sign in later from the File menu.",
            Some(Sound::Done),
        ),
        // Not sink.error: offering to sign in again straight after a failed
        // sign-in would only go round in a circle.
        Err(e) => sink.say(e.to_string(), Some(Sound::Refused)),
    }
}

/// Tell Suno the sign-in is finished with, then forget it here. Forgetting
/// happens even if Suno cannot be reached.
async fn sign_out(shared: &Shared, sink: &Sink) {
    let client = shared.client.lock().await.take();
    shared.forget_links();
    let tokens = match client {
        Some(c) => Some(c.tokens().await),
        None => crate::auth::load().ok().flatten(),
    };
    if let (Some(tokens), Ok(http)) = (tokens, crate::http_client()) {
        crate::auth::revoke(&http, &tokens).await;
    }
    match crate::auth::forget() {
        Ok(()) => {
            sink.send(UiEvent::SignedOut);
            sink.say(
                "Signed out of Suno. To sign in again, choose Sign in from the File menu.",
                Some(Sound::Done),
            );
        }
        Err(e) => sink.say(e.to_string(), Some(Sound::Refused)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_file_keeps_its_own_ending() {
        let folder = std::env::temp_dir().join(format!("blis-names-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["Rain.wav", "Rain.mp3"] {
            std::fs::write(folder.join(name), b"x").unwrap();
        }
        let name = |n: &str| free_name(&folder, n).file_name().unwrap().to_owned();
        assert_eq!(name("Rain.wav"), "Rain (2).wav");
        assert_eq!(name("Rain.mp3"), "Rain (2).mp3");
        assert_eq!(name("Rain.mid"), "Rain.mid");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn what_closing_would_cut_short_is_counted() {
        let like = || Command::Like {
            id: "a".into(),
            title: "a".into(),
            on: true,
        };
        let (a, b) = (UnderWay::new(&like()), UnderWay::new(&like()));
        assert_eq!(under_way(), ["a change to your songs"]);
        drop(a);
        assert_eq!(under_way().len(), 1);
        drop(b);
        assert!(under_way().is_empty());
        assert!(UnderWay::new(&Command::Groups).is_none());
    }

    #[test]
    fn file_names_are_safe_for_windows() {
        assert_eq!(file_name("Bubu-Bubu"), "Bubu-Bubu.mp3");
        assert_eq!(file_name("11-12-2026_19:53:37"), "11-12-2026_19 53 37.mp3");
        assert_eq!(file_name("What? / Why..."), "What Why.mp3");
        assert_eq!(file_name("  "), "Untitled.mp3");
        assert_eq!(file_name("Bubu-Bubu v2"), "Bubu-Bubu v2.mp3");
    }
}
