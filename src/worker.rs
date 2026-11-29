//! The worker thread: network work, off the interface thread.
//!
//! From NoteFetch's `worker.rs` (same author, MIT), much smaller. The window
//! sends [`Command`]s over a channel. The worker runs each as a task on its
//! own tokio runtime and puts [`UiEvent`]s in a queue, then posts
//! [`WM_APP_EVENTS`] to the window as a signal that events are waiting. The
//! window drains the queue on its own thread, which is the only thread that
//! touches windows.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use tokio::sync::{Mutex as AsyncMutex, mpsc};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::cancel::Cancel;
use crate::error::Error;
use crate::mcp::Client;
use crate::sound::Sound;
use crate::suno::{self, Me, Song, Usage};

/// Posted to the window when events are waiting in the queue.
pub const WM_APP_EVENTS: u32 = WM_APP + 10;

/// The most pages of songs one refresh fetches: 2,000 songs.
const MOST_PAGES: usize = 40;

pub enum Command {
    /// Connect with the saved sign-in, then fetch the account and library.
    Start,
    /// Sign in through the browser, then fetch the account and library.
    SignIn,
    SignOut,
    /// The plan and credits. `asked` when the user chose it, so it is heard.
    Account {
        asked: bool,
    },
    Library {
        asked: bool,
    },
    /// The page on suno.com where more credits are bought.
    MoreCredits,
}

pub enum UiEvent {
    /// For the Status box and the screen reader, with a sound if one fits.
    Say(String, Option<Sound>),
    /// For the Status box alone.
    Note(String),
    /// The library is being fetched; `LibraryDone` follows.
    Fetching,
    /// Sign-in has finished, one way or another, so Escape has nothing to cancel.
    SignInEnded,
    SignedIn(Me),
    SignedOut,
    /// The sign-in is missing or no longer works, so the window offers to
    /// sign in. True if there was one and it has expired.
    SignInNeeded(bool),
    Usage(Usage),
    /// A page of the library. `first` starts the list afresh.
    Songs {
        songs: Vec<Song>,
        first: bool,
    },
    /// The whole library has arrived: how many songs, and whether the user asked.
    LibraryDone {
        count: usize,
        asked: bool,
        more: bool,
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

/// The connection to Suno, made once and kept until sign-out.
#[derive(Default)]
struct Shared {
    client: AsyncMutex<Option<Arc<Client>>>,
}

async fn run(mut rx: mpsc::UnboundedReceiver<(Command, Cancel)>, sink: Sink) {
    let shared = Arc::new(Shared::default());
    while let Some((command, cancel)) = rx.recv().await {
        tokio::spawn(task(shared.clone(), command, cancel, sink.clone()));
    }
}

async fn task(shared: Arc<Shared>, command: Command, cancel: Cancel, sink: Sink) {
    match command {
        Command::SignIn => sign_in(&shared, cancel, &sink).await,
        Command::SignOut => sign_out(&shared, &sink).await,
        Command::Start => {
            if let Some(client) = client(&shared, &sink).await {
                welcome_back(&client, &sink, false).await;
                library(&client, &sink, false).await;
            }
        }
        Command::Account { asked } => {
            if let Some(client) = client(&shared, &sink).await {
                match suno::usage(&client).await {
                    Ok(u) => {
                        if asked {
                            sink.say(u.summary(), None);
                        }
                        sink.send(UiEvent::Usage(u));
                    }
                    Err(e) => sink.error(e),
                }
            }
        }
        Command::Library { asked } => {
            if let Some(client) = client(&shared, &sink).await {
                library(&client, &sink, asked).await;
            }
        }
        Command::MoreCredits => {
            if let Some(client) = client(&shared, &sink).await {
                match suno::upgrade_url(&client).await {
                    Ok(url) => sink.send(UiEvent::Browse(url)),
                    Err(e) => sink.error(e),
                }
            }
        }
    }
}

/// The connection, made now if there is none yet. `None` after saying why not.
async fn client(shared: &Shared, sink: &Sink) -> Option<Arc<Client>> {
    let mut slot = shared.client.lock().await;
    if let Some(c) = &*slot {
        return Some(c.clone());
    }
    match connect().await {
        Ok(c) => {
            let c = Arc::new(c);
            *slot = Some(c.clone());
            Some(c)
        }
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

/// Who is signed in, and the credits, for the window to keep.
async fn welcome_back(client: &Client, sink: &Sink, asked: bool) {
    match suno::me(client).await {
        Ok(me) => sink.send(UiEvent::SignedIn(me)),
        Err(e) => return sink.error(e),
    }
    match suno::usage(client).await {
        Ok(u) => {
            if asked {
                sink.send(UiEvent::Note(u.summary()));
            }
            sink.send(UiEvent::Usage(u));
        }
        Err(e) => sink.error(e),
    }
}

/// Every page of the user's songs, newest first, each shown as it arrives.
async fn library(client: &Client, sink: &Sink, asked: bool) {
    sink.send(UiEvent::Fetching);
    sink.send(UiEvent::Note("Fetching your library from Suno.".into()));
    let mut cursor: Option<String> = None;
    let mut count = 0;
    for page in 0..MOST_PAGES {
        match suno::library(client, cursor.as_deref()).await {
            Ok(p) => {
                count += p.songs.len();
                cursor = p.next_cursor;
                sink.send(UiEvent::Songs {
                    songs: p.songs,
                    first: page == 0,
                });
                if cursor.is_none() {
                    break;
                }
            }
            Err(e) => {
                sink.error(e);
                break;
            }
        }
    }
    sink.send(UiEvent::LibraryDone {
        count,
        asked,
        more: cursor.is_some(),
    });
}

/// Sign in through the browser. Escape cancels; it gives up by itself after
/// five minutes.
async fn sign_in(shared: &Shared, cancel: Cancel, sink: &Sink) {
    sink.say(
        "Signing in to Suno. Your browser opens on Suno's sign-in page; come back here when it says you can. Press Escape here to cancel.",
        None,
    );
    let result = async {
        let http = crate::http_client()?;
        let status = |line: String| sink.send(UiEvent::Note(line));
        crate::auth::sign_in(&http, &cancel, &status).await?;
        connect().await
    }
    .await;
    sink.send(UiEvent::SignInEnded);
    match result {
        Ok(c) => {
            let c = Arc::new(c);
            *shared.client.lock().await = Some(c.clone());
            sink.say("Signed in to Suno.", Some(Sound::Finished));
            welcome_back(&c, sink, true).await;
            library(&c, sink, false).await;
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
