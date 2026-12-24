//! Suno's tools, called by name, with their replies read into plain types.
//!
//! The shapes are those phase 0 saw (log entry 1, `docs\suno-tools.json`).
//! Reading is forgiving: a missing field becomes empty or zero, so a new or
//! renamed field on Suno's side degrades one detail and not the whole list.

use std::collections::HashSet;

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
    /// Why Suno could not make it, in Suno's words, if it failed.
    pub error: String,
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
    /// Someone else's song, in Discover: its creator's handle and name.
    /// Empty for the user's own. A creator in Discover is a row whose
    /// status is "creator", and a playlist of anyone's "public-playlist".
    pub handle: String,
    pub creator: String,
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

/// Which songs the list shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    /// The user's own songs, newest first.
    Mine,
    Liked,
    /// Songs downloaded once, which BlisStudio can play (log entry 1).
    Downloaded,
    /// A playlist: its ID and name.
    Playlist(String, String),
    /// A workspace: its ID and name.
    Workspace(String, String),
    /// Songs whose title or style holds these words.
    Search(String),
    /// What is in the trash on suno.com: songs, and playlists, which read
    /// as songs whose status is "playlist". Read from suno.com's own page,
    /// as Suno gives apps no way to list it (log entry 9, Q2).
    Trash,
    /// A page of suno.com, for Discover: its path from "/", and its name.
    /// "following" is the creators the user follows.
    Web(String, String),
}

impl View {
    /// What the list is, for its label and for what is said: "Liked songs".
    pub fn name(&self) -> String {
        match self {
            View::Mine => "My songs".into(),
            View::Liked => "Liked songs".into(),
            View::Downloaded => "Downloaded songs".into(),
            View::Playlist(_, n) => format!("{n} (playlist)"),
            View::Workspace(_, n) => format!("{n} (workspace)"),
            View::Search(q) => format!("Songs found for {q}"),
            View::Trash => "Trash".into(),
            View::Web(_, n) => n.clone(),
        }
    }
}

/// A page of the songs in `view`, newest first.
pub async fn songs(client: &Client, view: &View, cursor: Option<&str>) -> Result<Page> {
    let mut args = json!({ "limit": PAGE });
    let tool = match view {
        View::Mine => "library-list",
        View::Liked => "library-liked",
        View::Downloaded => {
            args["downloaded"] = json!(true);
            "library-list"
        }
        View::Playlist(id, _) => {
            args["id"] = json!(id);
            "playlists-list-clips"
        }
        View::Workspace(id, _) => {
            args["workspace_id"] = json!(id);
            "library-list"
        }
        View::Search(q) => {
            args["query"] = json!(q);
            "library-search"
        }
        View::Trash | View::Web(..) => return Ok(Page::default()),
    };
    if let Some(c) = cursor {
        args["cursor"] = json!(c);
    }
    Ok(parse_page(&client.call_tool(tool, args).await?))
}

/// A playlist or a workspace, as the Show tree lists it.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Group {
    pub id: String,
    pub name: String,
    pub count: i64,
    /// A playlist anyone can see, as Suno says; workspaces are never public.
    pub public: bool,
}

/// A line of a song's lyrics, and when it starts being sung, in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub at: f64,
    pub text: String,
}

/// The lines of `audio-lyrics-alignment`'s answer. Its `words` are pieces
/// of words, such as " BlisS", "t", "ud", with the line breaks inside them
/// ("o.\nI"), each with its `start_s` (log entry 17). A line starts when
/// the piece holding its first letters does. Section names such as
/// "[Chorus]" are left out.
pub fn parse_lines(v: &Value) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut text = String::new();
    let mut at: Option<f64> = None;
    let finish = |text: &mut String, at: &mut Option<f64>, lines: &mut Vec<Line>| {
        let clean = without_tags(&mend(text));
        if let Some(t) = at.take()
            && !clean.is_empty()
        {
            lines.push(Line { at: t, text: clean });
        }
        text.clear();
    };
    for w in v["words"].as_array().into_iter().flatten() {
        let piece = text_of(&w["word"]);
        let start = w["start_s"].as_f64().unwrap_or(0.0);
        let mut parts = piece.split('\n').peekable();
        while let Some(part) = parts.next() {
            if !part.trim().is_empty() && at.is_none() {
                at = Some(start);
            }
            text.push_str(part);
            if parts.peek().is_some() {
                finish(&mut text, &mut at, &mut lines);
            }
        }
    }
    finish(&mut text, &mut at, &mut lines);
    lines
}

