//! Suno's tools, called by name, with their replies read into plain types.
//!
//! The shapes are those phase 0 saw (log entry 1, `docs\suno-tools.json`).
//! Reading is forgiving: a missing field becomes empty or zero, so a new or
//! renamed field on Suno's side degrades one detail and not the whole list.

use serde_json::{Value, json};

use crate::error::Result;
use crate::mcp::Client;

/// The most songs one `library-list` call returns.
pub const PAGE: u32 = 50;

/// The plan and credits, from `account-usage`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Usage {
    pub plan: String,
    pub period: String,
    pub credits: i64,
    pub monthly_limit: i64,
    pub monthly_usage: i64,
    pub download_credits: i64,
    pub visuals_credits: i64,
    /// An ISO date and time, as Suno gives it.
    pub renews_on: String,
    pub models: Vec<String>,
}

/// Who is signed in, from `account-me`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Me {
    pub display_name: String,
    pub handle: String,
    pub profile_url: String,
}

/// One song in a library list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub status: String,
    pub visibility: String,
    pub created_at: String,
    pub style: String,
    pub description: String,
    pub lyrics: String,
    pub model: String,
    /// Seconds; zero if Suno did not say.
    pub duration: f64,
    pub liked: bool,
    pub play_count: i64,
    pub like_count: i64,
    /// The song's page on suno.com, for when it cannot be streamed.
    pub song_url: String,
}

/// One page of songs, and where the next begins.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    pub songs: Vec<Song>,
    pub next_cursor: Option<String>,
}

pub async fn usage(client: &Client) -> Result<Usage> {
    Ok(parse_usage(
        &client.call_tool("account-usage", json!({})).await?,
    ))
}

pub async fn me(client: &Client) -> Result<Me> {
    Ok(parse_me(&client.call_tool("account-me", json!({})).await?))
}

/// The page on suno.com where more credits are bought.
pub async fn upgrade_url(client: &Client) -> Result<String> {
    let v = client.call_tool("account-upgrade", json!({})).await?;
    Ok(text(&v["url"]).if_empty("https://suno.com/account"))
}

/// A page of the user's own songs, newest first.
pub async fn library(client: &Client, cursor: Option<&str>) -> Result<Page> {
    let mut args = json!({ "limit": PAGE });
    if let Some(c) = cursor {
        args["cursor"] = json!(c);
    }
    Ok(parse_page(&client.call_tool("library-list", args).await?))
}

pub fn parse_usage(v: &Value) -> Usage {
    let a = &v["suno_account"];
    Usage {
        plan: text(&a["plan"]["name"]),
        period: text(&a["plan"]["period"]),
        credits: num(&a["credits_remaining"]),
        monthly_limit: num(&a["monthly_limit"]),
        monthly_usage: num(&a["monthly_usage"]),
        download_credits: num(&a["download_credits_remaining"]),
        visuals_credits: num(&a["visuals_credits_remaining"]),
        renews_on: text(&a["renews_on"]),
        models: v["allowed_models"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
    }
}

pub fn parse_me(v: &Value) -> Me {
    Me {
        display_name: text(&v["display_name"]),
        handle: text(&v["handle"]),
        profile_url: text(&v["profile_url"]),
    }
}

pub fn parse_page(v: &Value) -> Page {
    Page {
        songs: v["items"]
            .as_array()
            .into_iter()
            .flatten()
            .map(parse_song)
            .collect(),
        next_cursor: v["next_cursor"]
            .as_str()
            .filter(|c| !c.is_empty())
            .map(str::to_string),
    }
}

pub fn parse_song(v: &Value) -> Song {
    let m = &v["metadata"];
    Song {
        id: text(&v["id"]),
        title: text(&v["title"]),
        status: text(&v["status"]),
        visibility: text(&v["visibility"]),
        created_at: text(&v["created_at"]),
        style: text(&m["style"]),
        description: text(&m["description"]),
        lyrics: text(&m["lyrics"]),
        model: text(&m["model"]),
        duration: m["duration"].as_f64().unwrap_or(0.0),
        liked: v["liked"].as_bool().unwrap_or(false),
        play_count: num(&v["play_count"]),
        like_count: num(&v["like_count"]),
        song_url: text(&v["song_url"]),
    }
}

impl Usage {
    /// One line for the Status box and the announcement.
    pub fn summary(&self) -> String {
        let plan = if self.plan.is_empty() {
            "Your plan".to_string()
        } else {
            self.plan.clone()
        };
        let renews = date(&self.renews_on);
        let mut s = format!(
            "{plan}: {} of {} credits left, {} download credits, {} Visuals credits.",
            self.credits, self.monthly_limit, self.download_credits, self.visuals_credits
        );
        if !renews.is_empty() {
            s.push_str(&format!(" Renews on {renews}."));
        }
        s
    }
}

impl Song {
    /// How the song reads in the list: title first, as a screen reader user
    /// arrows down it, then what tells songs of the same title apart.
    /// `version` is the song's number among its neighbours of the same
    /// title, as [`list_texts`] works it out.
    pub fn list_text(&self, version: Option<usize>) -> String {
        let mut title = match self.title.trim() {
            "" => "Untitled".to_string(),
            t => t.to_string(),
        };
        if let Some(v) = version {
            title.push_str(&format!(" v{v}"));
        }
        let mut parts = vec![title];
        if !self.style.is_empty() {
            parts.push(first_words(&self.style, 8));
        }
        if self.duration > 0.0 {
            parts.push(minutes(self.duration));
        }
        let d = date(&self.created_at);
        if !d.is_empty() {
            parts.push(d);
        }
        match self.status.as_str() {
            "complete" | "" => {}
            "streaming" => parts.push("still being made, can be heard".into()),
            "submitted" | "queued" => parts.push("still being made".into()),
            "error" => parts.push("failed".into()),
            other => parts.push(other.to_string()),
        }
        if self.liked {
            parts.push("liked".into());
        }
        parts.join(", ")
    }
}

/// How each song in a list reads. Suno makes two songs at a time with one
/// title, so they sit side by side; telling them apart by their length was
/// clumsy to listen to (log entry 2, Q2), so each song in a run of the same
/// title gets "v1", "v2" and so on after it. v1 is the oldest, which in a
/// list of newest first is the last of the run.
pub fn list_texts(songs: &[Song]) -> Vec<String> {
    let key = |s: &Song| s.title.trim().to_lowercase();
    let mut out = Vec::with_capacity(songs.len());
    let mut i = 0;
    while i < songs.len() {
        let mut end = i + 1;
        while end < songs.len() && key(&songs[end]) == key(&songs[i]) {
            end += 1;
        }
        let run = end - i;
        for (n, song) in songs[i..end].iter().enumerate() {
            out.push(song.list_text((run > 1).then_some(run - n)));
        }
        i = end;
    }
    out
}

/// "3 minutes 5 seconds", or "55 seconds".
pub fn minutes(seconds: f64) -> String {
    let total = seconds.round() as i64;
    let (m, s) = (total / 60, total % 60);
    let unit = |n: i64, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
    match (m, s) {
        (0, s) => unit(s, "second"),
        (m, 0) => unit(m, "minute"),
        (m, s) => format!("{} {}", unit(m, "minute"), unit(s, "second")),
    }
}

/// "16 November 2026" from an ISO date and time; empty if it cannot be read.
pub fn date(iso: &str) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let mut it = iso.get(..10).unwrap_or("").split('-');
    let (Some(y), Some(m), Some(d)) = (it.next(), it.next(), it.next()) else {
        return String::new();
    };
    match (y.parse::<u32>(), m.parse::<usize>(), d.parse::<u32>()) {
        (Ok(y), Ok(m @ 1..=12), Ok(d)) => format!("{d} {} {y}", MONTHS[m - 1]),
        _ => String::new(),
    }
}

