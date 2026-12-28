# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

# BlisStudio

A small Windows app: an accessible interface for Suno, with a screen reader first. It aims at the
functionality of the suno.com web app (create, cover, extend, mash up, stems, MIDI, sounds, speech,
library, playlists, workspaces, and later Visuals), through Suno's official MCP server at
`https://api.suno.com/mcp`. Built like its siblings VidFetch and NoteFetch.

**`PLAN.md` is the source of truth** for decisions and phases. `log.md` holds findings and questions,
newest entry at the top. `docs\feature-map.md` maps each Suno tool to its place in the app;
`docs\suno-tools.json` is the server's tool list as probed.

## Where things stand

- Phase 0 (probe) is done, 29 November 2026: `spike\suno-probe` signs in (OAuth, PKCE, dynamic
  client registration, as NoteFetch), lists the 61 tools, and calls them. See log entry 1.
- Phase 1 (skeleton) is done and tested by the user, merged into `main`.
- Phase 2, milestone 2, is built on the `phase-2` branch: the Play window for songs downloaded
  once, Download, the Show box (liked, downloaded, playlists, workspaces), Find, details, likes.
  Tested by the user (all good). Phase 2b is built on the same branch: every song plays through
  suno.com's own player in a hidden WebView2 (`src\web.rs`, an option, off by default), plus Open
  the download folder, v1/v2 file names and a quicker start. See log entry 4 and
  `test-milestone-2b.txt` (tested by the user, all good). Then, from those answers: Suno's own
  sign-in also opens in that WebView, so one sign-in serves both; the sign-in window is unowned,
  as an owned one lost focus to the main window two seconds after focus went into the page
  (log entry 5, `test-milestone-2c.txt`). Milestone 3, playlists and workspaces (add, remove,
  new, move; Song menu submenus filled in `init_menu`, Delete on the list), is built on the same
  branch, tested by the user (all good). Then from those answers (log entry 7,
  `test-milestone-3b.txt`): one sign-in only (the streaming sign-in item is gone; turning streaming
  on checks the WebView with `web::check`), names first in the Show box, downloads play from their
  file (`copies.rs`), speed resets per song, and smoother stretching (75% overlap). Renaming,
  deleting and publishing playlists through the WebView waits on log entry 7, Q1.
- Milestone 4, Create (`src\create.rs`, the IDD_CREATE dialog, Ctrl+N), is built: simple and
  custom modes, advanced settings, `audio-create` then `audio-wait` until playable, the earcon,
  Play new songs when ready. Untested against Suno, as it spends credits (log entry 8,
  `test-milestone-4.txt`). `BLISSTUDIO_PROBE=create` or `create-custom` opens the window after 8
  seconds, sending nothing.
- Then (log entry 9, `test-milestone-4b.txt`): the Show box is a tree (SysTreeView32, Playlists
  and Workspaces branches); new songs go to the top at once; credits are fetched again after a
  Create; Play new songs is on by default. The Library menu (Alt+I) renames, deletes and
  publishes playlists, and renames and deletes workspaces, on suno.com's own pages in the hidden
  WebView (`web::act`, `web::Task`). Renaming both was tried against Suno and undone; delete and
  publish are untested. suno.com's Delete playlist asks nothing: it trashes at once.
  `BLISSTUDIO_PROBE=act:<kind>:<id>:<old>:<new>` makes one such change after 8 seconds (it changes
  the account). When testing with a copied browser folder, give `BLISSTUDIO_DATA` a full path:
  a relative one makes WebView2 open a new, signed-out profile beside the exe.
