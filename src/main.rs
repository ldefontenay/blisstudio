#![windows_subsystem = "windows"]

//! BlisStudio: an accessible interface for Suno, with a screen reader first.
//! It talks to Suno through Suno's own MCP server. See PLAN.md.

mod announce;
mod auth;
mod cancel;
mod config;
mod copies;
mod create;
mod error;
mod extras;
mod listen;
mod mcp;
mod media;
mod message;
mod namebox;
mod player;
mod remix;
mod sound;
mod stems;
mod stretch;
mod suno;
mod ui;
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
    let Some(_one) = one_copy() else {
        return;
    };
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
/// brings the one running to the front and closes. Held for as long as it
/// runs. From VidFetch's `main.rs`.
fn one_copy() -> Option<HANDLE> {
    unsafe {
        let h = CreateMutexW(None, false, w!("Local\\BlisStudio.OneCopy")).ok()?;
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return Some(h);
        }
        let _ = CloseHandle(h);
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

/// A string as a null-terminated UTF-16 buffer for Win32.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
