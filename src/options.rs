//! Options, All options: every setting in one window, with the folder for
//! downloaded songs, which had no place but the settings file (log entry 27,
//! item 32).

// Written for Rust 2021, where an unsafe fn's body is unsafe throughout.
#![allow(unsafe_op_in_unsafe_fn)]

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR};

use crate::config::{Config, VOLUMES};
use crate::create::{check, checked, chosen, fill};
use crate::message;
use crate::ui::{focus, get_text, set_text};

const IDD_OPTIONS: u16 = 137;
const IDC_O_FOLDER: i32 = 1380;
const IDC_O_BROWSE: i32 = 1381;
const IDC_O_PLAY_NEW: i32 = 1382;
const IDC_O_PLAY_NEXT: i32 = 1383;
const IDC_O_STREAM: i32 = 1384;
const IDC_O_SOUNDS: i32 = 1385;
const IDC_O_VOLUME: i32 = 1386;
const IDC_O_BETAS: i32 = 1387;
const IDC_O_DUCK: i32 = 1388;
const IDC_O_LEVEL: i32 = 1389;

/// The volumes offered for music outside the Play window: 5 to 100 percent,
/// in the steps F11 and F12 take.
fn levels() -> impl Iterator<Item = u32> {
    (1..=20).map(|i| i * 5)
}

/// The place in the list nearest to `percent`.
fn level_at(percent: u32) -> usize {
    levels()
        .enumerate()
        .min_by_key(|(_, l)| l.abs_diff(percent))
        .map_or(0, |(i, _)| i)
}

/// The window, starting from `now`: the settings chosen, or None if the
/// user cancelled.
pub fn ask(owner: HWND, now: &Config) -> Option<Config> {
    let mut cfg = now.clone();
    let ok = unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        DialogBoxParamW(
            Some(instance.into()),
            PCWSTR(IDD_OPTIONS as usize as *const u16),
            Some(owner),
            Some(proc),
            LPARAM(&mut cfg as *mut Config as isize),
        ) == IDOK.0 as isize
    };
    ok.then_some(cfg)
}

/// The folder typed, or what is wrong with it. Quotes, as File Explorer's
/// Copy as path gives, are taken off.
fn folder(typed: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(typed.trim().trim_matches('"').trim());
    if path.as_os_str().is_empty() {
        return Err("The folder for downloaded songs is empty. Type a folder, such as C:\\Music\\BlisStudio, or choose one with Browse.".into());
    }
    if !path.is_absolute() {
        return Err(format!(
            "{} is not a whole folder name. Start with the drive, such as C:\\Music\\BlisStudio, or choose a folder with Browse.",
            path.display()
        ));
    }
    Ok(path)
}

unsafe fn read(hwnd: HWND, cfg: &Config) -> Result<Config, String> {
    let to = folder(&get_text(hwnd, IDC_O_FOLDER))?;
    if to != cfg.download_folder
        && let Err(e) = std::fs::create_dir_all(&to)
    {
        return Err(format!(
            "Windows could not use the folder {}: {e}. Choose another, then press Save.",
            to.display()
        ));
    }
    Ok(Config {
        download_folder: to,
        sounds: checked(hwnd, IDC_O_SOUNDS),
        sound_volume: VOLUMES
            .get(chosen(hwnd, IDC_O_VOLUME))
            .map_or(cfg.sound_volume, |v| v.0),
        play_new_songs: checked(hwnd, IDC_O_PLAY_NEW),
        play_next: checked(hwnd, IDC_O_PLAY_NEXT),
        play_through_website: checked(hwnd, IDC_O_STREAM),
        betas: checked(hwnd, IDC_O_BETAS),
        duck: checked(hwnd, IDC_O_DUCK),
        // One set by hand between two steps stays, unless another is chosen.
        duck_level: match chosen(hwnd, IDC_O_LEVEL) {
            at if at == level_at(cfg.duck_level) => cfg.duck_level,
            at => levels().nth(at).unwrap_or(cfg.duck_level),
        },
        ..cfg.clone()
    })
}

/// Windows' own window for choosing a folder, opened at `from`.
fn pick_folder(owner: HWND, from: &Path) -> Option<PathBuf> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem,
        SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
    };
    unsafe {
        let d: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetTitle(&HSTRING::from(
            "Choose the folder for downloaded songs - BlisStudio",
        ))
        .ok()?;
        d.SetOkButtonLabel(&HSTRING::from("&Choose this folder"))
            .ok()?;
        let options = d.GetOptions().ok()?;
        d.SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
            .ok()?;
        if let Ok(at) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(from), None)
        {
            let _ = d.SetFolder(&at);
        }
        d.Show(Some(owner)).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        path.map(PathBuf::from)
    }
}

unsafe extern "system" fn proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> isize {
    match message {
        WM_INITDIALOG => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, lparam.0);
            let cfg = &*(lparam.0 as *const Config);
            set_text(
                hwnd,
                IDC_O_FOLDER,
                &cfg.download_folder.display().to_string(),
            );
            check(hwnd, IDC_O_PLAY_NEW, cfg.play_new_songs);
            check(hwnd, IDC_O_PLAY_NEXT, cfg.play_next);
            check(hwnd, IDC_O_STREAM, cfg.play_through_website);
            check(hwnd, IDC_O_SOUNDS, cfg.sounds);
            check(hwnd, IDC_O_BETAS, cfg.betas);
            let volumes: Vec<String> = VOLUMES.iter().map(|v| v.1.to_string()).collect();
            let at = VOLUMES
                .iter()
                .position(|v| v.0 == cfg.sound_volume)
                .unwrap_or(0);
            fill(hwnd, IDC_O_VOLUME, &volumes, at);
            check(hwnd, IDC_O_DUCK, cfg.duck);
            let percents: Vec<String> = levels().map(|l| format!("{l} percent")).collect();
            fill(hwnd, IDC_O_LEVEL, &percents, level_at(cfg.duck_level));
            focus(hwnd, IDC_O_FOLDER);
            0
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let cfg = &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Config);
            match id {
                IDC_O_BROWSE => {
                    let from = PathBuf::from(get_text(hwnd, IDC_O_FOLDER));
                    if let Some(path) = pick_folder(hwnd, &from) {
                        set_text(hwnd, IDC_O_FOLDER, &path.display().to_string());
                        // Heard, as focus lands on the folder chosen.
                        focus(hwnd, IDC_O_FOLDER);
                    }
                    1
                }
                x if x == IDOK.0 => {
                    match read(hwnd, cfg) {
                        Ok(new) => {
                            *cfg = new;
                            let _ = EndDialog(hwnd, IDOK.0 as isize);
                        }
                        Err(why) => {
                            message::problem(hwnd, &why);
                            focus(hwnd, IDC_O_FOLDER);
                        }
                    }
                    1
                }
                x if x == IDCANCEL.0 => {
                    let _ = EndDialog(hwnd, IDCANCEL.0 as isize);
                    1
                }
                _ => 0,
            }
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_volume_is_offered() {
        assert_eq!(levels().nth(level_at(30)), Some(30));
        assert_eq!(levels().nth(level_at(0)), Some(5));
        assert_eq!(levels().nth(level_at(100)), Some(100));
        assert_eq!(levels().nth(level_at(33)), Some(35));
    }

    #[test]
    fn a_folder_is_whole_or_refused() {
        assert_eq!(
            folder(" \"C:\\Music\\My songs\" "),
            Ok(PathBuf::from("C:\\Music\\My songs"))
        );
        assert!(folder("").is_err());
        assert!(folder("Music").is_err());
    }
}
