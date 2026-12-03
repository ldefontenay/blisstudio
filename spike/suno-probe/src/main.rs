//! suno-probe: the phase 0 spike for BlisStudio.
//!
//! A throwaway command-line program that signs in to Suno's hosted MCP
//! server and records what the server actually does. Output is plain text.
//! Secrets (tokens, client IDs, authorisation codes, audio links) are never
//! printed; raw replies are saved only under `test-data/`, which git ignores.
//!
//! Copied from NoteFetch's plaud-probe. Its sign-in and MCP client code is
//! adapted from plaud-cli (https://github.com/leegonzales/plaud-cli), used
//! under the MIT licence:
//!
//!   Copyright (c) 2026 Lee Gonzales
//!
//!   Permission is hereby granted, free of charge, to any person obtaining a
//!   copy of this software and associated documentation files (the
//!   "Software"), to deal in the Software without restriction, including
//!   without limitation the rights to use, copy, modify, merge, publish,
//!   distribute, sublicense, and/or sell copies of the Software, and to permit
//!   persons to whom the Software is furnished to do so, subject to the
//!   following conditions:
//!
//!   The above copyright notice and this permission notice shall be included
//!   in all copies or substantial portions of the Software.
//!
//!   THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
//!   OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
//!   MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN
//!   NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
//!   DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
//!   OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE
//!   USE OR OTHER DEALINGS IN THE SOFTWARE.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const MCP_URL: &str = "https://api.suno.com/mcp";
const PRM_URL: &str = "https://api.suno.com/.well-known/oauth-protected-resource/mcp";
const PRM_URL_ROOT: &str = "https://api.suno.com/.well-known/oauth-protected-resource";
const PROTOCOL_VERSION: &str = "2025-06-18";
const CLIENT_NAME: &str = "BlisStudio";
/// Every scope the MCP resource advertises.
const SCOPES: &str =
    "api:v0 credits:spend download library:read library:search library:write offline_access profile:read";
const CALLBACK_TIMEOUT: Duration = Duration::from_secs(300);

fn fail(message: impl Into<String>) -> Box<dyn std::error::Error> {
    message.into().into()
}

// ---------------------------------------------------------------------------
// Files under test-data

fn data_dir() -> PathBuf {
    // The spike runs from spike/suno-probe; test-data is at the repository root.
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.join("..").join("..").join("test-data").join("phase-0")
}

fn save(name: &str, value: &Value) -> Result<PathBuf> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(name);
    std::fs::write(&path, serde_json::to_string_pretty(value)?)?;
    Ok(path)
}

