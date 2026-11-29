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
  See log entry 3 and `test-milestone-2.txt`. Milestone 3: playlist management.
- `BLISSTUDIO_PROBE=play` and `BLISSTUDIO_SILENT=1` let the a11y probe check the Play window.
- Committed locally only. The repository is not on GitHub yet; the user wants it public, like
  VidFetch. Never put private details in anything committed; the user's name in LICENSE and the exe's
  version information is agreed (log entry 2, Q4).
- Playback is the open question: the MCP gives no stream address. A song downloaded once can be
  streamed free afterwards from fresh `audio-download` links (proven); see log entry 1.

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
