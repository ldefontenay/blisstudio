//! A small Model Context Protocol client for Suno's hosted server, over the
//! Streamable HTTP transport: `initialize` and `tools/call`, with replies as
//! plain JSON or a one-shot event stream.
//!
//! From NoteFetch's `mcp.rs` (same author, MIT). What phase 0 found about
//! Suno that shapes it (log entry 1, `docs\feature-map.md`):
//!
//! - No session ID is given; one is kept if it ever is, and dropped after a
//!   renewal, because a server may tie it to the token.
//! - A tool's data is JSON in the first text item of `content`. A second
//!   text item may follow with advice meant for a chat assistant ("This made
//!   2 songs…"); it is not data, and is left out.
//! - A tool's error is `isError` with text that is either plain words or
//!   JSON with `error`, `code` and sometimes `reason`.
//! - Refresh tokens may rotate, so only one renewal runs at a time.
//!
//! Adapted from plaud-cli (https://github.com/leegonzales/plaud-cli), used
//! under the MIT licence. Copyright (c) 2026 Lee Gonzales. The full notice is
//! at the top of `auth.rs`.

use std::sync::Mutex as StdMutex;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::auth::{self, MCP_URL, Tokens};
use crate::error::{Error, Result};

const PROTOCOL_VERSION: &str = "2025-06-18";
const RETRIES: u32 = 3;

/// Tools that make something, or spend credits, each time they are called:
/// sent once only, unless Suno certainly did not act on it (log entry 27,
/// item 4). `audio-download` is not one: a second time is free.
const ONCE: [&str; 11] = [
    "audio-create",
    "audio-covers-create",
    "audio-extensions-create",
    "audio-mashups-create",
    "audio-full-song",
    "audio-stems-create",
    "sounds-create",
    "speech-create",
    "audio-listen",
    "playlists-create",
    "workspaces-create",
];

pub struct Client {
    http: reqwest::Client,
    tokens: Mutex<Tokens>,
    session: StdMutex<Option<String>>,
    next_id: AtomicI64,
}

impl Client {
    /// Connect with a stored sign-in and complete the `initialize` handshake.
    pub async fn connect(http: reqwest::Client, tokens: Tokens) -> Result<Client> {
        let client = Client {
            http,
            tokens: Mutex::new(tokens),
            session: StdMutex::new(None),
            next_id: AtomicI64::new(0),
        };
        client.initialize().await?;
        Ok(client)
    }

    /// The sign-in in use now, for signing out.
    pub async fn tokens(&self) -> Tokens {
        self.tokens.lock().await.clone()
    }

    fn id(&self) -> i64 {
        self.next_id.fetch_add(1, Ordering::SeqCst) + 1
    }

    async fn post_once(
        &self,
        body: &Value,
        access_token: &str,
    ) -> std::result::Result<reqwest::Response, reqwest::Error> {
        let mut req = self
            .http
            .post(MCP_URL)
            .bearer_auth(access_token)
            .header("Accept", "application/json, text/event-stream")
            .header("MCP-Protocol-Version", PROTOCOL_VERSION)
            .json(body);
        let session = self.session.lock().map(|s| s.clone()).unwrap_or(None);
        if let Some(sid) = session {
            req = req.header("Mcp-Session-Id", sid);
        }
        req.send().await
    }

    /// Renew the sign-in, unless another task already has since `used` was read.
    async fn renew(&self, used: &str) -> Result<()> {
        let mut tokens = self.tokens.lock().await;
        if tokens.access_token != used {
            return Ok(());
        }
        *tokens = auth::refresh(&self.http, &tokens).await?;
        Ok(())
    }

    async fn access_token(&self) -> String {
        self.tokens.lock().await.access_token.clone()
    }

    async fn initialize(&self) -> Result<()> {
        let id = self.id();
        let body = json!({
            "jsonrpc": "2.0", "id": id, "method": "initialize",
            "params": {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": { "name": "BlisStudio", "version": env!("CARGO_PKG_VERSION") }
            }
        });
        let mut token = self.access_token().await;
        let mut resp = self.post_once(&body, &token).await?;
        if resp.status().as_u16() == 401 {
            self.renew(&token).await?;
            token = self.access_token().await;
            resp = self.post_once(&body, &token).await?;
        }
        match resp.status().as_u16() {
            200 => {}
            401 | 403 => return Err(Error::SignInExpired),
            s => {
                return Err(Error::Suno(format!(
                    "it would not start a connection (HTTP {s}). Try again later."
                )));
            }
        }
        let sid = resp
            .headers()
            .get("Mcp-Session-Id")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        if let Ok(mut s) = self.session.lock() {
            *s = sid;
        }
        let reply = read_reply(resp, id).await?;
        if reply.get("error").is_some() {
            return Err(Error::Suno(
                "it refused to start a connection. Try again later.".into(),
            ));
        }
        let note = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        let _ = self.post_once(&note, &token).await?;
        Ok(())
    }

