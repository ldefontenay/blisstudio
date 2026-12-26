//! The keyboard's own play, pause, next, previous and stop keys, and a
//! headset's buttons, while BlisStudio has a song (log entry 34).
//!
//! They come through Windows' media controls rather than hotkeys: Windows
//! then decides which program they are for, so another music player keeps
//! them while BlisStudio has no song, and a Bluetooth headset works too.
//! suno.com's page would answer them itself, behind BlisStudio's back:
//! web.rs starts the internal browser with that turned off.

use std::cell::RefCell;

use windows::Foundation::TypedEventHandler;
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::{HSTRING, Result, factory};

/// Posted to the main window when one is pressed: WPARAM is one of these.
pub const WM_MEDIA_KEY: u32 = WM_APP + 23;
pub const PLAY: usize = 0;
pub const PAUSE: usize = 1;
pub const STOP: usize = 2;
pub const NEXT: usize = 3;
pub const PREVIOUS: usize = 4;

struct Keys {
    controls: SystemMediaTransportControls,
    /// What Windows was last told: the song, and whether it is playing.
    /// None: that there is no song.
    told: Option<(String, bool)>,
}

thread_local! {
    static KEYS: RefCell<Option<Keys>> = const { RefCell::new(None) };
}

/// Windows' media controls for BlisStudio's main window.
fn controls(main: HWND) -> Result<SystemMediaTransportControls> {
    let interop = factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?;
    let c: SystemMediaTransportControls = unsafe { interop.GetForWindow(main)? };
    c.SetIsPlayEnabled(true)?;
    c.SetIsPauseEnabled(true)?;
    c.SetIsStopEnabled(true)?;
    c.SetIsNextEnabled(true)?;
    c.SetIsPreviousEnabled(true)?;
    let to = main.0 as isize;
    // Called on a thread of Windows' own, so it only posts.
    c.ButtonPressed(&TypedEventHandler::<
        SystemMediaTransportControls,
        SystemMediaTransportControlsButtonPressedEventArgs,
    >::new(move |_, args| {
        let Some(args) = args.as_ref() else {
            return Ok(());
        };
        let key = match args.Button()? {
            SystemMediaTransportControlsButton::Play => PLAY,
            SystemMediaTransportControlsButton::Pause => PAUSE,
            SystemMediaTransportControlsButton::Stop => STOP,
            SystemMediaTransportControlsButton::Next => NEXT,
            SystemMediaTransportControlsButton::Previous => PREVIOUS,
            _ => return Ok(()),
        };
        unsafe {
            PostMessageW(
                Some(HWND(to as *mut _)),
                WM_MEDIA_KEY,
                WPARAM(key),
                LPARAM(0),
            )
        }
    }))?;
    Ok(c)
}

/// Tells Windows what BlisStudio is playing: the song's name and whether it
/// is playing or paused, or None once there is no song, when the keys go to
/// other programs again. Quick when nothing has changed. If Windows will not
/// have it, the keys do nothing here, and nothing else is lost.
pub fn now(main: HWND, song: Option<(&str, bool)>) {
    KEYS.with(|k| {
        let Ok(mut k) = k.try_borrow_mut() else {
            return;
        };
        if k.is_none() {
            if song.is_none() {
                return;
            }
            let Ok(controls) = controls(main) else {
                return;
            };
            *k = Some(Keys {
                controls,
                told: None,
            });
        }
        let Some(k) = k.as_mut() else { return };
        if k.told.as_ref().map(|(n, p)| (n.as_str(), *p)) == song {
            return;
        }
        let same_name = matches!((&k.told, song), (Some((a, _)), Some((b, _))) if a == b);
        let _ = tell(&k.controls, song, !same_name);
        k.told = song.map(|(n, p)| (n.to_string(), p));
    });
}

fn tell(c: &SystemMediaTransportControls, song: Option<(&str, bool)>, renamed: bool) -> Result<()> {
    let Some((name, playing)) = song else {
        c.SetPlaybackStatus(MediaPlaybackStatus::Closed)?;
        return c.SetIsEnabled(false);
    };
    c.SetIsEnabled(true)?;
    if renamed {
        let shown = c.DisplayUpdater()?;
        shown.SetType(MediaPlaybackType::Music)?;
        shown.MusicProperties()?.SetTitle(&HSTRING::from(name))?;
        shown.Update()?;
    }
    c.SetPlaybackStatus(if playing {
        MediaPlaybackStatus::Playing
    } else {
        MediaPlaybackStatus::Paused
    })
}