fn tokens_path() -> PathBuf {
    data_dir().join("tokens.json")
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// A secret shown only by its length, so two can be told apart without
/// revealing either.
fn hidden(secret: &str) -> String {
    format!("(hidden, {} characters)", secret.len())
}

/// Replace any string value under a key that looks secret, recursively, so a
/// raw reply can be saved and shared without its secrets.
fn redact(value: &mut Value) {
    const SECRET_KEYS: [&str; 8] = [
        "data_link",
        "access_token",
        "refresh_token",
        "id_token",
        "client_id",
        "client_secret",
        "presigned_url",
        "registration_access_token",
    ];
    match value {
        Value::Object(map) => {
            for (key, inner) in map.iter_mut() {
                if SECRET_KEYS.contains(&key.as_str()) {
                    if let Value::String(s) = inner {
                        *inner = Value::String(hidden(s));
                    }
                } else if key.ends_with("_url") || key == "url" {
                    if let Value::String(s) = inner
                        && (s.contains("Signature") || s.contains("X-Amz") || s.contains("sig="))
                    {
                        *inner = Value::String(format!("(signed link {})", hidden(s)));
                    }
                } else {
                    redact(inner);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(redact),
        _ => {}
    }
}

// ---------------------------------------------------------------------------
// Tokens, kept in test-data only (the real app uses DPAPI)

#[derive(Clone)]
struct Tokens {
    client_id: String,
    access_token: String,
    refresh_token: Option<String>,
    expires_at: Option<u64>,
}

fn save_tokens(t: &Tokens) -> Result<()> {
    std::fs::create_dir_all(data_dir())?;
    let v = json!({
        "client_id": t.client_id,
        "access_token": t.access_token,
        "refresh_token": t.refresh_token,
        "expires_at": t.expires_at,
    });
    std::fs::write(tokens_path(), serde_json::to_string(&v)?)?;
    Ok(())
}

fn load_tokens() -> Result<Tokens> {
    let text = std::fs::read_to_string(tokens_path())
        .map_err(|_| fail("Not signed in. Run: cargo run -- login"))?;
    let v: Value = serde_json::from_str(&text)?;
    Ok(Tokens {
        client_id: v["client_id"].as_str().unwrap_or_default().to_string(),
        access_token: v["access_token"].as_str().unwrap_or_default().to_string(),
        refresh_token: v["refresh_token"].as_str().map(str::to_string),
        expires_at: v["expires_at"].as_u64(),
    })
}

// ---------------------------------------------------------------------------
// Discovery

struct Endpoints {
    authorization: String,
    token: String,
    registration: Option<String>,
}

async fn get_json(http: &reqwest::Client, url: &str) -> Result<(u16, Value)> {
    let resp = http.get(url).send().await?;
    let status = resp.status().as_u16();
    let text = resp.text().await?;
    let value = serde_json::from_str(&text).unwrap_or(Value::Null);
    Ok((status, value))
}

async fn discover(http: &reqwest::Client, verbose: bool) -> Result<Endpoints> {
    let (status, prm) = get_json(http, PRM_URL).await?;
    let prm = if status == 200 {
        prm
    } else {
        if verbose {
            println!("{PRM_URL} returned HTTP {status}; trying the root form.");
        }
        get_json(http, PRM_URL_ROOT).await?.1
    };
    let issuer = prm["authorization_servers"][0]
        .as_str()
        .ok_or_else(|| fail("The protected resource metadata names no authorisation server."))?
        .trim_end_matches('/')
        .to_string();
    let as_url = format!("{issuer}/.well-known/oauth-authorization-server");
    let (_, meta) = get_json(http, &as_url).await?;

    if verbose {
        save("discovery-protected-resource.json", &prm)?;
        save("discovery-authorisation-server.json", &meta)?;
        println!("Protected resource: {}", prm["resource"]);
        println!("Authorisation server: {issuer}");
        println!("Bearer methods: {}", prm["bearer_methods_supported"]);
        println!("Scopes offered by the resource: {}", prm["scopes_supported"]);
        for key in [
            "authorization_endpoint",
            "token_endpoint",
            "registration_endpoint",
            "revocation_endpoint",
            "scopes_supported",
            "response_types_supported",
            "grant_types_supported",
            "code_challenge_methods_supported",
            "token_endpoint_auth_methods_supported",
        ] {
            println!("{key}: {}", meta[key]);
        }
        println!("Saved both documents to {}", data_dir().display());
    }

    Ok(Endpoints {
        authorization: meta["authorization_endpoint"]
            .as_str()
            .ok_or_else(|| fail("No authorization_endpoint."))?
            .to_string(),
        token: meta["token_endpoint"]
            .as_str()
            .ok_or_else(|| fail("No token_endpoint."))?
            .to_string(),
        registration: meta["registration_endpoint"].as_str().map(str::to_string),
    })
}

// ---------------------------------------------------------------------------
// Sign-in

fn random_url_safe(bytes: usize) -> String {
    let mut raw = vec![0u8; bytes];
    rand::fill(&mut raw[..]);
    URL_SAFE_NO_PAD.encode(raw)
}

fn pkce_pair() -> (String, String) {
    let verifier = random_url_safe(32);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
}

fn open_browser(url: &str) -> Result<()> {
    // The URL holds the client ID, so it is handed to Windows, never printed.
    std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn()?;
    Ok(())
}

async fn login(http: &reqwest::Client) -> Result<()> {
    let ep = discover(http, false).await?;
    let registration = ep
        .registration
        .clone()
        .ok_or_else(|| fail("The server offers no registration endpoint."))?;

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = listener.local_addr()?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");
    println!("Listening for the browser on {redirect_uri}");

    let body = json!({
        "client_name": CLIENT_NAME,
        "redirect_uris": [redirect_uri],
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
        "scope": SCOPES,
    });
    let resp = http.post(&registration).json(&body).send().await?;
    let status = resp.status().as_u16();
    let mut reg: Value = serde_json::from_str(&resp.text().await?).unwrap_or(Value::Null);
    println!("Registration: HTTP {status}");
    let client_id = reg["client_id"]
        .as_str()
        .ok_or_else(|| fail(format!("Registration was refused (HTTP {status}).")))?
        .to_string();
    redact(&mut reg);
    let keys: Vec<&String> = reg.as_object().map(|m| m.keys().collect()).unwrap_or_default();
    println!("Registration reply fields: {keys:?}");
    println!("Registered redirect addresses: {}", reg["redirect_uris"]);
    println!("Registered auth method: {}", reg["token_endpoint_auth_method"]);
    println!("Client secret expiry: {}", reg["client_secret_expires_at"]);
    save("registration-reply.json", &reg)?;

    let (verifier, challenge) = pkce_pair();
    let state = random_url_safe(16);
    let mut auth_url = Url::parse(&ep.authorization)?;
    auth_url
        .query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", &client_id)
        .append_pair("redirect_uri", &redirect_uri)
        .append_pair("state", &state)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("scope", SCOPES)
        .append_pair("resource", MCP_URL);

    println!("Opening Suno's sign-in page in your browser. Sign in, then come back here.");
    println!("Waiting up to five minutes.");
    open_browser(auth_url.as_str())?;

    let code = tokio::time::timeout(CALLBACK_TIMEOUT, wait_for_callback(listener, &state))
        .await
        .map_err(|_| fail("Timed out after five minutes waiting for the browser."))??;
    println!("The browser returned an authorisation code.");

    let resp = http
        .post(&ep.token)
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("client_id", client_id.as_str()),
            ("code_verifier", verifier.as_str()),
            ("resource", MCP_URL),
        ])
        .send()
        .await?;
    let status = resp.status().as_u16();
    let reply: Value = serde_json::from_str(&resp.text().await?).unwrap_or(Value::Null);
    println!("Token exchange: HTTP {status}");
    let tokens = describe_token_reply(&reply, client_id, None)?;
    save_tokens(&tokens)?;
    println!("Signed in. Tokens saved under test-data, which git ignores.");
    Ok(())
}

/// Print what a token reply contains, without the tokens, and build Tokens.
fn describe_token_reply(reply: &Value, client_id: String, old_refresh: Option<String>) -> Result<Tokens> {
    let Some(access) = reply["access_token"].as_str() else {
        let code = reply["error"].as_str().unwrap_or("unknown");
        return Err(fail(format!("No access token in the reply. Error code: {code}")));
    };
    let fields: Vec<&String> = reply.as_object().map(|m| m.keys().collect()).unwrap_or_default();
    println!("Token reply fields: {fields:?}");
    println!("token_type: {}", reply["token_type"]);
    println!("scope: {}", reply["scope"]);
    let expires_in = reply["expires_in"].as_u64();
    match expires_in {
        Some(s) => println!("Access token lasts {s} seconds ({:.1} hours).", s as f64 / 3600.0),
        None => println!("No expires_in given."),
    }
    for key in ["refresh_token_expires_in", "refresh_expires_in"] {
        if let Some(s) = reply[key].as_u64() {
            println!("{key}: {s} seconds ({:.1} days).", s as f64 / 86400.0);
        }
    }
    let new_refresh = reply["refresh_token"].as_str().map(str::to_string);
    match (&new_refresh, &old_refresh) {
        (Some(r), Some(o)) if r == o => println!("Refresh token: the same one returned."),
        (Some(r), Some(_)) => println!("Refresh token: a new one {} (rotated).", hidden(r)),
        (Some(r), None) => println!("Refresh token: {}", hidden(r)),
        (None, _) => println!("Refresh token: none in this reply."),
    }
    println!("Access token: {}", hidden(access));
    Ok(Tokens {
        client_id,
        access_token: access.to_string(),
        refresh_token: new_refresh.or(old_refresh),
        expires_at: expires_in.map(|s| now() + s),
    })
}

const PAGE_OK: &str = "<!doctype html>\n<html lang=\"en-GB\">\n<head><meta charset=\"utf-8\"><title>Signed in to Suno</title></head>\n<body>\n<h1>Signed in to Suno</h1>\n<p>You can close this tab and return to the suno-probe window.</p>\n</body>\n</html>\n";

fn page_failed(reason: &str) -> String {
    format!("<!doctype html>\n<html lang=\"en-GB\">\n<head><meta charset=\"utf-8\"><title>Sign-in did not finish</title></head>\n<body>\n<h1>Sign-in did not finish</h1>\n<p>{reason} Close this tab and try again from the suno-probe window.</p>\n</body>\n</html>\n")
}

async fn wait_for_callback(listener: TcpListener, expected_state: &str) -> Result<String> {
    loop {
        let (mut stream, _) = listener.accept().await?;
        let mut buf = vec![0u8; 8192];
        let n = stream.read(&mut buf).await?;
        let request = String::from_utf8_lossy(&buf[..n]);
        let target = request
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .unwrap_or("/")
            .to_string();
        if !target.starts_with("/callback") {
            respond(&mut stream, 404, "Not Found", &page_failed("This address is not the sign-in page.")).await?;
            continue;
        }
        let parsed = Url::parse(&format!("http://127.0.0.1{target}"))?;
        let (mut code, mut state, mut error) = (None, None, None);
        for (k, v) in parsed.query_pairs() {
            match k.as_ref() {
                "code" => code = Some(v.into_owned()),
                "state" => state = Some(v.into_owned()),
                "error" => error = Some(v.into_owned()),
                _ => {}
            }
        }
        if let Some(e) = error {
            respond(&mut stream, 400, "Bad Request", &page_failed("Suno did not grant access.")).await?;
            return Err(fail(format!("Suno refused the sign-in. Error code: {e}")));
        }
        if state.as_deref() != Some(expected_state) {
            respond(&mut stream, 400, "Bad Request", &page_failed("The reply did not match this sign-in.")).await?;
            return Err(fail("The browser's reply did not match this sign-in, so it was ignored."));
        }
        return match code {
            Some(c) => {
                respond(&mut stream, 200, "OK", PAGE_OK).await?;
                Ok(c)
            }
            None => {
                respond(&mut stream, 400, "Bad Request", &page_failed("Suno sent no authorisation code.")).await?;
                Err(fail("Suno sent no authorisation code."))
            }
        };
    }
}

async fn respond(stream: &mut tokio::net::TcpStream, status: u16, reason: &str, body: &str) -> Result<()> {
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await?;
    stream.flush().await?;
    Ok(())
}

async fn refresh(http: &reqwest::Client, tokens: &Tokens) -> Result<Tokens> {
    let refresh_token = tokens
        .refresh_token
        .clone()
        .ok_or_else(|| fail("No refresh token stored. Sign in again."))?;
    let ep = discover(http, false).await?;
    let resp = http
        .post(&ep.token)
        .form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token.as_str()),
            ("client_id", tokens.client_id.as_str()),
            ("resource", MCP_URL),
        ])
        .send()
        .await?;
    let status = resp.status().as_u16();
    let reply: Value = serde_json::from_str(&resp.text().await?).unwrap_or(Value::Null);
    println!("Refresh: HTTP {status}");
    let fresh = describe_token_reply(&reply, tokens.client_id.clone(), Some(refresh_token))?;
    save_tokens(&fresh)?;
    Ok(fresh)
}