- Then (log entry 10, `test-milestone-4c.txt`): after a song ends, the page may not play until
  BlisStudio presses the next song's Play (suno.com auto-advances to songs of its own); playlist
  visibility is read from the Edit playlist details switch (the menu item's words are always "Make
  public"); songs are published through `audio-settings` and moved to the trash on their own page;
  Delete on a song trashes it (in a playlist it still removes it); page tasks queue; the Trash
  (View::Trash, last in the tree) is read from suno.com/me/trash, with Restore. Probe kinds also
  `trash`, `trash-song`, `restore-song`. suno.com now offers only v6, v6-wild and v6-mini.
- Then (log entry 11, `test-milestone-4d.txt`): a dropped WebPlayer tells the page to stay silent
  (`__blisstudio.stop()`, and a `playing` listener stops sounds started without play()); a link
  not come in 45 s fails (`COMING_LIMIT`); page questions are raced with success (`finish`), so
  trashing is quicker; the trash list is read while scrolling (rows scrolled past are dropped);
  Delete permanently (`Task::Purge`, IDM_PURGE, Delete in the Trash) is untested, as it is final.
- Then (log entry 12, `test-milestone-4e.txt`): Delete permanently failed in the user's test and
  is reworked (a pointer press; any go-ahead button in a question; the question quoted on failure),
  still untested: the auto-mode classifier refuses pressing it from a session. suno.com cannot
  delete playlists permanently, so BlisStudio says so. The trash (62 songs) loads fully in 10–12 s.
- Then (log entry 13, `test-milestone-4f.txt`): WATCH wraps the page's `fetch` and reads the
  replies suno.com's trash page is sent (`/a/api/clips/trashed_v2`, 20 at a time; no
  `next_cursor` is the end; `num_total_results` is wrong, 0) and `/a/api/playlist/me?show_trashed`;
  rows are still read, and alone if nothing is heard. 61 songs in ~7 s. BlisStudio never takes
  the page's token out or makes requests of its own: the classifier refused that, rightly.
  Cancelled navigations are ignored, and an act waits past the warming page (`same_page`).
