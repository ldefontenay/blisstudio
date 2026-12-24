//! What each kind of song cost last time, so the windows can say what the
//! next will probably take (log entry 27, item 30). Suno lets apps ask what
//! is left, not what a song will cost, so it is measured: what was left
//! before, less what is left once the songs are made.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How many things that cost credits are being made now.
static MAKING: AtomicUsize = AtomicUsize::new(0);
/// How many have begun, to tell whether another began meanwhile.
static BEGUN: AtomicUsize = AtomicUsize::new(0);

fn path() -> PathBuf {
    crate::config::local_dir().join("costs.json")
}

fn all() -> BTreeMap<String, i64> {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// What `tool` cost last time, if it has been measured.
pub fn last(tool: &str) -> Option<i64> {
    all().get(tool).copied().filter(|&n| n > 0)
}

/// One thing being made, from before it is asked for until it is dropped.
/// Its cost is known only if nothing else was being made meanwhile.
pub struct Measure {
    alone: bool,
    number: usize,
}

impl Measure {
    pub fn begin() -> Measure {
        let alone = MAKING.fetch_add(1, Ordering::SeqCst) == 0;
        let number = BEGUN.fetch_add(1, Ordering::SeqCst) + 1;
        Measure { alone, number }
    }

    /// `tool` is done, with `before` credits before and `after` now.
    pub fn end(&self, tool: &str, before: i64, after: i64) {
        if !self.alone || BEGUN.load(Ordering::SeqCst) != self.number || before <= after {
            return;
        }
        let mut costs = all();
        costs.insert(tool.to_string(), before - after);
        if let Ok(text) = serde_json::to_string_pretty(&costs) {
            let _ = std::fs::create_dir_all(crate::config::local_dir());
            let _ = crate::config::write_atomically(&path(), text.as_bytes());
        }
    }
}

impl Drop for Measure {
    fn drop(&mut self) {
        MAKING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The end of "Two songs, ...": what they probably cost, and what is left.
/// `known`: what the last one like it took.
pub fn words(known: Option<i64>, left: Option<i64>) -> String {
    let cost = match known {
        Some(n) => format!("{n} song credits last time"),
        None => "usually 10 song credits".to_string(),
    };
    match left {
        Some(n) if n < known.unwrap_or(10) => {
            format!("{cost}; you have {n}, which may not be enough.")
        }
        Some(n) => format!("{cost}; you have {n}."),
        None => format!("{cost}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cost_is_said_with_what_is_left() {
        assert_eq!(
            words(None, Some(2380)),
            "usually 10 song credits; you have 2380."
        );
        assert_eq!(
            words(Some(20), Some(15)),
            "20 song credits last time; you have 15, which may not be enough."
        );
        assert_eq!(words(Some(20), None), "20 song credits last time.");
    }
}