// ---------------------------------------------------------------------------
// MCP client

struct Mcp {
    http: reqwest::Client,
    tokens: Tokens,
    session: Option<String>,
    next_id: i64,
}

impl Mcp {
    async fn connect(http: reqwest::Client) -> Result<Self> {
        let tokens = load_tokens()?;
        if let Some(at) = tokens.expires_at {
            let left = at as i64 - now() as i64;
            println!("Stored access token expires in {left} seconds.");
        }
        let mut mcp = Mcp { http, tokens, session: None, next_id: 0 };
        mcp.initialize().await?;
        Ok(mcp)
    }

    async fn post_once(&self, body: &Value) -> Result<reqwest::Response> {
        let mut req = self
            .http
            .post(MCP_URL)
            .bearer_auth(&self.tokens.access_token)
            .header("Accept", "application/json, text/event-stream")
            .header("MCP-Protocol-Version", PROTOCOL_VERSION)
            .json(body);
        if let Some(sid) = &self.session {
            req = req.header("Mcp-Session-Id", sid);
        }
        Ok(req.send().await?)
    }

    async fn initialize(&mut self) -> Result<()> {
        self.next_id += 1;
        let id = self.next_id;
        let body = json!({
            "jsonrpc": "2.0", "id": id, "method": "initialize",
            "params": {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": { "name": "blisstudio-probe", "version": env!("CARGO_PKG_VERSION") }
            }
        });
        let mut resp = self.post_once(&body).await?;
        if resp.status().as_u16() == 401 {
            println!("initialize: HTTP 401, refreshing the token.");
            self.tokens = refresh(&self.http, &self.tokens).await?;
            resp = self.post_once(&body).await?;
        }
        let status = resp.status().as_u16();
        self.session = resp
            .headers()
            .get("Mcp-Session-Id")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let reply = read_reply(resp, id).await?;
        if status != 200 {
            return Err(fail(format!("initialize failed with HTTP {status}.")));
        }
        println!(
            "initialize: HTTP {status}, session {}, server {}, protocol {}",
            if self.session.is_some() { "given" } else { "not given" },
            reply["result"]["serverInfo"],
            reply["result"]["protocolVersion"],
        );
        save("initialize-reply.json", &reply)?;
        let note = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        let _ = self.post_once(&note).await?;
        Ok(())
    }