    /// Call a tool and return the JSON inside its reply. Retries network
    /// failures, 429 and 5xx three times with increasing delay, and renews the
    /// sign-in once on 401. A tool in [`ONCE`] is retried only when Suno
    /// cannot have acted on it; otherwise the error is `Error::Unsure`.
    pub async fn call_tool(&self, name: &str, arguments: Value) -> Result<Value> {
        let mut attempt = 0;
        loop {
            match self.call_tool_once(name, &arguments).await {
                Ok(v) => return Ok(v),
                Err(Failure::Final(e)) => return Err(e),
                Err(Failure::Lost(_)) if ONCE.contains(&name) => return Err(Error::Unsure),
                Err(Failure::Retry(e) | Failure::Lost(e)) => {
                    if attempt >= RETRIES {
                        return Err(e);
                    }
                }
            }
            attempt += 1;
            tokio::time::sleep(Duration::from_secs(1 << attempt)).await;
        }
    }

    async fn call_tool_once(
        &self,
        name: &str,
        arguments: &Value,
    ) -> std::result::Result<Value, Failure> {
        let id = self.id();
        let body = json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        });
        let token = self.access_token().await;
        let mut resp = self
            .post_once(&body, &token)
            .await
            .map_err(Failure::from_sending)?;
        if resp.status().as_u16() == 401 {
            self.renew(&token).await.map_err(Failure::from_error)?;
            if let Ok(mut s) = self.session.lock() {
                *s = None;
            }
            self.initialize().await.map_err(Failure::from_error)?;
            let token = self.access_token().await;
            resp = self
                .post_once(&body, &token)
                .await
                .map_err(Failure::from_sending)?;
        }
        match resp.status().as_u16() {
            200 => {}
            401 | 403 => return Err(Failure::Final(Error::SignInExpired)),
            429 => {
                return Err(Failure::Retry(Error::Suno(
                    "it is busy and asked BlisStudio to slow down. Try again in a minute.".into(),
                )));
            }
            s if s >= 500 => {
                return Err(Failure::Lost(Error::Suno(format!(
                    "it had an internal error (HTTP {s}). Try again later."
                ))));
            }
            s => {
                return Err(Failure::Final(Error::Suno(format!(
                    "it refused the request (HTTP {s})."
                ))));
            }
        }
        let reply = read_reply(resp, id).await.map_err(Failure::Lost)?;
        if let Some(err) = reply.get("error") {
            let msg = err["message"].as_str().unwrap_or("unknown error");
            return Err(Failure::Final(Error::Suno(sentence(msg))));
        }
        tool_result(&reply["result"]).map_err(Failure::Final)
    }
}

/// The data in a `tools/call` result, or the error it reports.
pub fn tool_result(result: &Value) -> Result<Value> {
    let first_text = result["content"]
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|item| item["text"].as_str())
        .unwrap_or("");
    if result["isError"].as_bool().unwrap_or(false) {
        return Err(Error::Suno(tool_error_words(first_text)));
    }
    if let Some(structured) = result.get("structuredContent").filter(|v| !v.is_null()) {
        return Ok(structured.clone());
    }
    serde_json::from_str(first_text).map_err(|_| Error::Unreadable)
}

/// Suno's words for a tool's error: the `error` of a JSON reply, else the
/// plain text, as one sentence.
fn tool_error_words(text: &str) -> String {
    let (words, code) = match serde_json::from_str::<Value>(text) {
        Ok(v) => (
            sentence(
                v["error"]
                    .as_str()
                    .or(v["message"].as_str())
                    .unwrap_or("it gave no reason"),
            ),
            v["code"].as_str().unwrap_or_default().to_lowercase(),
        ),
        Err(_) => (sentence(text), String::new()),
    };
    // A refusal for the plan, which a free account meets often (log entry
    // 25): said plainly after Suno's own words.
    let low = words.to_lowercase();
    let plan = ["forbidden", "plan", "upgrade", "subscription", "premium"]
        .iter()
        .any(|w| code.contains(w) || low.contains(w));
    if !plan || low.contains("blisstudio") {
        words
    } else if low.contains("plan") {
        // Suno has said so already (milestone 15 test).
        format!("{words} Account, Get more credits on suno.com, shows Suno's plans.")
    } else {
        format!(
            "{words} Your Suno plan may not include this. Account, Get more credits on suno.com, shows Suno's plans."
        )
    }
}

/// The first line of a message, at most 200 characters, as a sentence with a
/// capital letter and a full stop.
fn sentence(text: &str) -> String {
    let line: String = text
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .chars()
        .take(200)
        .collect();
    let line = line.trim_end_matches('.');
    let mut c = line.chars();
    match c.next() {
        Some(first) => format!("{}{}.", first.to_uppercase(), c.as_str()),
        None => "It gave no reason.".to_string(),
    }
}

#[derive(Debug)]
enum Failure {
    /// Suno did not act on it: safe to send again.
    Retry(Error),
    /// Suno may have acted on it, but its answer did not come.
    Lost(Error),
    Final(Error),
}

impl Failure {
    /// The request could not be sent, or its answer did not come. Without a
    /// connection, it never left.
    fn from_sending(e: reqwest::Error) -> Failure {
        if e.is_connect() {
            Failure::Retry(e.into())
        } else {
            Failure::Lost(e.into())
        }
    }

