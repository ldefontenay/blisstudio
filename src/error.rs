//! Errors, worded for the person using the app.
//!
//! From NoteFetch's `error.rs` (same author, MIT), reworded for Suno. Every
//! message says what happened and what to do next, in plain words. Nothing
//! here ever holds a token, a code or a signed link: the detail strings are
//! built only from status codes, Suno's own error words and our own words,
//! never from a raw reply that could hold a link.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No stored sign-in.
    NotSignedIn,
    /// The stored sign-in was refused and could not be renewed.
    SignInExpired,
    /// Sign-in did not finish. The text says why.
    SignIn(String),
    /// No connection, or the connection dropped.
    Network(String),
    /// Suno answered, but with an error. The text says which.
    Suno(String),
    /// The request may have reached Suno, but no answer came back. It was
    /// not sent again, as it makes or spends something.
    Unsure,
    /// Suno answered with something BlisStudio could not read, which is most
    /// likely a change on Suno's side.
    Unreadable,
    /// Reading or writing a file or folder failed.
    Disk(String),
    /// The user cancelled.
    Cancelled,
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotSignedIn => write!(
                f,
                "You are not signed in to Suno. Choose Sign in from the File menu."
            ),
            Error::SignInExpired => write!(
                f,
                "Your Suno sign-in has expired. Choose Sign in from the File menu to sign in again."
            ),
            Error::SignIn(why) => write!(f, "Sign-in did not finish: {why} Try signing in again."),
            Error::Network(why) => write!(
                f,
                "Could not reach Suno: {why} Check your internet connection, then try again."
            ),
            Error::Suno(why) => write!(f, "Suno reported a problem: {why}"),
            Error::Unsure => write!(
                f,
                "The connection was lost before Suno answered, so BlisStudio cannot tell whether this was done. It was not asked for again, so that nothing is made or paid for twice. F5 shows how things are now, and Ctrl+I your credits: look before you try again."
            ),
            Error::Unreadable => write!(
                f,
                "BlisStudio could not understand Suno's reply. Try again later. If it keeps happening, Suno may have changed how it answers, and a newer version of BlisStudio may be needed."
            ),
            Error::Disk(why) => write!(f, "{why}"),
            Error::Cancelled => write!(f, "Cancelled."),
        }
    }
}

impl std::error::Error for Error {}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        // reqwest's own text can include the URL, which for audio is a signed
        // link. Describe the kind of failure instead.
        let why = if e.is_timeout() {
            "the connection timed out."
        } else if e.is_connect() {
            "the connection could not be made."
        } else if e.is_body() || e.is_decode() {
            "the connection dropped part way through."
        } else {
            "the request failed."
        };
        Error::Network(why.to_string())
    }
}

/// Describe a file system failure on a path, with what to do next.
pub fn disk(action: &str, path: &std::path::Path, e: &std::io::Error) -> Error {
    use std::io::ErrorKind::*;
    // Windows' "being used by another process" (32) and "locked" (33), as
    // when a player has the file open.
    let in_use = matches!(e.raw_os_error(), Some(32 | 33));
    let advice = match e.kind() {
        _ if in_use => {
            "A file in it is open in another program, such as a media player. Close it and try again."
        }
        PermissionDenied => {
            "Windows refused access. If the file is open in another program, such as a media player, close it and try again."
        }
        NotFound => "It was not found. It may have been moved or deleted outside BlisStudio.",
        StorageFull | QuotaExceeded => "The disk is full. Free some space and try again.",
        AlreadyExists => "Something with that name is already there.",
        _ => "Try again, and if it keeps happening, restart Windows.",
    };
    Error::Disk(format!(
        "Could not {action} \"{}\". {advice}",
        path.display()
    ))
}