    /// Send a request, refreshing once and starting a new session on 401.
    async fn request(&mut self, method: &str, params: Value) -> Result<Value> {
        self.next_id += 1;
        let id = self.next_id;
        let body = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let mut resp = self.post_once(&body).await?;
        if resp.status().as_u16() == 401 {
            println!("{method}: HTTP 401, refreshing the token and starting a new session.");
            self.tokens = refresh(&self.http, &self.tokens).await?;
            self.session = None;
            self.initialize().await?;
            resp = self.post_once(&body).await?;
        }
        let status = resp.status().as_u16();
        if status != 200 {
            let text = resp.text().await.unwrap_or_default();
            let short: String = text.chars().take(200).collect();
            return Err(fail(format!("{method} failed with HTTP {status}. Start of reply: {short}")));
        }
        read_reply(resp, id).await
    }

    /// Call a tool; returns (is_error, payload).
    async fn tool(&mut self, name: &str, arguments: Value) -> Result<(bool, Value)> {
        let reply = self
            .request("tools/call", json!({ "name": name, "arguments": arguments }))
            .await?;
        if let Some(err) = reply.get("error") {
            return Err(fail(format!("{name}: protocol error {}", err)));
        }
        let result = &reply["result"];
        let is_error = result["isError"].as_bool().unwrap_or(false);
        if let Some(s) = result.get("structuredContent").filter(|v| !v.is_null()) {
            return Ok((is_error, s.clone()));
        }
        let mut text = String::new();
        for item in result["content"].as_array().into_iter().flatten() {
            if let Some(t) = item["text"].as_str() {
                text.push_str(t);
            }
        }
        let inner = unwrap_envelope(&text).unwrap_or(&text);
        let payload = serde_json::from_str(inner).unwrap_or(Value::String(text.clone()));
        Ok((is_error, payload))
    }
}