- Milestone 5 (log entry 14, `test-milestone-5.txt`), plan phase 4: the Remix window
  (`src\remix.rs`, IDD_REMIX: one template, each kind hides what it does not use) for Cover,
  Extend, Mash up and Edit with words (`audio-create` with `reference_audio_ids`), and Get the
  whole song (`audio-full-song`, free). Create menu and a Remix submenu (-3) in the context menu.
  The worker's `make` runs any creation tool and waits. `BLISSTUDIO_PROBE=remix-cover|extend|
  mashup|words` opens the window after 8 s, sending nothing. All untested against Suno (credits).
- Then (log entry 15, `test-milestone-5b.txt`): new songs are waited for until `complete` (a
  song only streaming has no Play button of its own on suno.com, so another song played); list
  rows update in place; plain words for "not an extension"; a mashup sings both songs' lyrics
  (`keep_lyrics`); Ctrl+E in the Play window opens Extend at that time (`Track::extend`). Upload
  audio (Create menu, IDM_UPLOAD; `worker::upload`: `audio-upload-create`, one PUT to
  `upload_url`, `audio-upload-complete`, wait) is untested against Suno.
  `BLISSTUDIO_PROBE=upload` opens the Open window, sending nothing; `BLISSTUDIO_PROBE_MS` sets
  the probe's delay. The user gave a 200-credit budget for development spending (entry 14, Q1).
- Milestones 6 and 7 (log entry 16, `test-milestone-6.txt`), built and tried against Suno with the
  probe (44 credits): Sound effect and Speech (`src\extras.rs`, IDD_SOUND, IDD_SPEECH), Get stems
  (IDD_STEMS; `worker::stems` polls `audio-stems-retrieve`), New song from a MIDI file
  (`worker::from_midi`, a multipart form to `upload_url`), Save as a MIDI file (refused: needs
  Premier). Upload audio works. A song Suno drops comes back as an error alone (`parse_song` makes
  it "error"). Probe kinds `sound`, `speech`, `stems`. The probe has `upload <file>` and
  `midi-in <file> [description]`, which hide every link. Its sign-in was renewed 3 December.
- Then (log entry 17, `test-milestone-7.txt`; 54 of the 200 credits spent): the list is
  LBS_EXTENDEDSEL (`chosen_all`, `select_only`, since LB_SETCURSEL fails on it; Ctrl+Up/Down and
  Ctrl+Space by hand); Delete, Restore, Download and playlist changes act on all chosen. Speech
  with typed words and no length gets `fitted_length`. Phase 5 rest: Song, About the music
  (`audio-analysis`, `suno::analysis_text`), Ask Suno (`audio-listen`, `audio-listen-wait`), and
  L / Shift+L in the Play window (`audio-lyrics-alignment`, `suno::parse_lines`, asked once a
  song in `ui::track`; first timing can take ~10 min). All free. `BLISSTUDIO_PROBE=list` shows a
  made-up list.
- Then (log entry 18, `test-milestone-8.txt`): stems download into "<name> stems" as WAV or MP3
  (`stems.rs` remembers the stems made, in `stems.json`, and My songs leaves them out; Suno marks
  nothing as a stem), asking before download credits (a never-downloaded song's stems cost one
  each). Discover (`View::Web(path, name)`, `Task::Browse`, `Task::Follow`): For you, Explore,
  Creators you follow, Find on suno.com (Ctrl+Shift+F), creators and playlists opened, read from
  suno.com's pages (`/api/unified/` replies heard by WATCH, plus the rows; the player bar's
  link is skipped). Someone else's song has `handle` set; creators and playlists are rows with
  status "creator" and "public-playlist". MCP answers "not found" for others' songs, so
  details come from the page. `BLISSTUDIO_PROBE=browse:<path>` reads a page after the probe
  delay. **Launch the app from Bash, not PowerShell's Start-Process: from PowerShell its
  browser has no network here** (status 13, host not resolved). Follow, likes and playlist adds
  of others' songs are untested (they reach real people).
- Then (log entry 19, `test-milestone-9.txt`): the Show tree fetches only on Enter or when focus
  leaves it within the window (NM_KILLFOCUS, then SHOW_TIMER checks GetFocus), never on arrows;
  Discover lists are kept in `web_cache` (by page; F5 drops one) and a list of several kinds gets
  tree branches (depth 2) for Songs, Creators, Playlists (`View::Web` path with `#songs` etc.);
  a queued list read replaces older ones. Trash changes wait for the rows, not just the reply;
  `rowLink` stops at the next row. MCP songs keep their `handle` unless it is the user's, so
  others' songs in the user's playlists work like Discover's. Stem links are paced (2.5 s) and
  retried on "too many downloads"; downloading the parent frees all its stems (proven), so the
  credit question offers that, and no credit is ever spent on a stem. Probe `browse:following:/@h`
  reads a following list; `tree.txt` in the data folder holds the tree's lines under a probe.
- Then (log entry 20, `test-milestone-10.txt`): Backspace (IDM_BACK) and Escape in the list go
  back through `app.back` (pushed by `open_discovered`, cleared by choosing in the tree); with
  none, Backspace goes up to the tree. Ctrl+Up/Down jump between kinds in mixed Discover lists
  (`jump_kind`). The stems credit question is `message::choose` (IDD_CHOOSE, three answers,
  Not now first) and `worker::StemSpend`. Unfollow (IDM_UNFOLLOW, `Task::Follow { on }`) is
  untested; More songs (IDM_MORE, Ctrl+M) rereads a page with more scroll rounds (`web_more`).
  Probe `stems-credit` shows the question. SendKeys' AppActivate moves focus to the tree: in
  key-driving scripts, activate once, then send keys alone.
- Then (log entry 21, `test-milestone-11.txt`): comments read from a song's page (Ctrl+Shift+C,
  `Task::Comments`; WATCH hears `/api/gen/<id>/comments`; signed in, the page shows 5 and a "Show
  more" button) into a `message::report` window; Write a comment (`Task::PostComment`) is
  untested. Search reads albums and genres too (status "album", "genre"; tree branches; Enter
  opens `/album/<id>` or `/genre/<name>`). Notifications (Ctrl+Shift+N, Account menu,
  `Task::Notifications`, `/a/api/notification/v3`): none seen yet, so items are read loosely and
  the page's lines are kept. Probe kinds `act:comments:<id>:<name>`, `act:notifications:x:x:`.
  Phase 6's self-update and release workflow wait on GitHub (entry 21, Q1).
