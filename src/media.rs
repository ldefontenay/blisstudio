//! Media Foundation, which is part of Windows: reading a song's sound for the
//! player, from a file or a web address. From VidFetch's media.rs, which is
//! Video Scribe's (same author, MIT), with only the reading kept: YouTube's
//! piecewise reading, joining and MP3 making are VidFetch's own business.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::{GUID, HSTRING};

const ALL: u32 = MF_SOURCE_READER_ALL_STREAMS.0 as u32;
const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
const EOS: u32 = MF_SOURCE_READERF_ENDOFSTREAM.0 as u32;
/// Media Foundation counts time in 100-nanosecond units.
const HNS: f64 = 10_000_000.0;

/// COM and Media Foundation for the life of a worker thread.
pub struct Session;

impl Session {
    pub fn start() -> Result<Session, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL)
                .map_err(|e| format!("Windows' media support would not start: {}", e.message()))?;
        }
        Ok(Session)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}

/// Takes each decoded piece of sound, with the time it starts at.
pub type Take<'a> = dyn FnMut(f64, &[i16]) -> Result<(), String> + 'a;

/// What Windows said about `source`, in words. A web address is never put
/// in them: Suno's is a signed link, which is a secret (CLAUDE.md).
fn unreadable(e: windows::core::Error, source: &str) -> String {
    let name = if source.starts_with("http") {
        "this song".to_string()
    } else {
        Path::new(source)
            .file_name()
            .map_or_else(|| source.to_string(), |n| n.to_string_lossy().into_owned())
    };
    match e.code().0 as u32 {
        0xC00D36C4 | 0xC00D36C3 | 0xC00D36B4 | 0xC00D36E6 => format!(
            "Windows cannot play the sound of {name}: it is not a kind of file Windows can read, or it is damaged."
        ),
        0x80070002 | 0x80070003 => format!("{name} could not be found."),
        // Network failures: Suno's link has expired, or the connection dropped.
        0x80072EE7 | 0x80072EFD | 0x80072EE2 | 0x80190193 | 0x80190194 | 0xC00D0FD2 => {
            format!("{name} could not be reached. Check your internet connection, then try again.")
        }
        _ => format!(
            "Windows could not play {name}: {}",
            e.message().trim().trim_end_matches('.')
        ),
    }
}

unsafe fn pcm_at(rate: u32, channels: u32) -> windows::core::Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
        t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, rate)?;
        t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, channels)?;
        t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 2 * channels)?;
        t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 2 * channels * rate)?;
        t.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
        Ok(t)
    }
}

/// One sample from `stream`: its time in seconds, or None at the end.
unsafe fn next(
    r: &IMFSourceReader,
    stream: u32,
) -> windows::core::Result<Option<(f64, IMFSample)>> {
    unsafe {
        loop {
            let mut flags = 0u32;
            let mut stamp = 0i64;
            let mut sample = None;
            r.ReadSample(
                stream,
                0,
                None,
                Some(&mut flags),
                Some(&mut stamp),
                Some(&mut sample),
            )?;
            if let Some(s) = sample {
                return Ok(Some((stamp as f64 / HNS, s)));
            }
            if flags & EOS != 0 {
                return Ok(None);
            }
            // A gap in the stream: read on.
        }
    }
}

/// How long the source is, in seconds, or nought if it does not say.
unsafe fn secs_of(r: &IMFSourceReader) -> f64 {
    unsafe {
        r.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)
            .ok()
            .and_then(|p| u64::try_from(&p).ok())
            .map_or(0.0, |d| d as f64 / HNS)
    }
}

fn reader_of(source: &str) -> Result<IMFSourceReader, String> {
    unsafe {
        MFCreateSourceReaderFromURL(&HSTRING::from(source), None).map_err(|e| unreadable(e, source))
    }
}

/// `source` opened, to read from.
pub struct Opened(IMFSourceReader);

/// Opens `source`, a file or a web address, and says how long it plays, in
/// seconds; nought if it does not say. The same reader then plays it, as a
/// web address opened a second time costs a second trip to the server
/// (milestone 2 test, 3: "this took maybe half a second").
pub fn open(source: &str) -> Result<(Opened, f64), String> {
    let r = reader_of(source)?;
    let secs = unsafe { secs_of(&r) };
    Ok((Opened(r), secs))
}

/// The sound of `source` from `from` seconds to the end, as 16-bit samples
/// at `rate` with `channels`, each piece handed over with the time it starts
/// at. Seeking lands near `from`, not on it. False if `stop` was set.
/// `opened`: `source` already opened, used instead of opening it again.
pub fn sound_from(
    opened: Option<Opened>,
    source: &str,
    from: f64,
    rate: u32,
    channels: u32,
    stop: &AtomicBool,
    take: &mut Take,
) -> Result<bool, String> {
    let fail = |e| unreadable(e, source);
    unsafe {
        let r = match opened {
            Some(Opened(r)) => r,
            None => reader_of(source)?,
        };
        r.SetStreamSelection(ALL, false).map_err(fail)?;
        if r.SetStreamSelection(AUDIO, true).is_err() {
            return Err("It has no sound to play.".into());
        }
        r.SetCurrentMediaType(AUDIO, None, &pcm_at(rate, channels).map_err(fail)?)
            .map_err(fail)?;
        if from > 0.0 {
            r.SetCurrentPosition(
                &GUID::zeroed(),
                &windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from(
                    (from * HNS) as i64,
                ),
            )
            .map_err(fail)?;
        }
        let mut piece: Vec<i16> = Vec::new();
        while let Some((at, sample)) = next(&r, AUDIO).map_err(fail)? {
            if stop.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let buf = sample.ConvertToContiguousBuffer().map_err(fail)?;
            let mut p = std::ptr::null_mut();
            let mut len = 0u32;
            buf.Lock(&mut p, None, Some(&mut len)).map_err(fail)?;
            let bytes = std::slice::from_raw_parts(p, len as usize);
            piece.clear();
            piece.extend(
                bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| i16::from_le_bytes(*b)),
            );
            let _ = buf.Unlock();
            take(at, &piece)?;
        }
        Ok(true)
    }
}