/// Suno wraps recording data in `<untrusted-user-data-XXXX ...> ... </untrusted-user-data-XXXX>`,
/// after a sentence saying the contents are data, not instructions. Return what is inside.
fn unwrap_envelope(text: &str) -> Option<&str> {
    const PREFIX: &str = "<untrusted-user-data-";
    let open = text.find(PREFIX)?;
    let after_prefix = &text[open + 1..];
    let name_len = after_prefix.find(|c: char| c.is_whitespace() || c == '>')?;
    let tag = &after_prefix[..name_len];
    // The preamble sentence names the tag too; the real opening tag starts a line.
    let opening = open + text[open..].find(&format!("\n<{tag}"))? + 1;
    let body_start = opening + text[opening..].find('>')? + 1;
    let close = format!("</{tag}>");
    let body_end = body_start + text[body_start..].find(&close)?;
    Some(text[body_start..body_end].trim())
}

async fn read_reply(resp: reqwest::Response, id: i64) -> Result<Value> {
    let sse = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|ct| ct.contains("text/event-stream"));
    let text = resp.text().await?;
    let messages: Vec<Value> = if sse {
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
    } else if text.trim().is_empty() {
        return Ok(Value::Null);
    } else {
        match serde_json::from_str::<Value>(&text)? {
            Value::Array(items) => items,
            other => vec![other],
        }
    };
    messages
        .into_iter()
        .find(|m| m["id"] == json!(id))
        .ok_or_else(|| fail(format!("No reply matching request {id}.")))
}

// ---------------------------------------------------------------------------
// Probes

fn keys(v: &Value) -> Vec<String> {
    v.as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default()
}

fn describe_payload(name: &str, is_error: bool, payload: &Value) {
    if is_error {
        let text = payload.as_str().map(str::to_string).unwrap_or_else(|| payload.to_string());
        let short: String = text.chars().take(300).collect();
        println!("{name}: the tool reported an error: {short}");
        return;
    }
    let shape = match payload {
        Value::Object(_) => format!("object with fields {:?}", keys(payload)),
        Value::Array(a) => format!("array of {}", a.len()),
        Value::String(s) => format!("text of {} characters", s.len()),
        other => format!("{other}"),
    };
    println!("{name}: {shape}");
}

/// Ask for every page of a list method (tools/list, resources/list, ...).
async fn list_all(mcp: &mut Mcp, method: &str, field: &str) -> Result<Vec<Value>> {
    let mut all = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..20 {
        let params = match &cursor {
            Some(c) => json!({ "cursor": c }),
            None => json!({}),
        };
        let reply = mcp.request(method, params).await?;
        if let Some(err) = reply.get("error") {
            return Err(fail(format!("{method}: {err}")));
        }
        all.extend(reply["result"][field].as_array().cloned().unwrap_or_default());
        cursor = reply["result"]["nextCursor"].as_str().map(str::to_string);
        if cursor.is_none() {
            break;
        }
    }
    Ok(all)
}

fn first_line(text: &str) -> String {
    text.lines().find(|l| !l.trim().is_empty()).unwrap_or_default().trim().to_string()
}