- Then (log entry 22, `test-milestone-12.txt`): comments are read and written in one window
  (`src\comments.rs`, IDD_COMMENTS; Enter in the box posts, Enter on the comments does nothing).
  suno.com's comment box has no Post button: its onKeyDown posts on Enter without Shift, so
  `postComment` types the words and sends Enter; still untested. After posting, the comments are
  read again. Discover lists end with a "More from this page" row (status "more", `more_row`;
  Enter does Ctrl+M; not for following). Stems say at once that they may take a minute or two.
- Then (log entry 23, `test-milestone-13.txt`): releases v0.1.0-beta.1 (main as tested) and
  v0.1.0-beta.2 (this round) are drafts for the user to publish. Comments are typed and Enter
  pressed through the DevTools protocol (`type_keys` in web.rs: `Input.insertText`, then
  `Input.dispatchKeyEvent`), as the page ignores a script's Enter; still untested, and the
  classifier refused a blocked-post probe on a stranger's song. `BLISSTUDIO_PROBE_DRY=1` with
  `act:post-comment:<id>:x:<words>` types and posts nothing (proven). Song, Edit the song's text
  (F2 on the list, `src\songedit.rs`, IDD_EDIT_SONG, `audio-edit`; caption cannot be read, so it
  is sent only when typed), tried on a song and undone. Probe `edit-song` opens it. Visuals wait
  until after v1 (user, entry 22).
- Then (log entry 24, `test-milestone-14.txt`, branch `v1-features`): Make this song again, with
  changes (IDM_REUSE, `reuse_request`; Create in Custom, filled in); section tags in every lyrics
  box (`src\lyricskeys.rs`: Ctrl+T menu, `placing`; Ctrl+Shift+T, `whereabouts`); the guide's
  Getting started, three worked examples; Make your own voice (IDM_MAKE_VOICE, `voices-start`,
  opened in the user's browser; voices fetched again on WM_ACTIVATEAPP); voices and custom models
  in New song (Vocal gender box) and Cover/Extend (IDC_R_VOICE), through `create::Offer`;
  probes use `probe_offer` (made-up voice and model). The user's account has no voices or custom
  models. Comment sending and Make again are untested against Suno.
- Then (log entry 25, `test-milestone-15.txt`): comments post (proven by the user). Sign out
  also makes the internal browser forget suno.com (`web::forget_suno`, ClearBrowsingDataAll;
  proven on a copied browser folder with probes `forget` then `web-check`), so a free account
  can be tried. Create, Your voices (`src\voices.rs`, IDD_VOICES; `suno::voice_list`; Enter
  opens suno.com/voice/<id>; probe `voices`). Plan refusals get a plain hint
  (`mcp::tool_error_words`). Cover/Extend take no vocal gender, only `voice_id`. Next: the
  user's free-account test, then v1.0.0 (merge, push, draft release; entry 25, Q1).
- Then (log entry 26): the user's free-account test passed (no sounds, stems, downloads or MIDI on
  free; models default and v6-mini); plan refusals no longer say "plan" twice; the guide has "On a
  free Suno account". **Version 1.0.0** is released (merged to main, tagged, published;
  notes in `docs\release-notes-1.0.0.md`). Next: entry 26, Q1 (fixes, custom models, Visuals).
