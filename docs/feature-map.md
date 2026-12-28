# BlisStudio feature map

What the Suno MCP server offers (probed 29 November 2026, server version `5fa774a`, 61 tools,
5 resources, 2 prompts), and where each feature lives in BlisStudio. Full schemas are in
`suno-tools.json`, with a readable version in `suno-tools-summary.txt`.

## What the probe found

- **Sign-in:** OAuth with PKCE and dynamic client registration. This is the same flow as NoteFetch.
  The access token lasts 15 minutes and comes with a refresh token. The server also granted a
  `visuals` scope we did not ask for.
- **Sessions:** there is no `Mcp-Session-Id`. Every request stands alone.
- **Results:** most tools return JSON as text in `content[0].text`. Some also return
  `structuredContent`. A second text item may carry guidance meant for the assistant, such as
  "This made 2 songs…"; this can be ignored or logged.
- **Jobs:** each creation returns `clip_ids`, usually two songs. `audio-wait` with `ids` blocks for
  up to about 50 seconds and returns when the songs are `streaming`, `complete` or `error`.
  Calling it again keeps waiting. Status runs `submitted` → `streaming` → `complete`.
- **Cost:** a 30-second instrumental on `v6-mini` cost 10 credits for the two songs.
  - The account shows Pro Plan, 2,500 credits a month, 27 download credits and 225 Visuals credits.
  - Allowed models: v6-mini, v6, v6-wild.
  - Features include advanced controls, stems, mashup, MIDI, voices and speech.
- **Songs:** a song record holds:
  - `id`, `title`, `status`, `visibility`, `created_at`, `play_count`, `like_count`, `liked`;
  - `metadata` holding `description`, `lyrics`, `style`, `model`, `duration` and `type`;
  - `song_url`, a suno.com page;
  - cover image addresses.
- **Lists:** library lists use cursor paging (`next_cursor`, `limit`).

## The gap: playback

No tool returns a playable audio address. The only source is `audio-download`, which may answer
`requires_credit` and so spend a download credit (27 a month on Pro). A private song's CDN
address is refused without a suno.com browser session. BlisStudio will not imitate a browser.

Options:

1. Play only what has been downloaded, with a clear prompt before a credit is spent. Finished files
   are then cached in `Music\BlisStudio`.
2. Open the suno.com song page in the browser to listen, as a fallback.
3. Ask Suno to add a stream URL to `audio-retrieve` or `audio-wait`. The scope `create:playback`
   exists on the auth server but is not offered to the MCP resource yet.
4. Test whether a re-download of an already-downloaded song is free. If it is, each song costs at
   most one credit, ever.

## Feature to menu map

| suno.com feature | Tool(s) | BlisStudio |
|---|---|---|
| Account, plan, credits | account-me, account-usage, account-upgrade | Account menu: Credits (Ctrl+I), Get more credits (opens browser) |
| My Songs, with filters | library-list (liked, downloaded, origin, visibility, workspace) | Library view with a Filter menu |
| Search | library-search | Ctrl+F |
| Liked songs | library-liked, audio-like, audio-unlike | Library view; Like/Dislike/Unlike in the context menu |
| Song details | audio-retrieve | Details dialog: lyrics, style, model, length, dates, counts |
| Edit title, lyrics, caption | audio-edit | Edit details dialog |
| Publish, remix permission | audio-settings | Song menu: Publish, Make private, Allow remixing |
| Playlists | playlists-list, -list-clips, -create, -add-clips, -remove-clips | Playlists view; Add to playlist submenu |
| Workspaces | workspaces-list, -create, -update-clips | Workspaces view; Move to workspace |
| Create, simple | audio-create with description and instrumental | Create dialog, Simple tab |
| Create, custom | audio-create with lyrics, style, negative_style, vocal_gender, controls, model, title, duration, max_mode, workspace | Create dialog, Custom tab, plus an Advanced section |
| Custom Voice | voices-list, voices-start (opens suno.com) | Voice picker in Create; "Make a voice…" opens the browser |
| Custom models | custom-models-list | Model picker |
| Edit or remix with reference songs (sample, remaster, change words, redo a section, add or drop an instrument) | audio-create with reference_audio_ids and description | Song menu: Edit with words… (a description of the change) |
| Cover | audio-covers-create | Song menu: Cover… |
| Extend | audio-extensions-create (continue_at) | Song menu: Extend…, from a typed time or the play position |
| Get whole song | audio-full-song (free) | Song menu: Get whole song |
| Mashup | audio-mashups-create | Song menu: Mash up with… |
| Upload audio | audio-upload-create → PUT upload_url → audio-upload-complete | File menu: Upload audio… (file picker) |
| MIDI in | midi-upload-create/-complete, then audio-create with midi_upload_id | Create from MIDI… |
| MIDI out | audio-midi | Song menu: Save as MIDI |
| Stems | audio-stems-create (two or twelve), audio-stems-retrieve | Song menu: Get stems…; Stems view |
| Download MP3/WAV | audio-download (confirm) | Song menu: Download MP3 / WAV, with a credit prompt |
| Sounds | sounds-create (key, tempo, loop) | Create menu: Sound… |
| Speech | speech-create | Create menu: Speech… |
| Analysis | audio-analysis (bpm, key, time signature, sections, beats), audio-listen and -wait (free questions, 200 a day) | Song menu: Analyse; "Ask about this song…" |
| Timed lyrics | audio-lyrics-alignment (words) | Play window: speak the current line, step by line |
| Visuals | image-create, video-create, visuals-*, characters-*, sequence-*, video-assemble | Phase 7 |
| Albums (new, December 2026) | albums-list, albums-list-clips | Not used yet |
| What stems, MIDI and sounds cost (new, December 2026) | audio-costs | Not used yet |
| Not available | trash, comments, feed, explore, follow, other users' profiles | Through suno.com's pages: `browser-map.md` |