    fn from_error(e: Error) -> Failure {
        match e {
            Error::Network(_) => Failure::Retry(e),
            other => Failure::Final(other),
        }
    }
}

/// Read the JSON-RPC reply with id `id` from a plain JSON body or an event
/// stream, skipping any notifications.
async fn read_reply(resp: reqwest::Response, id: i64) -> Result<Value> {
    let sse = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|ct| ct.contains("text/event-stream"));
    let text = resp.text().await?;
    let messages = if sse {
        parse_event_stream(&text)
    } else if text.trim().is_empty() {
        return Ok(Value::Null);
    } else {
        match serde_json::from_str::<Value>(&text) {
            Ok(Value::Array(items)) => items,
            Ok(other) => vec![other],
            Err(_) => return Err(Error::Unreadable),
        }
    };
    messages
        .into_iter()
        .find(|m| m["id"] == json!(id))
        .ok_or(Error::Unreadable)
}

fn parse_event_stream(text: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let mut data = String::new();
    for line in text.lines().chain(std::iter::once("")) {
        if let Some(rest) = line.strip_prefix("data:") {
            data.push_str(rest.trim_start());
            data.push('\n');
        } else if line.trim().is_empty() && !data.is_empty() {
            if let Ok(v) = serde_json::from_str::<Value>(data.trim()) {
                out.push(v);
            }
            data.clear();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A request that never left may be sent again; one whose answer was
    /// lost may have been acted on.
    #[tokio::test]
    async fn a_lost_answer_is_not_a_failed_connection() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let http = reqwest::Client::new();
        let taken = tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            let (mut s, _) = listener.accept().await.unwrap();
            let _ = s.read(&mut [0u8; 1024]).await;
            // Dropped without an answer, and the listener with it.
        });
        let lost = http.post(&url).body("x").send().await.unwrap_err();
        assert!(matches!(Failure::from_sending(lost), Failure::Lost(_)));
        taken.await.unwrap();
        let refused = http.post(&url).body("x").send().await.unwrap_err();
        assert!(matches!(Failure::from_sending(refused), Failure::Retry(_)));
    }

    /// Every tool that makes something is sent once only, as Suno names it.
    #[test]
    fn what_makes_something_is_sent_once() {
        let tools = include_str!("../docs/suno-tools.json");
        for name in ONCE {
            assert!(tools.contains(&format!("\"{name}\"")), "{name}");
        }
        use crate::remix::Kind;
        for kind in [Kind::Cover, Kind::Extend, Kind::Mashup, Kind::Words] {
            assert!(ONCE.contains(&kind.tool()));
        }
    }

    #[test]
    fn event_stream_skips_notifications() {
        let msgs = parse_event_stream(
            "event: message\ndata: {\"jsonrpc\":\"2.0\",\"method\":\"notifications/progress\"}\n\nevent: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":7,\"result\":{}}\n\n",
        );
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[1]["id"], 7);
    }

    #[test]
    fn data_is_the_first_text_and_advice_is_left_out() {
        // As audio-create answered in phase 0.
        let result = json!({ "content": [
            { "type": "text", "text": "{\"clip_ids\":[\"a\",\"b\"],\"status\":\"submitted\"}" },
            { "type": "text", "text": "This made 2 songs, one per id." }
        ]});
        let v = tool_result(&result).unwrap();
        assert_eq!(v["clip_ids"][1], "b");
    }

    #[test]
    fn structured_content_wins() {
        let result = json!({ "content": [{ "type": "text", "text": "words" }], "structuredContent": { "a": 1 } });
        assert_eq!(tool_result(&result).unwrap()["a"], 1);
    }

    #[test]
    fn errors_are_said_as_sentences() {
        // Both kinds seen in phase 0.
        let json_error = json!({ "isError": true, "content": [{ "type": "text", "text": "{\"error\":\"query must be 1 to 200 characters\",\"code\":\"invalid_request\"}" }]});
        assert_eq!(
            tool_result(&json_error),
            Err(Error::Suno("Query must be 1 to 200 characters.".into()))
        );
        let plan = json!({ "isError": true, "content": [{ "type": "text", "text": "{\"error\":\"vocal_gender requires the advanced-controls grant\",\"code\":\"forbidden\"}" }]});
        match tool_result(&plan) {
            Err(Error::Suno(w)) => assert!(w.ends_with("shows Suno's plans."), "{w}"),
            other => panic!("{other:?}"),
        }
        let said = json!({ "isError": true, "content": [{ "type": "text", "text": "{\"error\":\"Your suno.com plan doesn't include Sounds\",\"code\":\"forbidden\"}" }]});
        assert_eq!(
            tool_result(&said),
            Err(Error::Suno("Your suno.com plan doesn't include Sounds. Account, Get more credits on suno.com, shows Suno's plans.".into()))
        );
        let plain = json!({ "isError": true, "content": [{ "type": "text", "text": "id or ids is required" }]});
        assert_eq!(
            tool_result(&plain),
            Err(Error::Suno("Id or ids is required.".into()))
        );
    }
}