- Then (log entries 27 and 28, `test-milestone-16.txt`, branch `fixes-1.0.1`): a review of 1.0.0 with a
  plan the user agreed, in rounds: 1.0.1 (safety, built, untested by the user), 1.1 (focus, speech,
  comforts, the new guide), 1.2 (playing in the background). Drafts (`src\drafts.rs`, `drafts.json`):
  each window calls `open`, `keep` and `clear` (IDC_CLEAR, Alt+E); `used` once Suno has taken it
  (`UiEvent::Used`). Tools in `mcp::ONCE` are never sent twice (`Error::Unsure`, then
  `worker::look_for_new`). In web.rs a song interrupts a task that `reads()`, and waits for a change;
  queued tasks wait in `next_task` until `web::free()`. Always load a song's or a check's page with
  `load`, so an abandoned page's failure is not taken for it. Take songs with `chosen_songs` before
  any question. Find pushes onto `app.back`; going back drops the view from the tree. The window tests:
  `cargo test drafts_ -- --ignored --test-threads=1`, with `BLISSTUDIO_DATA` set. A WebView run killed
  by force leaves its folder locked for some seconds: close the app with WM_CLOSE instead.
- Then (log entry 29): the user passed test 16. `drafts::Clear` is `Defaults`, `Own` or `Back`; a draft goes
  once the songs are made (`drafts::ticket`, `used`), not when Suno takes it; a part of a Discover list
  is the same list, for the way back; Delete in the tree takes out a search or Discover list
  (`close_list`). Version 1.0.1 is merged, tagged and a draft release. Next: round 2 (1.1), with a
  prompt history (entry 29, Q1).
- Then (log entry 30, `test-milestone-17.txt`, branch `round-2`, not pushed): round 2. `ui.rs` is split into
  `src\ui\*.rs` (`lists`, `groups`, `website`, `discover`, `trash`, `making`, `playing`, `menus`, `probes`).
  What arrives while a window is open waits (`arrived`, `Waiting`, `catch_up`); the Play window holds nothing
  of `App` (`play_songs` posts, `play_window` opens); downloads and changes each go in a lane (`one_by_one`);
  `worker::doing()` is what Ctrl+G says; `costs.rs` measures what a song cost; `options.rs` is IDD_OPTIONS;
  `config.streaming_declined` and `betas`. **The probe variables (`crate::dev_var`) work only in a debug
  build.** The guide's Part 1 is new; Part 2 is the old text in order. Next: the user's answers, the prompt
  history (entry 29, Q1), the guide's remaining tutorials, then 1.1.
- Then (log entry 31, `test-milestone-18.txt`): 1.0.1 is published; 1.1.0 is built on `round-2`, not pushed. Prompt
  history (`src\history.rs`, IDD_HISTORY, Alt+P in New song, `history.json`); in web.rs an "error" from the page's
  player is `trouble`, a failure only after 8 seconds, and `stop()` ends a start still pressing Play; a song
  waits for a sign-in check. The guide has ten tutorials. The user says "earcons" and "continuous playback".
  The user passed test 18; **1.1.0 is published**. Next: 1.2, playing in the background, on `round-3`.
- Then (log entry 32, `test-milestone-19.txt`, branch `round-3`, not pushed): 1.2.0, playing in the background. web.rs
  has two hidden pages, `Page::Songs` and `Page::Tasks`, so tasks never wait for a song. The Play window is
  modeless (`listen::show` returns at once): F6 hides it (`leave`, `come_back`) and its timer goes on; `window()` is it
  while shown, `is_open()` a song at all, `in_use()` one that must not be interrupted. The main window hears
  WM_PLAY_OVER (`play_over`, `Session`). F6 to F12 (`key_for`, `Do`, `ask`) work in every dialog through the
  WH_MSGFILTER hook. While a window of the song's own is over it (`asking`), the track must not change.
- Then (log entry 33, `test-milestone-20.txt`, branch `round-4`): the user passed test 19; `round-3` is merged and
  pushed, **1.2.0 is not to be released until the user says so**: they are living with it, and adding to it. Music is
  lowered outside the Play window (`player::CEILING`, a ceiling over the song's own volume, never saved over it;
  `listen::lower_to`, `config.duck`, `duck_level`); context menus everywhere sensible (`ui::popup`, `listen::MENU`); File,
  Sign in using your own web browser (`app.own_browser`), which signs in the MCP connection only.
