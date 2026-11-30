//! The songs BlisStudio has downloaded, and where it put them, so that a
//! song plays from its file: at once, and without the internet (milestone 2c
//! test: "Just say that the song now plays using the local copy").
//!
//! Kept in `copies.txt` in BlisStudio's local folder, one song a line: its
//! ID, a tab, and the file. A file moved or deleted since is simply not
//! used, and the song streams from Suno's link as before.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn store() -> PathBuf {
    crate::config::local_dir().join("copies.txt")
}

fn read() -> HashMap<String, PathBuf> {
    parse(&std::fs::read_to_string(store()).unwrap_or_default())
}

fn parse(text: &str) -> HashMap<String, PathBuf> {
    text.lines()
        .filter_map(|l| l.split_once('\t'))
        .filter(|(id, path)| !id.is_empty() && !path.is_empty())
        .map(|(id, path)| (id.to_string(), PathBuf::from(path)))
        .collect()
}

fn write(copies: &HashMap<String, PathBuf>) -> String {
    let mut lines: Vec<String> = copies
        .iter()
        .map(|(id, p)| format!("{id}\t{}", p.display()))
        .collect();
    lines.sort();
    lines.join("\n") + "\n"
}

/// The song `id` is now in `path`. Nothing is said if this cannot be kept:
/// the song then streams, as before.
pub fn record(id: &str, path: &Path) {
    let mut copies = read();
    copies.insert(id.to_string(), path.to_path_buf());
    let file = store();
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, write(&copies));
}

/// The song's file, if BlisStudio downloaded it and it is still there.
pub fn find(id: &str) -> Option<PathBuf> {
    read().remove(id).filter(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_survive_being_written_and_read() {
        let mut m = HashMap::new();
        m.insert(
            "a-1".to_string(),
            PathBuf::from(r"C:\Music\BlisStudio\Rain v2.mp3"),
        );
        m.insert(
            "b-2".to_string(),
            PathBuf::from(r"C:\Music\BlisStudio\Sun.mp3"),
        );
        assert_eq!(parse(&write(&m)), m);
        assert!(parse("no tab here\n\t\nx\t\n").is_empty());
    }
}