/// One line per parameter: name, type, required, enum values, description.
fn describe_params(schema: &Value) -> Vec<String> {
    let required: Vec<&str> = schema["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut out = Vec::new();
    if let Some(props) = schema["properties"].as_object() {
        for (name, p) in props {
            let kind = p["type"].as_str().map(str::to_string).unwrap_or_else(|| p["type"].to_string());
            let mut line = format!(
                "    {name}{} ({kind})",
                if required.contains(&name.as_str()) { " *required*" } else { "" }
            );
            if let Some(values) = p["enum"].as_array() {
                let v: Vec<String> = values.iter().map(|v| v.to_string()).collect();
                line.push_str(&format!(" one of {}", v.join(", ")));
            }
            if !p["default"].is_null() {
                line.push_str(&format!(" default {}", p["default"]));
            }
            if let Some(d) = p["description"].as_str() {
                line.push_str(&format!(": {}", first_line(d)));
            }
            out.push(line);
        }
    }
    out
}

/// A tool is safe to call blindly when it needs no arguments and either says
/// it only reads, or is named like a reader and does not say it destroys.
fn safe_to_call(tool: &Value) -> bool {
    let name = tool["name"].as_str().unwrap_or_default();
    let needs_args = tool["inputSchema"]["required"].as_array().is_some_and(|r| !r.is_empty());
    if needs_args {
        return false;
    }
    let ann = &tool["annotations"];
    if ann["readOnlyHint"] == json!(true) {
        return true;
    }
    let reader = ["get_", "list_", "search_", "read_", "check_", "show_"]
        .iter()
        .any(|p| name.starts_with(p));
    reader && ann["destructiveHint"] != json!(true)
}

async fn probe(http: reqwest::Client) -> Result<()> {
    let mut mcp = Mcp::connect(http).await?;

    println!();
    println!("Step 1: tools/list");
    let tools = list_all(&mut mcp, "tools/list", "tools").await?;
    let path = save("tools-list.json", &Value::Array(tools.clone()))?;
    let mut summary = String::new();
    for tool in &tools {
        let name = tool["name"].as_str().unwrap_or_default();
        let ann = &tool["annotations"];
        let mut hints = Vec::new();
        for (key, word) in [
            ("readOnlyHint", "read-only"),
            ("destructiveHint", "destructive"),
            ("idempotentHint", "idempotent"),
            ("openWorldHint", "open-world"),
        ] {
            if ann[key] == json!(true) {
                hints.push(word);
            }
        }
        summary.push_str(&format!("{name}  [{}]\n", hints.join(", ")));
        if let Some(title) = tool["title"].as_str().or(ann["title"].as_str()) {
            summary.push_str(&format!("  title: {title}\n"));
        }
        summary.push_str(&format!("  {}\n", first_line(tool["description"].as_str().unwrap_or_default())));
        for line in describe_params(&tool["inputSchema"]) {
            summary.push_str(&line);
            summary.push('\n');
        }
        if !tool["outputSchema"].is_null() {
            summary.push_str(&format!("  returns fields {:?}\n", keys(&tool["outputSchema"]["properties"])));
        }
        summary.push('\n');
    }
    std::fs::write(data_dir().join("tools-summary.txt"), &summary)?;
    println!("{} tools. Saved to {} and tools-summary.txt", tools.len(), path.display());

    println!();
    println!("Step 2: resources and prompts");
    for (method, field, file) in [
        ("resources/list", "resources", "resources-list.json"),
        ("resources/templates/list", "resourceTemplates", "resource-templates.json"),
        ("prompts/list", "prompts", "prompts-list.json"),
    ] {
        match list_all(&mut mcp, method, field).await {
            Ok(items) => {
                println!("{method}: {} items", items.len());
                save(file, &Value::Array(items))?;
            }
            Err(e) => println!("{method}: not offered ({e})"),
        }
    }

    println!();
    println!("Step 3: call every tool that needs no arguments and only reads");
    let safe: Vec<String> = tools
        .iter()
        .filter(|t| safe_to_call(t))
        .filter_map(|t| t["name"].as_str().map(str::to_string))
        .collect();
    println!("Will call: {safe:?}");
    for name in safe.iter().take(30) {
        match mcp.request("tools/call", json!({ "name": name, "arguments": {} })).await {
            Ok(mut reply) => {
                let result = &reply["result"];
                println!(
                    "{name}: isError {}, result fields {:?}, content items {}",
                    result["isError"],
                    keys(result),
                    result["content"].as_array().map_or(0, Vec::len)
                );
                redact(&mut reply);
                save(&format!("call-{name}.json"), &reply)?;
            }
            Err(e) => println!("{name}: failed: {e}"),
        }
    }
    println!();
    println!("Probe finished. Raw replies are in {}", data_dir().display());
    println!("They may hold your account details; do not share them.");
    Ok(())
}

/// `rpc <method> [json params] <file name>`: send any MCP request, such as
/// resources/read or prompts/get, and save the redacted reply.
async fn rpc(http: reqwest::Client) -> Result<()> {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let method = args.first().ok_or_else(|| fail("Usage: rpc <method> [json params] <file name>"))?;
    let params: Value = match args.get(1) {
        Some(a) => serde_json::from_str(a)?,
        None => json!({}),
    };
    let file = args.get(2).cloned().unwrap_or_else(|| "rpc-reply.json".to_string());
    let mut mcp = Mcp::connect(http).await?;
    let mut reply = mcp.request(method, params).await?;
    println!("reply fields: {:?}", keys(&reply["result"]));
    redact(&mut reply);
    let path = save(&file, &reply)?;
    println!("Saved to {}", path.display());
    Ok(())
}

/// `raw <tool> [json arguments] [file name]`: call one tool, save the whole
/// tools/call result (redacted) and print its shape.
async fn raw(http: reqwest::Client) -> Result<()> {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let tool = args.first().ok_or_else(|| fail("Usage: raw <tool> [json arguments] [file name]"))?;
    let arguments: Value = match args.get(1) {
        Some(a) => serde_json::from_str(a)?,
        None => json!({}),
    };
    let file = args.get(2).cloned().unwrap_or_else(|| format!("raw-{tool}.json"));
    let mut mcp = Mcp::connect(http).await?;
    let mut reply = mcp
        .request("tools/call", json!({ "name": tool, "arguments": arguments }))
        .await?;
    let result = &reply["result"];
    println!("isError: {}", result["isError"]);
    println!("result fields: {:?}", keys(result));
    for item in result["content"].as_array().into_iter().flatten() {
        let text = item["text"].as_str().unwrap_or_default();
        println!("content item type {} of {} characters", item["type"], text.len());
        if let Ok(v) = serde_json::from_str::<Value>(text) {
            describe_payload("  parsed as JSON", false, &v);
        }
    }
    redact(&mut reply);
    let path = save(&file, &reply)?;
    println!("Saved to {}", path.display());
    Ok(())
}

/// The JSON a tools/call reply carries in its first content item.
fn tool_json(reply: &Value) -> Value {
    reply["result"]["content"][0]["text"]
        .as_str()
        .and_then(|t| serde_json::from_str(t).ok())
        .unwrap_or(Value::Null)
}

/// Every string under a key ending in `url`, hidden: upload links are
/// credentials, whatever their form.
fn hide_urls(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map.iter_mut() {
                if key.ends_with("url") && inner.is_string() {
                    *inner = Value::String("(hidden)".into());
                } else {
                    hide_urls(inner);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(hide_urls),
        _ => {}
    }
}

/// `upload <file> [title]`: audio-upload-create, one PUT of the file, then
/// audio-upload-complete, as BlisStudio does. Saves both answers with every
/// link hidden; prints no link.
async fn upload(http: reqwest::Client) -> Result<()> {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let file = args.first().ok_or_else(|| fail("Usage: upload <file> [title]"))?;
    let title = args.get(1).cloned().unwrap_or_else(|| "BlisStudio upload probe".into());
    let bytes = std::fs::read(file)?;
    let mut mcp = Mcp::connect(http.clone()).await?;
    let reply = mcp
        .request("tools/call", json!({ "name": "audio-upload-create", "arguments": { "title": title } }))
        .await?;
    let session = tool_json(&reply);
    println!("create: isError {}, fields {:?}", reply["result"]["isError"], keys(&session));
    let mut shown = session.clone();
    hide_urls(&mut shown);
    save("upload-create.json", &shown)?;
    let id = session["id"].as_str().ok_or_else(|| fail("No session id"))?.to_string();
    let url = session["upload_url"].as_str().ok_or_else(|| fail("No upload_url"))?.to_string();
    let put = http.put(&url).body(bytes).send().await.map_err(|e| fail(format!("PUT failed: {}", e.without_url())))?;
    println!("PUT status {}", put.status().as_u16());
    if !put.status().is_success() {
        let body = put.text().await.unwrap_or_default();
        println!("PUT body: {}", body.chars().take(400).collect::<String>());
        return Ok(());
    }
    let reply = mcp
        .request("tools/call", json!({ "name": "audio-upload-complete", "arguments": { "id": id } }))
        .await?;
    let mut done = tool_json(&reply);
    println!("complete: isError {}, fields {:?}", reply["result"]["isError"], keys(&done));
    if done.is_null() {
        let mut r = reply.clone();
        redact(&mut r);
        println!("complete reply: {}", r.to_string().chars().take(600).collect::<String>());
    }
    hide_urls(&mut done);
    save("upload-complete.json", &done)?;
    Ok(())
}

/// `midi-in <file> [description]`: midi-upload-create, the file posted as a
/// form, midi-upload-complete, then audio-create with the upload, as
/// BlisStudio does. Prints no link and no form field values.
async fn midi_in(http: reqwest::Client) -> Result<()> {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let file = args.first().ok_or_else(|| fail("Usage: midi-in <file> [description]"))?;
    let bytes = std::fs::read(file)?;
    let mut mcp = Mcp::connect(http.clone()).await?;
    let reply = mcp
        .request("tools/call", json!({ "name": "midi-upload-create", "arguments": {} }))
        .await?;
    let session = tool_json(&reply);
    println!("create: isError {}, fields {:?}", reply["result"]["isError"], keys(&session));
    println!("upload_fields keys: {:?}", keys(&session["upload_fields"]));
    let upload = session["midi_upload_id"].as_str().ok_or_else(|| fail("No midi_upload_id"))?.to_string();
    let url = session["upload_url"].as_str().ok_or_else(|| fail("No upload_url"))?.to_string();
    let mut form = reqwest::multipart::Form::new();
    if let Some(fields) = session["upload_fields"].as_object() {
        for (k, v) in fields {
            let v = v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
            form = form.text(k.clone(), v);
        }
    }
    form = form.part("file", reqwest::multipart::Part::bytes(bytes).file_name("probe.mid").mime_str("audio/midi")?);
    let put = http.post(&url).multipart(form).send().await.map_err(|e| fail(format!("POST failed: {}", e.without_url())))?;
    println!("POST status {}", put.status().as_u16());
    if !put.status().is_success() {
        let body = put.text().await.unwrap_or_default();
        println!("POST body: {}", body.chars().take(400).collect::<String>());
        return Ok(());
    }
    let reply = mcp
        .request("tools/call", json!({ "name": "midi-upload-complete", "arguments": { "id": upload } }))
        .await?;
    let mut done = tool_json(&reply);
    println!("complete: isError {}, {}", reply["result"]["isError"], {
        hide_urls(&mut done);
        done.to_string().chars().take(500).collect::<String>()
    });
    let mut create = json!({ "midi_upload_id": upload, "title": "BlisStudio MIDI probe" });
    if let Some(d) = args.get(1) {
        create["description"] = json!(d);
    }
    let reply = mcp
        .request("tools/call", json!({ "name": "audio-create", "arguments": create }))
        .await?;
    let made = tool_json(&reply);
    println!("audio-create: isError {}, {}", reply["result"]["isError"], made.to_string().chars().take(400).collect::<String>());
    if made.is_null() {
        let mut r = reply.clone();
        redact(&mut r);
        println!("{}", r.to_string().chars().take(600).collect::<String>());
    }
    Ok(())
}

async fn download(http: &reqwest::Client, link: &str, id: &str) -> Result<()> {
    let mut resp = http.get(link).send().await?;
    let status = resp.status().as_u16();
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("(none)")
        .to_string();
    let length = resp.content_length();
    println!("Audio: HTTP {status}, content type {content_type}, Content-Length {length:?}");
    for h in ["content-disposition", "accept-ranges", "etag", "last-modified"] {
        if let Some(v) = resp.headers().get(h).and_then(|v| v.to_str().ok()) {
            println!("  {h}: {v}");
        }
    }
    if status != 200 {
        return Ok(());
    }
    let dir = data_dir().join("audio");
    std::fs::create_dir_all(&dir)?;
    let safe_id: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let path = dir.join(format!("{safe_id}.download"));
    let mut file = tokio::fs::File::create(&path).await?;
    let mut written: u64 = 0;
    while let Some(chunk) = resp.chunk().await? {
        file.write_all(&chunk).await?;
        written += chunk.len() as u64;
    }
    file.flush().await?;
    let mut head = [0u8; 12];
    let mut f = std::fs::File::open(&path)?;
    let got = std::io::Read::read(&mut f, &mut head)?;
    println!("Wrote {written} bytes to {}", path.display());
    println!("First bytes: {:02X?} (ID3 or FF Fx means MP3, ftyp at 4 means M4A, OggS means Ogg)", &head[..got]);
    Ok(())
}

// ---------------------------------------------------------------------------

#[tokio::main]
async fn main() {
    let command = std::env::args().nth(1).unwrap_or_default();
    let http = match reqwest::Client::builder()
        .user_agent(concat!("blisstudio-probe/", env!("CARGO_PKG_VERSION")))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            println!("Could not start the web client: {e}");
            std::process::exit(2);
        }
    };
    let outcome = match command.as_str() {
        "discover" => discover(&http, true).await.map(|_| ()),
        "login" => login(&http).await,
        "probe" => probe(http).await,
        "refresh" => match load_tokens() {
            Ok(t) => refresh(&http, &t).await.map(|_| ()),
            Err(e) => Err(e),
        },
        "raw" => raw(http).await,
        "upload" => upload(http).await,
        "midi-in" => midi_in(http).await,
        "rpc" => rpc(http).await,
        "status" => load_tokens().map(|t| match t.expires_at {
            Some(at) => println!("Access token expires in {} seconds.", at as i64 - now() as i64),
            None => println!("No expiry recorded."),
        }),
        _ => {
            println!("Commands: discover, login, probe, raw <tool> [json] [file], refresh, status");
            Ok(())
        }
    };
    if let Err(e) = outcome {
        println!("Stopped: {e}");
        std::process::exit(1);
    }
}