/// The first `n` words, without the punctuation they end on: in a list
/// item, a stray full stop or comma before the next part only gets in the
/// way, and an ellipsis is either said aloud or not at all.
fn first_words(text: &str, n: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().take(n).collect();
    words
        .join(" ")
        .trim_end_matches([',', '.', ';', ':', '-'])
        .to_string()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn num(v: &Value) -> i64 {
    v.as_i64()
        .or_else(|| v.as_f64().map(|f| f as i64))
        .unwrap_or(0)
}

trait IfEmpty {
    fn if_empty(self, other: &str) -> String;
}

impl IfEmpty for String {
    fn if_empty(self, other: &str) -> String {
        if self.is_empty() {
            other.to_string()
        } else {
            self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_reads_as_phase_0_saw_it() {
        let v = json!({
            "allowed_models": ["v6-mini", "v6"],
            "suno_account": {
                "credits_remaining": 2490, "download_credits_remaining": 26, "monthly_limit": 2500,
                "monthly_usage": 10, "plan": { "name": "Pro Plan", "period": "month" },
                "renews_on": "2026-12-28T01:15:15Z", "visuals_credits_remaining": 225
            }
        });
        let u = parse_usage(&v);
        assert_eq!(u.models, ["v6-mini", "v6"]);
        assert_eq!(
            u.summary(),
            "Pro Plan: 2490 of 2500 credits left, 26 download credits, 225 Visuals credits. Renews on 28 December 2026."
        );
    }

    #[test]
    fn a_song_reads_title_first() {
        let v = json!({
            "id": "x", "title": "Save a Little Room", "status": "complete", "liked": true,
            "created_at": "2026-11-16T20:31:01.512Z",
            "metadata": { "style": "warm acoustic folk, fingerpicked guitar, soft harmonies, brushed drums", "duration": 185.4 }
        });
        assert_eq!(
            parse_song(&v).list_text(None),
            "Save a Little Room, warm acoustic folk, fingerpicked guitar, soft harmonies, brushed, 3 minutes 5 seconds, 16 November 2026, liked"
        );
    }

    #[test]
    fn missing_fields_do_not_break_a_song() {
        let s = parse_song(&json!({ "id": "y", "status": "submitted" }));
        assert_eq!(s.list_text(None), "Untitled, still being made");
        assert_eq!(
            parse_page(&json!({ "items": [], "next_cursor": "" })).next_cursor,
            None
        );
    }

    #[test]
    fn songs_of_one_title_side_by_side_are_numbered_oldest_first() {
        let song = |t: &str| Song {
            title: t.into(),
            ..Default::default()
        };
        let texts = list_texts(&[
            song("Bubu"),
            song("bubu "),
            song("Rain"),
            song("Bubu"),
            song("Sun"),
            song("Sun"),
            song("Sun"),
        ]);
        assert_eq!(
            texts,
            [
                "Bubu v2", "bubu v1", "Rain", "Bubu", "Sun v3", "Sun v2", "Sun v1"
            ]
        );
    }

    #[test]
    fn times_and_dates() {
        assert_eq!(minutes(55.96), "56 seconds");
        assert_eq!(minutes(60.0), "1 minute");
        assert_eq!(minutes(121.0), "2 minutes 1 second");
        assert_eq!(date("2026-01-02T00:00:00Z"), "2 January 2026");
        assert_eq!(date("soon"), "");
    }
}
