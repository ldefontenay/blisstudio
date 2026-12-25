//! Settings in `%APPDATA%\BlisStudio\blisstudio.conf`, and where BlisStudio
//! keeps its files.
//!
//! From NoteFetch's `config.rs` (same author, MIT), with BlisStudio's own
//! settings. The file is plain text, one `key = value` per line, safe to edit
//! by hand while BlisStudio is closed.

use std::path::{Path, PathBuf};

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Music, KF_FLAG_DEFAULT, SHGetKnownFolderPath};

pub const FILE_NAME: &str = "blisstudio.conf";

/// How loud BlisStudio's sounds are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Volume {
    Quiet,
    Normal,
    Loud,
}

pub const VOLUMES: [(Volume, &str); 3] = [
    (Volume::Quiet, "Quiet"),
    (Volume::Normal, "Normal"),
    (Volume::Loud, "Loud"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Where downloaded songs are saved.
    pub download_folder: PathBuf,
    /// Sounds for what the user did, and when a song is ready.
    pub sounds: bool,
    pub sound_volume: Volume,
    /// A new song starts playing as soon as it can be heard (log entry 1,
    /// the user's choice that this be a setting).
    pub play_new_songs: bool,
    /// At the end of a song, the Play window goes on to the next one in
    /// the list that can be played.
    pub play_next: bool,
    /// Songs never downloaded play through suno.com's own player, in a
    /// browser hidden inside BlisStudio (log entry 1, option 3: the user's
    /// choice, an option to turn on, so the decision stays visible).
    pub play_through_website: bool,
    /// The user turned that off themselves: signing in again leaves it off
    /// (log entry 27, item 33).
    pub streaming_declined: bool,
    /// Test versions of BlisStudio are offered too, not only finished ones.
    pub betas: bool,
    /// How loud songs streamed from suno.com play, in percent, as last set
    /// in the Play window. Windows remembers it for downloaded ones.
    pub stream_volume: u32,
    /// Music is lowered to `duck_level`, in percent, once the user leaves
    /// the Play window with a song playing (milestone 19 test, step 4).
    pub duck: bool,
    pub duck_level: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            download_folder: music_folder().join("BlisStudio"),
            sounds: true,
            sound_volume: Volume::Quiet,
            play_new_songs: true,
            play_next: true,
            play_through_website: false,
            streaming_declined: false,
            betas: false,
            stream_volume: 100,
            duck: true,
            duck_level: 30,
        }
    }
}

impl Config {
    /// Read settings from text. Unknown keys and unreadable values are
    /// skipped and described in the returned list; the defaults stand for
    /// anything missing.
    pub fn parse(text: &str) -> (Config, Vec<String>) {
        let mut c = Config::default();
        let mut problems = Vec::new();
        // Notepad can save a byte order mark, which would hide the first key.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        for (number, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                problems.push(format!(
                    "Line {} has no equals sign, so it was ignored.",
                    number + 1
                ));
                continue;
            };
            let (key, value) = (key.trim().to_ascii_lowercase(), value.trim());
            let ok = match key.as_str() {
                "download_folder" if !value.is_empty() => {
                    c.download_folder = PathBuf::from(value);
                    true
                }
                "sounds" => set_bool(&mut c.sounds, value),
                "sound_volume" => VOLUMES
                    .iter()
                    .find(|v| v.1.eq_ignore_ascii_case(value))
                    .map(|v| c.sound_volume = v.0)
                    .is_some(),
                "play_new_songs" => set_bool(&mut c.play_new_songs, value),
                "play_next" => set_bool(&mut c.play_next, value),
                "play_through_website" => set_bool(&mut c.play_through_website, value),
                "streaming_declined" => set_bool(&mut c.streaming_declined, value),
                "test_versions" => set_bool(&mut c.betas, value),
                "stream_volume" => set_percent(&mut c.stream_volume, value),
                "lower_outside_player" => set_bool(&mut c.duck, value),
                "lower_to" => set_percent(&mut c.duck_level, value),
                _ => {
                    problems.push(format!(
                        "Line {}: \"{key}\" is not a BlisStudio setting, so it was ignored.",
                        number + 1
                    ));
                    continue;
                }
            };
            if !ok {
                problems.push(format!(
                    "Line {}: \"{value}\" is not a valid value for {key}, so the default was used.",
                    number + 1
                ));
            }
        }
        (c, problems)
    }

    pub fn to_text(&self) -> String {
        let yn = |b: bool| if b { "yes" } else { "no" };
        let volume = VOLUMES
            .iter()
            .find(|v| v.0 == self.sound_volume)
            .map_or("quiet", |v| v.1);
        format!(
            "# BlisStudio settings. Safe to edit while BlisStudio is closed.\n\
             # Yes or no settings take yes or no.\n\
             \n\
             # Where downloaded songs are saved.\n\
             download_folder = {}\n\
             \n\
             # Sounds for what you do, and how loud: quiet, normal or loud.\n\
             sounds = {}\n\
             sound_volume = {}\n\
             \n\
             # Start playing a new song as soon as it can be heard.\n\
             play_new_songs = {}\n\
             \n\
             # At the end of a song, go on to the next one in the list.\n\
             play_next = {}\n\
             \n\
             # Play songs never downloaded through Suno's website, inside BlisStudio.\n\
             play_through_website = {}\n\
             # Yes once you have turned that off, so signing in leaves it off.\n\
             streaming_declined = {}\n\
             \n\
             # Offer test versions of BlisStudio, as well as finished ones.\n\
             test_versions = {}\n\
             \n\
             # How loud those play, from 0 to 100, as last set in the Play window.\n\
             stream_volume = {}\n\
             \n\
             # Lower the music once you leave the Play window, and to what, from 0 to 100.\n\
             lower_outside_player = {}\n\
             lower_to = {}\n",
            self.download_folder.display(),
            yn(self.sounds),
            volume.to_ascii_lowercase(),
            yn(self.play_new_songs),
            yn(self.play_next),
            yn(self.play_through_website),
            yn(self.streaming_declined),
            yn(self.betas),
            self.stream_volume,
            yn(self.duck),
            self.duck_level,
        )
    }

    /// Load from the settings file, or defaults if there is none yet.
    pub fn load() -> (Config, Vec<String>) {
        match std::fs::read_to_string(config_path()) {
            Ok(text) => Config::parse(&text),
            Err(_) => (Config::default(), Vec::new()),
        }
    }

    /// False the very first time BlisStudio runs on this computer.
    pub fn exists() -> bool {
        config_path().is_file()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = config_path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        write_atomically(&path, self.to_text().as_bytes())
    }
}

