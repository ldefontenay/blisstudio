//! Whether a newer BlisStudio has come out on GitHub, and installing it from
//! Help, Check for a newer version (log entry 22, from entry 21, Q1).
//!
//! From VidFetch's `newer.rs` (same author, MIT), with reqwest in place of
//! its own HTTP. The new blisstudio.exe is checked against the SHA-256
//! GitHub publishes for it. The running program is moved aside, which
//! Windows allows, the new one put in its place, and BlisStudio starts it.
//! The old copy is deleted when the new one starts.

use std::path::{Path, PathBuf};

/// The newest finished release, and the newest of all, test versions included.
const LATEST: &str = "https://api.github.com/repos/ldefontenay/blisstudio/releases/latest";
const NEWEST: &str = "https://api.github.com/repos/ldefontenay/blisstudio/releases?per_page=1";
/// The argument BlisStudio is started with after updating itself.
pub const UPDATED: &str = "--updated";

/// A release: its tag, such as "v0.2.0-beta.1", and its blisstudio.exe
/// with that file's SHA-256, if GitHub gives them.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub tag: String,
    exe: Option<(String, String)>,
}

fn client() -> Result<reqwest::Client, String> {
    crate::http_client().map_err(|e| e.to_string())
}

/// The newest release; None if there is none. Test versions count only
/// with `betas` (log entry 27, item 35).
pub async fn latest(betas: bool) -> Result<Option<Release>, String> {
    let answer = client()?
        .get(if betas { NEWEST } else { LATEST })
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("GitHub could not be reached: {e}"))?;
    if answer.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let v: serde_json::Value = answer
        .error_for_status()
        .map_err(|e| format!("GitHub refused: {e}"))?
        .json()
        .await
        .map_err(|e| format!("GitHub's answer: {e}"))?;
    Ok(release_of(if betas { &v[0] } else { &v }))
}

fn release_of(v: &serde_json::Value) -> Option<Release> {
    let tag = v["tag_name"].as_str()?.to_string();
    let exe = v["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["name"].as_str() == Some("blisstudio.exe"))
        .and_then(|a| {
            let url = a["browser_download_url"].as_str()?;
            let sum = a["digest"].as_str()?.strip_prefix("sha256:")?;
            Some((url.to_string(), sum.to_ascii_lowercase()))
        });
    Some(Release { tag, exe })
}

/// The copy moved aside while the new one takes its place.
fn old_copy(exe: &Path) -> PathBuf {
    exe.with_file_name("blisstudio.old.exe")
}

/// Fetches `release`'s blisstudio.exe, checks it, and puts it where this
/// one is; the path to start. This one goes on running, moved aside.
pub async fn install(release: &Release) -> Result<PathBuf, String> {
    let exe =
        std::env::current_exe().map_err(|e| format!("BlisStudio could not find itself: {e}"))?;
    install_at(release, &exe).await
}

/// `install`, in place of `exe`.
async fn install_at(release: &Release, exe: &Path) -> Result<PathBuf, String> {
    use sha2::Digest;
    let Some((url, sum)) = &release.exe else {
        return Err(format!(
            "GitHub does not list a checked blisstudio.exe for {}, so BlisStudio will not install it",
            release.tag
        ));
    };
    let data = client()?
        .get(url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("it could not be fetched: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("it could not be fetched: {e}"))?;
    let got: String = sha2::Sha256::digest(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if got != *sum || !data.starts_with(b"MZ") {
        return Err(
            "the file that came does not match the one GitHub lists, so it was not installed"
                .into(),
        );
    }
    let fresh = exe.with_file_name("blisstudio.new.exe");
    let old = old_copy(exe);
    let cannot = |e: std::io::Error| {
        format!(
            "BlisStudio could not replace itself in {}: {e}",
            exe.parent().unwrap_or(Path::new("")).display()
        )
    };
    std::fs::write(&fresh, &data).map_err(cannot)?;
    let _ = std::fs::remove_file(&old);
    if let Err(e) = std::fs::rename(exe, &old) {
        let _ = std::fs::remove_file(&fresh);
        return Err(cannot(e));
    }
    if let Err(e) = std::fs::rename(&fresh, exe) {
        // Put back as it was.
        let _ = std::fs::rename(&old, exe);
        let _ = std::fs::remove_file(&fresh);
        return Err(cannot(e));
    }
    Ok(exe.to_path_buf())
}

/// Starts the new copy, which waits for this one to close.
pub fn restart(exe: &Path) -> Result<(), String> {
    std::process::Command::new(exe)
        .arg(UPDATED)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("the new BlisStudio would not start: {e}"))
}

/// The copy an update moved aside, deleted once it has closed.
pub fn tidy_after_update() {
    if let Ok(exe) = std::env::current_exe() {
        let old = old_copy(&exe);
        for _ in 0..20 {
            if !old.exists() || std::fs::remove_file(&old).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    }
}

/// 1.2.3 as numbers, and which beta: a release is later than all its betas.
fn rank(version: &str) -> (Vec<u64>, u64) {
    let version = version.trim().trim_start_matches(['v', 'V']);
    let (main, beta) = match version.split_once('-') {
        Some((main, beta)) => {
            let n = beta
                .rsplit('.')
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
            (main, n)
        }
        None => (version, u64::MAX),
    };
    let mut numbers: Vec<u64> = main.split('.').map(|n| n.parse().unwrap_or(0)).collect();
    numbers.resize(3, 0);
    (numbers, beta)
}

pub fn is_newer(tag: &str, mine: &str) -> bool {
    rank(tag) > rank(mine)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_release_and_its_checked_exe() {
        let v = serde_json::json!({
            "tag_name": "v0.2.0-beta.1",
            "assets": [
                { "name": "blisstudio.zip", "browser_download_url": "https://github.com/x/blisstudio.zip",
                  "digest": "sha256:AA" },
                { "name": "blisstudio.exe", "browser_download_url": "https://github.com/x/blisstudio.exe",
                  "digest": "sha256:86C5E8" }
            ]
        });
        let r = release_of(&v).unwrap();
        assert_eq!(r.tag, "v0.2.0-beta.1");
        assert_eq!(
            r.exe,
            Some((
                "https://github.com/x/blisstudio.exe".into(),
                "86c5e8".into()
            ))
        );
        // No checksum: nothing to check it against, so nothing to install.
        let bare = serde_json::json!({ "tag_name": "v1.0.0", "assets": [
            { "name": "blisstudio.exe", "browser_download_url": "https://github.com/x/blisstudio.exe" } ] });
        assert_eq!(release_of(&bare).unwrap().exe, None);
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(is_newer("v0.7.0-beta.2", "0.7.0-beta.1"));
        assert!(is_newer("v0.7.0-beta.10", "0.7.0-beta.9"));
        assert!(is_newer("v0.7.0", "0.7.0-beta.9"));
        assert!(is_newer("v0.10.0-beta.1", "0.9.0"));
        assert!(is_newer("v1.0.0", "0.1.0-beta.2"));
        assert!(!is_newer("v0.7.0-beta.1", "0.7.0-beta.1"));
        assert!(!is_newer("v0.6.0", "0.7.0-beta.1"));
    }
}
