# BlisStudio plan

## 1. What it is

An accessible Windows interface for Suno, as close as possible to the suno.com web app for someone
using a screen reader. One small Win32 program, no installer, a portable exe that updates itself
from GitHub releases, like VidFetch and NoteFetch. British English throughout.

Decided with the user (29 November 2026):

- Mirror the web app; no AI helper for writing lyrics for now (perhaps later).
- Stream; download only when asked, as its own command.
- When a song finishes: an earcon and an announcement; "Play new songs when ready" is a setting.
- Visuals come in a later phase.
- A public GitHub repository, a guide in the house style with tutorials.

## 2. How it works

- **Suno's MCP server**, `https://api.suno.com/mcp`, Streamable HTTP, protocol 2025-06-18, no
  session id. 61 tools; see `docs\feature-map.md`.
- **Sign-in**: NoteFetch's `auth.rs`. Discovery, dynamic client registration, PKCE, a loopback
  redirect in the system browser, and a token refresh every 15 minutes. Scopes: `api:v0
  credits:spend download library:read library:search library:write offline_access profile:read`.
  Sign-out revokes the token and deletes `auth.bin`.
- **The MCP client**: NoteFetch's `mcp.rs`, its worker thread, and its user-worded errors. Replies
  are JSON in `content[0].text`.
- **Making songs**: a creation returns `clip_ids` (usually two). The worker calls `audio-wait` with
  all the ids until each is `streaming` or `complete`, then announces them.
- **Playback**: VidFetch's player (Media Foundation and waveOut, WSOLA speed, an HTTP-range IStream).
  The audio comes from a fresh `audio-download` link (an hour long), which is free once a song has
  been downloaded. Until then, Enter opens the song's suno.com page, unless the user has turned on
  Options, Play songs through Suno's website: then suno.com's own player plays it, in a WebView2
  browser hidden inside BlisStudio (`web.rs`, phase 2b, log entry 4).
- **Downloads**: Song, Download MP3 or WAV, says when a download credit will be spent. Files go to
  `Music\BlisStudio`, under a temporary name and then renamed, with tags.

## 3. The window

VidFetch's main window, as an rc dialog:

- the list (songs, playlists, workspaces and the like);
- a read-only Status box;
- pulldown menus (File, Song, Create, View, Account, Options, Help);
- context menus on list items;
- shortcuts shown in the menu text.

Details are settled at each phase.

## 4. Phases

0. **Probe.** Done 29 November 2026. Tools listed, sign-in proven, generation and download tested.
1. **Skeleton.**
   - git, Cargo, `blisstudio.rc`, manifest, announce, settings, single instance.
   - Sign in and out; account and credits.
   - Errors in plain words; the first-run welcome.
2. **Library and playback.**
   - My songs with filters, search, liked songs, playlists, workspaces.
   - Song details; Enter plays or opens the page.
   - The Play window; Download MP3 or WAV.
   - Like, edit details, publish settings.
   - 2b, done: every song plays through suno.com's player, as an option.
3. **Create.** The Create dialog, simple and custom with advanced controls, voices, models and Max
   Mode. Jobs, announcements, the earcon and autoplay. Sounds and Speech.
4. **Edit and remix.** Cover, Extend (from a time or the play position), Mashup, Get whole song,
   Edit with words (reference songs), Upload audio.
5. **Studio and analysis.** Stems (two or twelve), MIDI in and out, analysis (bpm, key, sections),
   Ask about this song, and a timed-lyrics read-along in the Play window.
6. **Account and polish.** Credits detail, Get more credits, self-update, release workflow.
7. **Visuals.** Images, videos, characters, Sequences.
8. **Guide.** `src\help.html` (F1): tutorials in NoteFetch's form ("What you will learn",
   "Worked example", "What just happened"), troubleshooting, key reference. Each phase adds its
   own part as it goes.