fn set_percent(slot: &mut u32, value: &str) -> bool {
    match value.parse::<u32>() {
        Ok(v) if v <= 100 => {
            *slot = v;
            true
        }
        _ => false,
    }
}

fn set_bool(slot: &mut bool, value: &str) -> bool {
    match value.to_ascii_lowercase().as_str() {
        "yes" | "true" | "on" | "1" => *slot = true,
        "no" | "false" | "off" | "0" => *slot = false,
        _ => return false,
    }
    true
}

/// Write through a temporary file and rename, so a crash never leaves half a file.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

pub fn config_path() -> PathBuf {
    roaming_dir().join(FILE_NAME)
}

/// `%APPDATA%\BlisStudio`: settings, sign-in and the help page.
pub fn roaming_dir() -> PathBuf {
    dev_dir().unwrap_or_else(|| env_dir("APPDATA").join("BlisStudio"))
}

/// `%LOCALAPPDATA%\BlisStudio`: anything that need not roam, such as the
/// hidden browser's own folder.
pub fn local_dir() -> PathBuf {
    dev_dir().unwrap_or_else(|| env_dir("LOCALAPPDATA").join("BlisStudio"))
}

/// Development only: `BLISSTUDIO_DATA` puts the settings and sign-in in a
/// folder of the developer's choosing, such as `test-data\dev`, so trying
/// things out never touches the user's own.
fn dev_dir() -> Option<PathBuf> {
    std::env::var_os("BLISSTUDIO_DATA")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn env_dir(var: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The user's Music folder, wherever Windows has put it (it may be in OneDrive).
fn music_folder() -> PathBuf {
    // SAFETY: the returned string is copied, then freed with CoTaskMemFree as
    // the API requires.
    unsafe {
        match SHGetKnownFolderPath(&FOLDERID_Music, KF_FLAG_DEFAULT, None) {
            Ok(p) => {
                let path = p.to_string().map(PathBuf::from).ok();
                CoTaskMemFree(Some(p.0 as *const _));
                path
            }
            Err(_) => None,
        }
    }
    .unwrap_or_else(|| env_dir("USERPROFILE").join("Music"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let c = Config {
            download_folder: PathBuf::from(r"D:\Songs"),
            sounds: false,
            sound_volume: Volume::Loud,
            play_new_songs: true,
            play_next: false,
            play_through_website: true,
            streaming_declined: true,
            betas: true,
            stream_volume: 40,
            duck: false,
            duck_level: 45,
        };
        let (back, problems) = Config::parse(&c.to_text());
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(back, c);
    }

    #[test]
    fn hand_edits_are_forgiving() {
        let (c, problems) =
            Config::parse("\u{feff}  SOUNDS = No \n# comment\nSound_Volume = Loud\n");
        assert!(problems.is_empty(), "{problems:?}");
        assert!(!c.sounds);
        assert_eq!(c.sound_volume, Volume::Loud);
    }

    #[test]
    fn problems_are_described_and_defaults_kept() {
        let (c, problems) = Config::parse("sounds = maybe\ncolour = blue\njust some words\n");
        assert!(c.sounds);
        assert_eq!(problems.len(), 3);
        assert!(problems[0].contains("not a valid value for sounds"));
        assert!(problems[1].contains("\"colour\" is not a BlisStudio setting"));
        assert!(problems[2].contains("no equals sign"));
    }
}