/// A string's text, without the quotes `to_string` would add.
fn text_of(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/// Text Suno sent as UTF-8 read as Latin-1, such as "Iâ€™m" for "I’m",
/// put right; other text as it is.
fn mend(text: &str) -> String {
    if text.chars().all(|c| (c as u32) < 0x100) {
        return text.to_string();
    }
    // The three-byte forms of quotes and dashes come back as these letters.
    let mut bytes = Vec::new();
    for c in text.chars() {
        let b = match c {
            '\u{20ac}' => 0x80,
            '\u{201a}' => 0x82,
            '\u{0192}' => 0x83,
            '\u{201e}' => 0x84,
            '\u{2026}' => 0x85,
            '\u{2020}' => 0x86,
            '\u{2021}' => 0x87,
            '\u{02c6}' => 0x88,
            '\u{2030}' => 0x89,
            '\u{0160}' => 0x8a,
            '\u{2039}' => 0x8b,
            '\u{0152}' => 0x8c,
            '\u{017d}' => 0x8e,
            '\u{2018}' => 0x91,
            '\u{2019}' => 0x92,
            '\u{201c}' => 0x93,
            '\u{201d}' => 0x94,
            '\u{2022}' => 0x95,
            '\u{2013}' => 0x96,
            '\u{2014}' => 0x97,
            '\u{02dc}' => 0x98,
            '\u{2122}' => 0x99,
            '\u{0161}' => 0x9a,
            '\u{203a}' => 0x9b,
            '\u{0153}' => 0x9c,
            '\u{017e}' => 0x9e,
            '\u{0178}' => 0x9f,
            c if (c as u32) < 0x100 => c as u32 as u8,
            _ => return text.to_string(),
        };
        bytes.push(b);
    }
    String::from_utf8(bytes).unwrap_or_else(|_| text.to_string())
}

/// A line without "[Chorus]" and the like, and its spaces tidied.
fn without_tags(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in text.chars() {
        match c {
            '[' => depth += 1,
            ']' if depth > 0 => depth -= 1,
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `audio-analysis`'s answer in words, for a box to read through: tempo,
/// key, length, what the models heard, and the sections.
pub fn analysis_text(name: &str, v: &Value) -> String {
    if v["status"].as_str() == Some("processing") {
        return format!(
            "Suno is still listening to {name}. Ask again in a few minutes: it keeps what it has heard."
        );
    }
    let mut out = vec![format!("{name}, as Suno's models hear it.")];
    match v["bpm"].as_f64() {
        Some(bpm) => {
            let bar = v["time_signature"]
                .as_i64()
                .map(|n| format!(", {n} beats to the bar"))
                .unwrap_or_default();
            out.push(format!("Tempo: {bpm:.0} beats a minute{bar}."));
        }
        None => out.push("Tempo: Suno could not measure it.".into()),
    }
    match v["key"].as_str().filter(|k| !k.is_empty()) {
        Some(k) => out.push(format!("Key: {k}.")),
        None => out.push("Key: Suno could not tell.".into()),
    }
    if let Some(d) = v["duration_s"].as_f64() {
        out.push(format!("Length: {}.", crate::listen::clock(d)));
    }
    let terms: Vec<String> = v["terms"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str().map(str::to_string))
        .collect();
    if !terms.is_empty() {
        out.push(format!("Heard: {}.", terms.join(", ")));
    }
    // "instrument:guitar" and the like, grouped by kind, the likely ones.
    let mut kinds: Vec<(String, Vec<String>)> = Vec::new();
    for l in v["labels"].as_array().into_iter().flatten() {
        if l["probability"].as_f64().unwrap_or(0.0) < 0.5 {
            continue;
        }
        let label = l["label"].as_str().unwrap_or_default();
        let (kind, what) = label.split_once(':').unwrap_or(("other", label));
        let what = what.replace('_', " ");
        match kinds.iter_mut().find(|(k, _)| k == kind) {
            Some((_, list)) => list.push(what),
            None => kinds.push((kind.to_string(), vec![what])),
        }
    }
    for (kind, list) in kinds {
        let mut k = kind.replace('_', " ");
        if let Some(first) = k.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        out.push(format!("{k}: {}.", list.join(", ")));
    }
    let sections: Vec<String> = v["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| {
            s["end_s"].as_f64().unwrap_or(0.0) - s["start_s"].as_f64().unwrap_or(0.0) >= 1.0
        })
        .map(|s| {
            format!(
                "{} to {}, part {}",
                crate::listen::clock(s["start_s"].as_f64().unwrap_or(0.0)),
                crate::listen::clock(s["end_s"].as_f64().unwrap_or(0.0)),
                s["label"].as_str().unwrap_or("?")
            )
        })
        .collect();
    if !sections.is_empty() {
        out.push(String::new());
        out.push(
            "Sections. Parts with the same letter hold the same music, so a letter that comes back is often the chorus:".into(),
        );
        out.extend(sections);
    }
    if out.len() <= 3 && v["status"].as_str() == Some("unavailable") {
        out.push("Suno could not analyse this song.".into());
    }
    out.join("\r\n")
}

/// The user's own suno.com voices, then those they loved, for Speech; none
/// is an empty list, as Suno gives voices only to some plans.
pub async fn voices(client: &Client) -> Result<Vec<Group>> {
    let mut out: Vec<Group> = Vec::new();
    for collection in ["own", "loved"] {
        let v = client
            .call_tool(
                "voices-list",
                json!({ "collection": collection, "limit": 100 }),
            )
            .await?;
        for g in parse_groups(&v, "voices") {
            if !out.iter().any(|o| o.id == g.id) {
                out.push(g);
            }
        }
    }
    Ok(out)
}

/// The user's custom models, their own then those shared with them, for
/// the Model boxes; none is an empty list, as only some plans have them.
pub async fn custom_models(client: &Client) -> Result<Vec<Group>> {
    let mut out: Vec<Group> = Vec::new();
    for collection in ["own", "shared"] {
        let v = client
            .call_tool(
                "custom-models-list",
                json!({ "collection": collection, "limit": 100 }),
            )
            .await?;
        for g in parse_groups(&v, "custom_models") {
            if !out.iter().any(|o| o.id == g.id) {
                out.push(g);
            }
        }
    }
    Ok(out)
}

/// The user's voices, own then loved, as the Your voices window lists them.
pub async fn voice_list(client: &Client) -> Result<Vec<crate::voices::Voice>> {
    let mut out: Vec<crate::voices::Voice> = Vec::new();
    for collection in ["own", "loved"] {
        let v = client
            .call_tool(
                "voices-list",
                json!({ "collection": collection, "limit": 100 }),
            )
            .await?;
        for g in v["voices"].as_array().into_iter().flatten() {
            let voice = crate::voices::Voice {
                id: text(&g["id"]),
                name: text(&g["name"]),
                description: text(&g["description"]),
                owned: g["is_owned"].as_bool().unwrap_or(collection == "own"),
                public: g["is_public"].as_bool().unwrap_or(false),
            };
            if !voice.id.is_empty() && !out.iter().any(|o| o.id == voice.id) {
                out.push(voice);
            }
        }
    }
    Ok(out)
}

/// The address of suno.com's page for making a voice of the user's own.
pub async fn voice_page(client: &Client) -> Result<String> {
    let v = client.call_tool("voices-start", json!({})).await?;
    Ok(text(&v["url"]))
}

/// The user's playlists, or their workspaces, every page of them.
pub async fn groups(client: &Client, playlists: bool) -> Result<Vec<Group>> {
    let (tool, key) = if playlists {
        ("playlists-list", "playlists")
    } else {
        ("workspaces-list", "workspaces")
    };
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..20 {
        let mut args = if playlists {
            json!({ "limit": PAGE })
        } else {
            json!({})
        };
        if let Some(c) = &cursor {
            args["cursor"] = json!(c);
        }
        let v = client.call_tool(tool, args).await?;
        out.extend(parse_groups(&v, key));
        cursor = v["next_cursor"]
            .as_str()
            .filter(|c| !c.is_empty())
            .map(str::to_string);
        if cursor.is_none() {
            break;
        }
    }
    Ok(out)
}

pub fn parse_groups(v: &Value, key: &str) -> Vec<Group> {
    v[key]
        .as_array()
        .into_iter()
        .flatten()
        .map(|g| Group {
            id: text(&g["id"]),
            name: text(&g["name"]),
            count: num(&g["clip_count"]),
            public: text(&g["visibility"]) == "public",
        })
        .filter(|g| !g.id.is_empty())
        .collect()
}

/// Why Suno did not add or move the song, from the list `key` of its
/// reply ("failed" or "skipped"); None if it did.
pub fn refusal(v: &Value, key: &str) -> Option<String> {
    let first = v[key].as_array()?.first()?;
    let why = ["reason", "error", "message"]
        .iter()
        .map(|k| text(&first[*k]))
        .find(|t| !t.is_empty());
    Some(why.unwrap_or_else(|| "Suno gave no reason".into()))
}

/// The ID of what was just made, at the top of the reply or under `key`.
pub fn made_id(v: &Value, key: &str) -> Option<String> {
    [&v["id"], &v[key]["id"]]
        .into_iter()
        .map(text)
        .find(|t| !t.is_empty())
}

/// Add the song to the playlist. Some(why) if Suno would not.
pub async fn add_to_playlist(
    client: &Client,
    playlist: &str,
    song: &str,
) -> Result<Option<String>> {
    let v = client
        .call_tool(
            "playlists-add-clips",
            json!({ "id": playlist, "clip_ids": [song] }),
        )
        .await?;
    Ok(refusal(&v, "failed"))
}

/// Take the song out of the playlist. It stays in the library.
pub async fn remove_from_playlist(client: &Client, playlist: &str, song: &str) -> Result<()> {
    client
        .call_tool(
            "playlists-remove-clips",
            json!({ "id": playlist, "clip_ids": [song] }),
        )
        .await
        .map(|_| ())
}

/// Publishes the song, or makes it private again: the visibility Suno now
/// gives it, and whether publishing waits for the song to be finished.
pub async fn set_visibility(client: &Client, id: &str, public: bool) -> Result<(String, bool)> {
    let visibility = if public { "public" } else { "private" };
    let v = client
        .call_tool(
            "audio-settings",
            json!({ "id": id, "visibility": visibility }),
        )
        .await?;
    Ok(parse_settings(&v))
}

pub fn parse_settings(v: &Value) -> (String, bool) {
    (
        text(&v["visibility"]),
        v["publish_pending"].as_bool().unwrap_or(false),
    )
}

/// Make a playlist, private, or a workspace, named `name`: its ID.
pub async fn make_group(client: &Client, playlist: bool, name: &str) -> Result<String> {
    let (tool, key) = if playlist {
        ("playlists-create", "playlist")
    } else {
        ("workspaces-create", "workspace")
    };
    let v = client.call_tool(tool, json!({ "name": name })).await?;
    made_id(&v, key).ok_or(crate::error::Error::Unreadable)
}

/// Put the song in the workspace, which takes it out of any other, or with
/// `into` false, take it out. Some(why) if Suno left it where it was.
pub async fn file_in_workspace(
    client: &Client,
    workspace: &str,
    song: &str,
    into: bool,
) -> Result<Option<String>> {
    let (add, remove) = if into {
        (json!([song]), json!([]))
    } else {
        (json!([]), json!([song]))
    };
    let v = client
        .call_tool(
            "workspaces-update-clips",
            json!({ "id": workspace, "add": add, "remove": remove }),
        )
        .await?;
    Ok(refusal(&v, "skipped"))
}

/// The songs a creation started: usually two.
pub fn clip_ids(v: &Value) -> Vec<String> {
    let mut ids: Vec<String> = v["clip_ids"]
        .as_array()
        .into_iter()
        .flatten()
        .map(text)
        .filter(|t| !t.is_empty())
        .collect();
    // Joining a song (`audio-full-song`) answers with the one song made.
    if ids.is_empty() && v["clips"].is_null() && !text(&v["id"]).is_empty() {
        ids = vec![text(&v["id"])];
    }
    if ids.is_empty() {
        ids = v["clips"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| text(&c["id"]))
            .filter(|t| !t.is_empty())
            .collect();
    }
    ids
}

/// Start making songs with `tool`, such as `audio-create` or
/// `audio-covers-create`: their IDs.
pub async fn create(client: &Client, tool: &str, args: Value) -> Result<Vec<String>> {
    let ids = clip_ids(&client.call_tool(tool, args).await?);
    if ids.is_empty() {
        return Err(crate::error::Error::Unreadable);
    }
    Ok(ids)
}

/// The songs, as soon as each can be heard or has failed, or after about
/// 50 seconds with some still being made.
pub async fn wait(client: &Client, ids: &[String]) -> Result<Vec<Song>> {
    let v = client
        .call_tool("audio-wait", json!({ "ids": ids, "until": "complete" }))
        .await?;
    Ok(parse_waited(&v))
}

pub fn parse_waited(v: &Value) -> Vec<Song> {
    match v["clips"].as_array() {
        Some(clips) => clips.iter().map(parse_song).collect(),
        None => vec![parse_song(v)],
    }
}

/// Whether the song is finished, or has failed, so waiting is over. A song
/// only "streaming" can be heard on suno.com, but its page may not yet
/// offer its own Play button (milestone 5 test: a new cover waited long,
/// then another song played), so it is waited for until complete.
pub fn settled(song: &Song) -> bool {
    matches!(song.status.as_str(), "complete" | "error")
}

/// What `audio-download` answered.
#[derive(Debug, Clone, PartialEq)]
pub enum Link {
    /// A signed link to the sound, good for about an hour. A secret: never
    /// shown, said or written down (CLAUDE.md).
    Ready(String),
    /// The song has never been downloaded, so a download credit is needed;
    /// how many the user has.
    NeedsCredit(i64),
}

/// A link to the song's MP3. With `spend`, a download credit is spent if one
/// is needed; without, none ever is (CLAUDE.md, constraint 6).
pub async fn link(client: &Client, id: &str, spend: bool) -> Result<Link> {
    link_as(client, id, spend, "mp3").await
}

/// As `link`, as "mp3" or "wav".
pub async fn link_as(client: &Client, id: &str, spend: bool, format: &str) -> Result<Link> {
    let v = client
        .call_tool(
            "audio-download",
            json!({ "id": id, "format": format, "confirm": spend }),
        )
        .await?;
    parse_link(&v)
}

pub fn parse_link(v: &Value) -> Result<Link> {
    match v["status"].as_str() {
        Some("requires_credit") => Ok(Link::NeedsCredit(num(&v["credits_remaining"]))),
        _ => match v["url"].as_str() {
            Some(u) if u.starts_with("https://") => Ok(Link::Ready(u.to_string())),
            _ => Err(crate::error::Error::Unreadable),
        },
    }
}

/// One song, in full: with its lyrics, which lists leave out.
pub async fn song(client: &Client, id: &str) -> Result<Song> {
    Ok(parse_song(
        &client
            .call_tool("audio-retrieve", json!({ "id": id }))
            .await?,
    ))
}

/// Changes a song's title, lyrics or the description on its suno.com
/// page: only what is given. Free.
pub async fn edit(
    client: &Client,
    id: &str,
    title: Option<&str>,
    lyrics: Option<&str>,
    caption: Option<&str>,
) -> Result<()> {
    let mut args = json!({ "id": id });
    if let Some(t) = title {
        args["title"] = json!(t);
    }
    if let Some(l) = lyrics {
        args["lyrics"] = json!(l);
    }
    if let Some(c) = caption {
        args["caption"] = json!(c);
    }
    client.call_tool("audio-edit", args).await?;
    Ok(())
}

/// Like the song, or take the like away.
pub async fn like(client: &Client, id: &str, on: bool) -> Result<()> {
    let tool = if on { "audio-like" } else { "audio-unlike" };
    client
        .call_tool(tool, json!({ "id": id }))
        .await
        .map(|_| ())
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
        // A song Suno has dropped, such as one from a MIDI file whose notes
        // failed its copyright check, comes back as an error alone, with no
        // status (log entry 16): failed, so waiting for it ends.
        status: match text(&v["status"]) {
            s if s.is_empty() && !text(&v["error"]).is_empty() => "error".into(),
            s => s,
        },
        error: text(&v["error"]),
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
        // Whose it is. The user's own handle is cleared by the window, so
        // that only someone else's song keeps one (milestone 8 test: a song
        // by someone else, added to the user's playlist, could not be
        // followed). Suno gives no display name here.
        handle: text(&v["handle"]),
        creator: String::new(),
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
    pub fn list_text(&self, version: Option<usize>, downloaded: bool) -> String {
        if let Some(t) = self.discover_text() {
            return t;
        }
        let mut title = match self.title.trim() {
            "" => "Untitled".to_string(),
            t => t.to_string(),
        };
        if let Some(v) = version {
            title.push_str(&format!(" v{v}"));
        }
        let mut parts = vec![title];
        // First, as it changes what can be done with the song (log entry
        // 27, item 18).
        match self.status.as_str() {
            "complete" | "" => {}
            "streaming" => parts.push("still being made, can be heard".into()),
            "submitted" | "queued" => parts.push("still being made".into()),
            "error" => parts.push("failed".into()),
            "playlist" => parts.push("a playlist".into()),
            other => parts.push(other.to_string()),
        }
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
        if downloaded {
            parts.push("downloaded".into());
        }
        if self.liked {
            parts.push("liked".into());
        }
        if self.visibility == "public" {
            parts.push("public".into());
        }
        parts.join(", ")
    }
}

impl Song {
    /// How a row of Discover reads: a song by someone else, "Rain, by Ana,
    /// jazz, 3 minutes, 1,204 plays"; a creator; a playlist. None for the
    /// user's own songs.
    fn discover_text(&self) -> Option<String> {
        let title = match self.title.trim() {
            "" => "Untitled".to_string(),
            t => t.to_string(),
        };
        match self.status.as_str() {
            "more" => Some("More from this page: press Enter to fetch more".to_string()),
            "creator" => {
                let mut parts = vec![title, "creator".to_string()];
                if self.play_count > 0 {
                    parts.push(plural(self.play_count, "follower"));
                }
                if self.like_count > 0 {
                    parts.push(plural(self.like_count, "song"));
                }
                if self.liked {
                    parts.push("you follow them".into());
                }
                Some(parts.join(", "))
            }
            "album" => {
                let mut parts = vec![title, "album".to_string()];
                if !self.creator.is_empty() {
                    parts.push(format!("by {}", self.creator));
                }
                if self.like_count > 0 {
                    parts.push(plural(self.like_count, "song"));
                }
                if self.duration > 0.0 {
                    parts.push(minutes(self.duration));
                }
                Some(parts.join(", "))
            }
            "genre" => Some(format!("{title}, genre")),
            "public-playlist" => {
                let mut parts = vec![title, "playlist".to_string()];
                if !self.creator.is_empty() {
                    parts.push(format!("by {}", self.creator));
                }
                if self.like_count > 0 {
                    parts.push(plural(self.like_count, "song"));
                }
                Some(parts.join(", "))
            }
            _ if !self.handle.is_empty() => {
                let by = if self.creator.is_empty() {
                    &self.handle
                } else {
                    &self.creator
                };
                let mut parts = vec![title, format!("by {by}")];
                if !self.style.is_empty() {
                    parts.push(first_words(&self.style, 8));
                }
                if self.duration > 0.0 {
                    parts.push(minutes(self.duration));
                }
                if self.play_count > 0 {
                    parts.push(plural(self.play_count, "play"));
                }
                if self.liked {
                    parts.push("liked".into());
                }
                Some(parts.join(", "))
            }
            _ => None,
        }
    }

    /// Everything known about the song, one thing to a line, for the Song
    /// details window, where the arrow keys read it.
    pub fn details(&self) -> String {
        let seen = match self.visibility.as_str() {
            "public" => "everyone: it is published".to_string(),
            "private" => "only you".to_string(),
            other => other.to_string(),
        };
        let length = if self.duration > 0.0 {
            minutes(self.duration)
        } else {
            String::new()
        };
        let by = match (self.creator.is_empty(), self.handle.is_empty()) {
            (_, true) => String::new(),
            (true, false) => format!("@{}", self.handle),
            (false, false) => format!("{} (@{})", self.creator, self.handle),
        };
        let fields = [
            ("By", by),
            ("Style", self.style.clone()),
            ("Length", length),
            ("Made on", date(&self.created_at)),
            ("Model", self.model.clone()),
            ("Seen by", seen),
            ("Played", plural(self.play_count, "time")),
            (
                "Liked by",
                plural(self.like_count, "person").replace("persons", "people"),
            ),
        ];
        let mut lines = vec![title_of(self)];
        for (label, value) in fields {
            if !value.trim().is_empty() {
                lines.push(format!("{label}: {}", value.trim()));
            }
        }
        if self.liked {
            lines.push("You like it.".into());
        }
        if !self.description.trim().is_empty() {
            lines.push(format!("Description: {}", self.description.trim()));
        }
        if !self.lyrics.trim().is_empty() {
            lines.push(String::new());
            lines.push("Lyrics:".into());
            lines.push(self.lyrics.trim().to_string());
        }
        lines.join("\n")
    }
}

/// The song's title, as it is said: "the untitled song" when it has none.
pub fn title_of(song: &Song) -> String {
    match song.title.trim() {
        "" => "the untitled song".to_string(),
        t => t.to_string(),
    }
}

fn plural(n: i64, one: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {one}s")
    }
}

/// Each song's number among its neighbours of the same title. Suno makes
/// two songs at a time with one title, so they sit side by side; telling them
/// apart by their length was clumsy to listen to (log entry 2, Q2), so each
/// song in a run of the same title gets "v1", "v2" and so on after it. v1 is
/// the oldest, which in a list of newest first is the last of the run.
pub fn versions(songs: &[Song]) -> Vec<Option<usize>> {
    let key = |s: &Song| s.title.trim().to_lowercase();
    let mut out = Vec::with_capacity(songs.len());
    let mut i = 0;
    while i < songs.len() {
        let mut end = i + 1;
        while end < songs.len() && key(&songs[end]) == key(&songs[i]) {
            end += 1;
        }
        let run = end - i;
        out.extend((0..run).map(|n| (run > 1).then_some(run - n)));
        i = end;
    }
    out
}

/// How each song in a list reads, with "downloaded" on those that can be
/// played in BlisStudio.
pub fn list_texts(songs: &[Song], downloaded: &HashSet<String>) -> Vec<String> {
    versions(songs)
        .into_iter()
        .zip(songs)
        .map(|(v, s)| s.list_text(v, downloaded.contains(&s.id)))
        .collect()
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

pub fn text(v: &Value) -> String {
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
    fn creations_and_waits_are_read() {
        assert_eq!(
            clip_ids(&json!({ "clip_ids": ["a", "b"], "status": "submitted" })),
            vec!["a", "b"]
        );
        assert_eq!(clip_ids(&json!({ "clips": [{ "id": "c" }] })), vec!["c"]);
        assert!(clip_ids(&json!({ "ok": true })).is_empty());
        let w = parse_waited(&json!({
            "id": "a", "status": "streaming",
            "clips": [
                { "id": "a", "title": "Sea", "status": "complete" },
                { "id": "b", "title": "Sea", "status": "streaming" }
            ]
        }));
        assert_eq!(w.len(), 2);
        assert!(settled(&w[0]));
        // Heard on suno.com, but not finished: waited for.
        assert!(!settled(&w[1]));
        assert!(clip_ids(&json!({ "id": "j", "status": "submitted" })) == vec!["j"]);
    }

    #[test]
    fn refusals_and_new_ids_are_read() {
        assert_eq!(refusal(&json!({ "failed": [] }), "failed"), None);
        assert_eq!(refusal(&json!({ "added": ["a"] }), "failed"), None);
        assert_eq!(
            refusal(
                &json!({ "failed": [{ "id": "a", "reason": "not yours" }] }),
                "failed"
            ),
            Some("not yours".into())
        );
        assert_eq!(
            refusal(&json!({ "skipped": ["a"] }), "skipped"),
            Some("Suno gave no reason".into())
        );
        assert_eq!(
            made_id(&json!({ "id": "p1", "name": "x" }), "playlist"),
            Some("p1".into())
        );
        assert_eq!(
            made_id(&json!({ "playlist": { "id": "p2" } }), "playlist"),
            Some("p2".into())
        );
        assert_eq!(made_id(&json!({ "ok": true }), "playlist"), None);
    }

    #[test]
    fn lyrics_come_in_timed_lines() {
        // As audio-lyrics-alignment answered, 4 December 2026.
        let v = json!({ "status": "complete", "words": [
            { "word": "[Verse]\nWelcome", "start_s": 0.125 },
            { "word": " to", "start_s": 0.75 },
            { "word": " BlisS", "start_s": 0.943 },
            { "word": "tudi", "start_s": 1.18 },
            { "word": "o.\nI\u{e2}\u{20ac}\u{2122}", "start_s": 2.536 },
            { "word": "m", "start_s": 2.621 },
            { "word": " here.", "start_s": 2.7 },
        ]});
        assert_eq!(
            parse_lines(&v),
            vec![
                Line {
                    at: 0.125,
                    text: "Welcome to BlisStudio.".into()
                },
                Line {
                    at: 2.536,
                    text: "I\u{2019}m here.".into()
                },
            ]
        );
        assert!(parse_lines(&json!({ "status": "unavailable", "words": [] })).is_empty());
    }

    #[test]
    fn analysis_reads_as_words() {
        let v = json!({ "bpm": 69.9, "time_signature": 4, "key": "D major", "duration_s": 30,
            "terms": ["guitar", "pop"],
            "labels": [{ "label": "instrument:guitar", "probability": 0.75 },
                       { "label": "instrument:plucked_string_family", "probability": 0.76 },
                       { "label": "mood:sad", "probability": 0.2 }],
            "sections": [{ "start_s": 0, "end_s": 0.12, "label": "A" },
                         { "start_s": 0.12, "end_s": 13.72, "label": "B" }],
            "status": "complete" });
        let t = analysis_text("Night", &v);
        assert!(t.contains("Tempo: 70 beats a minute, 4 beats to the bar."));
        assert!(t.contains("Key: D major."));
        assert!(t.contains("Instrument: guitar, plucked string family."));
        assert!(!t.contains("sad"));
        assert!(t.contains("0:00 to 0:13, part B"));
        assert!(!t.contains("part A"));
    }

    #[test]
    fn discover_rows_say_whose_they_are() {
        let song = Song {
            title: "Rain".into(),
            handle: "ana".into(),
            creator: "Ana".into(),
            style: "jazz".into(),
            duration: 185.0,
            play_count: 1204,
            ..Song::default()
        };
        assert_eq!(
            song.list_text(Some(2), false),
            "Rain, by Ana, jazz, 3 minutes 5 seconds, 1204 plays"
        );
        let creator = Song {
            title: "Ana".into(),
            status: "creator".into(),
            play_count: 411,
            like_count: 1,
            liked: true,
            ..Song::default()
        };
        assert_eq!(
            creator.list_text(None, false),
            "Ana, creator, 411 followers, 1 song, you follow them"
        );
        let list = Song {
            title: "Best of Jazz".into(),
            status: "public-playlist".into(),
            creator: "Suno".into(),
            like_count: 20,
            ..Song::default()
        };
        assert_eq!(
            list.list_text(None, false),
            "Best of Jazz, playlist, by Suno, 20 songs"
        );
        assert!(song.details().contains("By: Ana (@ana)"));
    }

    #[test]
    fn a_dropped_song_has_failed() {
        // As audio-wait answered for a song from a MIDI file Suno dropped.
        let v =
            json!({ "clips": [{ "id": "c1", "error": "audio not found", "code": "not_found" }] });
        let songs = parse_waited(&v);
        assert_eq!(songs[0].status, "error");
        assert!(settled(&songs[0]));
    }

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
            parse_song(&v).list_text(None, false),
            "Save a Little Room, warm acoustic folk, fingerpicked guitar, soft harmonies, brushed, 3 minutes 5 seconds, 16 November 2026, liked"
        );
    }

    #[test]
    fn missing_fields_do_not_break_a_song() {
        let s = parse_song(&json!({ "id": "y", "status": "submitted" }));
        assert_eq!(s.list_text(None, false), "Untitled, still being made");
        assert_eq!(
            parse_page(&json!({ "items": [], "next_cursor": "" })).next_cursor,
            None
        );
    }

    #[test]
    fn songs_of_one_title_side_by_side_are_numbered_oldest_first() {
        let mut songs: Vec<Song> = ["Bubu", "bubu ", "Rain", "Bubu", "Sun", "Sun", "Sun"]
            .iter()
            .map(|t| Song {
                title: t.to_string(),
                ..Default::default()
            })
            .collect();
        songs[2].id = "r".into();
        let texts = list_texts(&songs, &HashSet::from(["r".to_string()]));
        assert_eq!(
            texts,
            [
                "Bubu v2",
                "bubu v1",
                "Rain, downloaded",
                "Bubu",
                "Sun v3",
                "Sun v2",
                "Sun v1"
            ]
        );
    }

    #[test]
    fn links_and_credits_as_phase_0_saw_them() {
        let ready = json!({ "status": "ok", "format": "mp3", "url": "https://example.com/a.mp3", "expires_at": "2026-11-29T15:38:22Z" });
        assert_eq!(
            parse_link(&ready),
            Ok(Link::Ready("https://example.com/a.mp3".into()))
        );
        let credit = json!({ "status": "requires_credit", "format": "mp3", "credits_remaining": 27, "message": "..." });
        assert_eq!(parse_link(&credit), Ok(Link::NeedsCredit(27)));
        assert!(parse_link(&json!({ "status": "ok" })).is_err());
    }

    #[test]
    fn playlists_and_workspaces() {
        let v = json!({ "playlists": [
            { "id": "p", "name": "Calm", "clip_count": 4, "visibility": "private" },
            { "id": "q", "name": "Loud", "clip_count": 1, "visibility": "public" },
            { "name": "no id" }] });
        assert_eq!(
            parse_groups(&v, "playlists"),
            [
                Group {
                    id: "p".into(),
                    name: "Calm".into(),
                    count: 4,
                    public: false,
                },
                Group {
                    id: "q".into(),
                    name: "Loud".into(),
                    count: 1,
                    public: true,
                }
            ]
        );
    }

    #[test]
    fn details_leave_out_what_is_not_known() {
        let s = Song {
            title: "Rain".into(),
            visibility: "private".into(),
            play_count: 1,
            like_count: 2,
            lyrics: "[Verse]\nla".into(),
            ..Default::default()
        };
        assert_eq!(
            s.details(),
            "Rain\nSeen by: only you\nPlayed: 1 time\nLiked by: 2 people\n\nLyrics:\n[Verse]\nla"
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
