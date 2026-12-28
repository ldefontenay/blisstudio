#![windows_subsystem = "windows"]

//! BlisStudio: an accessible interface for Suno, with a screen reader first.
//! It talks to Suno through Suno's own MCP server. See PLAN.md.

mod announce;
mod auth;
mod cancel;
mod comments;
mod config;
mod copies;
mod costs;
mod create;
mod drafts;
mod error;
mod extras;
mod history;
mod listen;
#[cfg(test)]
mod live;
mod lyricskeys;
mod mcp;
mod media;
mod mediakeys;
mod message;
mod namebox;
mod newer;
mod options;
mod player;
mod remix;
mod songedit;
mod sound;
mod stems;
mod stretch;
mod suno;
mod ui;
mod voices;
mod web;
mod worker;

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetLastActivePopup, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow,
};
use windows::core::w;

use crate::error::{Error, Result};

fn main() {
    let updated = std::env::args().any(|a| a == newer::UPDATED);
    let Some(_one) = one_copy(updated) else {
        return;
    };
    if updated {
        newer::tidy_after_update();
    }
    // The interface thread is a single-threaded apartment, as the shell's
    // pickers and the JAWS programming interface insist.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        // The Show tree is a common control, registered here before the
        // window that holds it is made.
        let icc = windows::Win32::UI::Controls::INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<windows::Win32::UI::Controls::INITCOMMONCONTROLSEX>()
                as u32,
            dwICC: windows::Win32::UI::Controls::ICC_TREEVIEW_CLASSES,
        };
        let _ = windows::Win32::UI::Controls::InitCommonControlsEx(&icc);
    }
    let first_run = !config::Config::exists();
    let (cfg, problems) = config::Config::load();
    ui::run(cfg, problems, first_run);
}

/// Only one BlisStudio runs at a time, as two would share one sign-in, whose
/// refresh token may change with each renewal. Started again, BlisStudio
/// brings the one running to the front and closes. Started by an update, it
/// waits for the old one to close. Held for as long as it runs. From
/// VidFetch's `main.rs`.
fn one_copy(updated: bool) -> Option<HANDLE> {
    for _ in 0..if updated { 60 } else { 1 } {
        unsafe {
            let h = CreateMutexW(None, false, w!("Local\\BlisStudio.OneCopy")).ok()?;
            if GetLastError() != ERROR_ALREADY_EXISTS {
                return Some(h);
            }
            let _ = CloseHandle(h);
        }
        if updated {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    }
    unsafe {
        if let Ok(main) = FindWindowW(w!("#32770"), w!("BlisStudio")) {
            if IsIconic(main).as_bool() {
                let _ = ShowWindow(main, SW_RESTORE);
            }
            let _ = SetForegroundWindow(GetLastActivePopup(main));
        }
    }
    None
}

/// The HTTP client for Suno, with BlisStudio's own name. From NoteFetch.
pub fn http_client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!("BlisStudio/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(20))
        .read_timeout(std::time::Duration::from_secs(90))
        .build()
        .map_err(|_| {
            Error::Network("Windows' secure connection support could not be started.".into())
        })
}

/// The client for sending a file of `size` bytes. The other's limit on
/// waiting for an answer counts from the start of the sending, so a long
/// upload on a slow connection was cut off (log entry 27, item 21). This one
/// allows for 16 KB a second, and five minutes besides.
pub fn upload_client(size: usize) -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!("BlisStudio/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(20))
        .timeout(std::time::Duration::from_secs(300 + size as u64 / 16_000))
        .build()
        .map_err(|_| {
            Error::Network("Windows' secure connection support could not be started.".into())
        })
}

/// A variable that drives BlisStudio's tests while it is developed, some of
/// which change an account. A released BlisStudio takes no notice of them
/// (log entry 27, item 38).
pub fn dev_var(name: &str) -> std::result::Result<String, std::env::VarError> {
    if cfg!(debug_assertions) {
        std::env::var(name)
    } else {
        Err(std::env::VarError::NotPresent)
    }
}

/// A string as a null-terminated UTF-16 buffer for Win32.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