- Then (log entry 34, `test-milestone-21.txt`, still `round-4`): `src\mediakeys.rs` (Windows' media controls, SMTC, told by
  `listen::tell_keys`; WM_MEDIA_KEY, `listen::media`, silent when another program is in front; the page's own handling is off,
  `--disable-features=HardwareMediaKeyHandling`); Help, Report a problem (`report`, a GitHub issue page, versions only);
  a hidden page with nothing to do closes (`web::rest`: Tasks after 2 minutes, Songs after 10; `BLISSTUDIO_PROBE_REST` sets
  the look in ms), so a task's `outcome` and `found` are kept outside the page. TrySuspend was tried: suno.com does not wake.
  Tutorial 11. Own-browser sign-in is always presented as the limited, second choice. Later, if asked: saved styles, play next,
  notes on songs, an NVDA user's test.
- Then (log entry 35): test 21 passed, headset buttons included; `round-4` is merged and pushed.
- Then (log entry 36): Report a problem by email, copy or GitHub (`message::report_how`, IDD_REPORT; `REPORT_EMAIL` in `ui.rs`,
  the user's bulk address, agreed as public in entry 35, Q1), email tested by the user. **1.2.0 is published.** Each release has a
  Mastodon post, `docs\mastodon-X.Y.Z.txt`, which the user posts. Up to 5000 characters, no emojis
  (confusing with a screen reader), humble and engaging, with some background for newcomers. Next: entry 36, Q1.
- Then (log entry 37, branch `maintenance`): the maintenance workflow (see Maintenance, below). Its first run: `idempotency_key` is now listed as
  required by the tools that make songs, not yet enforced, and BlisStudio does not send it. Next: entry 37's questions, then 1.2.1.
- `BLISSTUDIO_PROBE=play` and `BLISSTUDIO_SILENT=1` let the a11y probe check the Play window.
  `BLISSTUDIO_PROBE=website:<song id>` plays a song through suno.com after 8 seconds, with no
  sign-in needed for a public song; `BLISSTUDIO_WEB_LOG=1` logs what the page says to `web.log`;
  `BLISSTUDIO_PROBE_END=1` jumps near the end. `BLISSTUDIO_PROBE=sign-in` opens Suno's own
  sign-in in the WebView after 8 seconds, to check focus with the a11y probe (`-Mode watch`); it
  signs nothing in. `spike\web-probe` shows how suno.com's page is built.
- The probe's own sign-in in `test-data` was renewed by the user on 3 December; it refreshes
  itself. If a refresh is refused, `cargo run -- login` needs the user in the browser.
- Public on GitHub, github.com/ldefontenay/blisstudio (log entry 22), with `phase-2` merged into
  `main`. `.github/workflows/build.yml` builds and tests each push; a tag `vX.Y.Z` makes a draft
  release (blisstudio.exe, blisstudio.zip). `guide.yml` puts `src\help.html` on GitHub Pages, only when
  run by hand: **after publishing a release, `gh workflow run guide.yml`** (`main` can be ahead of the release).
  Help, Check for a newer version (`src\newer.rs`, from VidFetch, reqwest) installs a release;
  started with `--updated`, the new copy waits for the old one to close. Ask before pushing, and
  before any release. Never put private details in anything committed; the user's name in LICENSE
  and the exe's version information is agreed (log entry 2, Q4).
- Playback: the MCP gives no stream address. A song downloaded once streams free from fresh
  `audio-download` links (proven); any other plays through suno.com's player, when the user turns
  that on (log entries 1 and 4). suno.com streams in pieces through its own service worker, so
  there is no plain address to give BlisStudio's own player.

## Maintenance

- **"Let's maintain BlisStudio", or anything like it, means the `maintain-blisstudio` skill** (`.claude\skills\maintain-blisstudio`): load
  it, say that the maintenance workflow is starting, and follow it. `python maintenance/check.py` is its check-up (a minute or two,
  no credits, no window; it makes and deletes one playlist of its own); `src\live.rs` holds the live checks; `maintenance\seen.json` and `docs\suno-tools.json` are the baselines.
- **A new feature that talks to Suno brings its check with it**: `docs\browser-map.md` and `src\live.rs` for the hidden browser,
  `docs\feature-map.md` for the MCP server. The aim is to need the hidden browser less and less.

## Editing practice

Python edit scripts: write the `.py` with the Write tool, with raw strings (`r'''...'''`). Bash heredocs
mangle backslashes, and a backslash-newline in a Rust string inside a non-raw Python string is swallowed.
PowerShell splits JSON arguments with spaces when passing them to a program; use Bash for probe calls.

Sibling projects are the reference for house style and code to reuse: `..\NoteFetch` (sign-in,
`mcp.rs`, worker, errors, sounds, guide), `..\VidFetch` (window, menus, player, announcements,
updates, workflows). Read them freely; never modify them from a BlisStudio session. Each reused
module carries a note saying where it came from.

## Working with the user

- The user is blind and uses JAWS. **Findings, plans and questions go in `log.md`, with the newest entry at
  the top.** Each question is followed by an `ANSWER:` line. Keep terminal replies short and point to the file.
- Manual tests go in `test-milestone-N.txt`: plain text, one step at a time, each followed by `ANSWER:`,
  plus an "ANYTHING ODD:" line in each section. Never put manual steps in chat.
- Load the `accessible-windows-apps` skill before any UI work, and run its probe before asking the user to test.
- Every item with things to do has a context menu, and each menu item shows its key ("structured discovery and
  self-paced learning", milestone 19 test). A new list or window gets one too.
- Do not grey out a control to express a constraint: every control stays enabled and says what it did.
  **Menu items are the exception**: those that cannot apply are greyed out as the menu opens, in the
  `WM_INITMENUPOPUP` handler.
- Spending: ask before any probe or test that spends song credits, download credits or Visuals
  credits, and say how many. The user agreed to small test spends (log entry 1).

## Non-negotiable constraints

1. Accessibility is the product. Everything must be usable without sight.
2. Real Win32 controls from an rc.exe dialog template. No drawn-UI toolkit.
3. Keyboard first. Every state change the user causes is audible or announced. A finished song plays
   an earcon and is announced; whether it then plays is a setting.
4. Small. Prefer Windows built-ins (Media Foundation, waveOut, DPAPI) to crates.
5. Talk to Suno only through its official MCP server, except where the user has agreed otherwise in
   `log.md`. Never fake browser headers or copy cookies from the user's browser.
6. Never spend a download credit without the user choosing Download; playing never spends one.
   Enter on a song that cannot be streamed opens its suno.com page, without asking.
7. A download is written under a temporary name and renamed when whole.
8. Secrets (tokens, client IDs, signed links) are never printed, logged or committed. Tokens live in
   `%APPDATA%\BlisStudio\auth.bin`, encrypted with DPAPI.

## Commands

```
cargo build / cargo run / cargo build --release
cargo test <name>          # a single test
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
# The probe (from spike\suno-probe); replies go to test-data\phase-0, which git ignores:
cargo run -- discover | login | probe | status | refresh
cargo run -- raw <tool> '<json arguments>' <file.json>
cargo run -- rpc <method> '<json params>' <file.json>
```

## Session hygiene

- Use a branch for each phase. Docs-only changes can go straight to `main`.
- Commit in small steps. Ask before pushing. Say plainly what is untested.
- Never commit songs, stems, test-data or build output.
- When testing the app, point `APPDATA` and `LOCALAPPDATA` at scratch folders so the user's own
  sign-in and settings are untouched.

## Provenance and licences

- **NoteFetch**, **VidFetch**: same author, MIT; code reused with a note in each module.
- **plaud-cli** (MIT, Lee Gonzales): the sign-in and MCP client, by way of NoteFetch.
