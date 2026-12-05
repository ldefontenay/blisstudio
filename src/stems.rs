//! The stems BlisStudio has made, by the song they came from, so that they
//! can be downloaded into a folder together, and left out of My songs
//! (log entry 17, Q1: "I don't want stems cluttering the song list").
//!
//! Suno sends a stem as an ordinary song, titled such as "Night - Vocals",
//! with nothing to say it is a stem (checked 5 December 2026), so the ones
//! made here are remembered here: in `stems.json` in BlisStudio's local
//! folder. Stems made on suno.com are not known, and stay in My songs.

use std::collections::HashSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One stem: its song ID, its part, such as "vocals", and its take, 1 or 2.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stem {
    pub id: String,
    pub part: String,
    pub take: u32,
}

/// The stems of one song, under the name the list gives it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Set {
    pub parent: String,
    pub name: String,
    pub stems: Vec<Stem>,
}

fn store() -> PathBuf {
    crate::config::local_dir().join("stems.json")
}

fn read() -> Vec<Set> {
    serde_json::from_str(&std::fs::read_to_string(store()).unwrap_or_default()).unwrap_or_default()
}

/// The finished stems of an `audio-stems-retrieve` answer.
pub fn from_group(parent: &str, name: &str, group: &Value) -> Set {
    let stems = group["stems"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["status"].as_str() == Some("complete"))
        .filter_map(|s| {
            Some(Stem {
                id: s["audio_id"]
                    .as_str()
                    .filter(|t| !t.is_empty())?
                    .to_string(),
                part: s["name"].as_str().unwrap_or("stem").to_string(),
                take: s["take"].as_u64().unwrap_or(1) as u32,
            })
        })
        .collect();
    Set {
        parent: parent.to_string(),
        name: name.to_string(),
        stems,
    }
}

/// Kept, with any stems of the same song made before. Nothing is said if
/// it cannot be kept: the stems then show in My songs, as on suno.com.
pub fn record(set: &Set) {
    let mut all = read();
    match all.iter_mut().find(|s| s.parent == set.parent) {
        Some(old) => {
            old.name = set.name.clone();
            for stem in &set.stems {
                if !old.stems.iter().any(|s| s.id == stem.id) {
                    old.stems.push(stem.clone());
                }
            }
        }
        None => all.push(set.clone()),
    }
    let file = store();
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(&all) {
        let _ = std::fs::write(file, text);
    }
}

/// The stems BlisStudio made of the song `parent`, if any.
pub fn of(parent: &str) -> Option<Set> {
    read().into_iter().find(|s| s.parent == parent)
}

/// Every stem BlisStudio has made, by song ID.
pub fn all_ids() -> HashSet<String> {
    read()
        .into_iter()
        .flat_map(|s| s.stems.into_iter().map(|t| t.id))
        .collect()
}

/// A part as words: "vocals" as "Vocals", "backing_vocals" as "Backing
/// vocals", "fx" as "FX".
pub fn part_name(part: &str) -> String {
    let words = part.replace('_', " ");
    if words.len() <= 2 {
        return words.to_uppercase();
    }
    let mut c = words.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// The file's name, without its ending: "Night - Vocals, take 1", or
/// without the take when there is only one.
pub fn file_title(name: &str, stem: &Stem, takes: bool) -> String {
    let part = part_name(&stem.part);
    if takes {
        format!("{name} - {part}, take {}", stem.take)
    } else {
        format!("{name} - {part}")
    }
}

/// The parts in words, such as "vocals and instrumental, two takes of each".
pub fn parts_words(set: &Set) -> String {
    let mut parts: Vec<String> = Vec::new();
    for s in &set.stems {
        let p = part_name(&s.part).to_lowercase();
        if !parts.contains(&p) {
            parts.push(p);
        }
    }
    let list = match parts.len() {
        0 => String::new(),
        1 => parts[0].clone(),
        n => format!("{} and {}", parts[..n - 1].join(", "), parts[n - 1]),
    };
    if set.stems.iter().any(|s| s.take > 1) {
        format!("{list}, two takes of each")
    } else {
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_group_becomes_named_stems() {
        // As audio-stems-retrieve answered, 3 December 2026.
        let g = json!({ "status": "complete", "stems": [
            { "name": "vocals", "audio_id": "v1", "take": 1, "status": "complete" },
            { "name": "instrumental", "audio_id": "i1", "take": 1, "status": "complete" },
            { "name": "vocals", "audio_id": "v2", "take": 2, "status": "complete" },
            { "name": "backing_vocals", "audio_id": "", "take": 2, "status": "error" },
        ]});
        let set = from_group("p", "Night", &g);
        assert_eq!(set.stems.len(), 3);
        assert_eq!(
            parts_words(&set),
            "vocals and instrumental, two takes of each"
        );
        assert_eq!(
            file_title("Night", &set.stems[2], true),
            "Night - Vocals, take 2"
        );
        assert_eq!(
            file_title("Night", &set.stems[1], false),
            "Night - Instrumental"
        );
        assert_eq!(part_name("backing_vocals"), "Backing vocals");
        assert_eq!(part_name("fx"), "FX");
    }
}
