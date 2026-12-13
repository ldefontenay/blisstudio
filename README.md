# BlisStudio

An accessible interface for [Suno](https://suno.com), built for screen reader users first: make
songs, sounds and speech, remix them, listen, and look after your library, with the keyboard and
real Windows controls.

A single Windows program. No installer and no runtime to install. It talks to Suno through Suno's
own MCP server, and plays songs through suno.com's own player when you choose to.

**This is an early version, and is still being built and tested.** There is no release to
download yet. When there is, it will be on [this repository's releases page][releases], and
BlisStudio's Help menu will be able to check for newer versions.

[releases]: https://github.com/ldefontenay/blisstudio/releases

Tested with JAWS. BlisStudio is not made or endorsed by Suno. Suno is a trademark of Suno, Inc.

## What it does

- **Your songs**, liked songs, playlists, workspaces and the trash, in a tree and a list. Find,
  details, likes, publishing, and moving to the trash and back.
- **Play** any song in a window of its own, with speed, seeking, and a timed-lyrics read-along.
- **Create, Ctrl+N**, in simple or custom mode, with the advanced settings. A sound and an
  announcement say when a song is ready, and it can play by itself.
- **Remix**: cover, extend from any time, mash up, edit with words, get the whole song, and your
  own audio uploaded.
- **Sound effects and speech.**
- **Stems** downloaded into a folder as WAV or MP3, and **MIDI** in and out.
- **About the music** (tempo, key, sections), and **Ask Suno** a question about a song.
- **Discover**: For you, Explore, creators you follow, and Find on suno.com, with songs,
  creators, playlists, albums and genres. Follow, comments, and notifications.
- **Download** MP3 or WAV. A download credit is only ever spent when you choose Download.

## Building

Windows 10 or 11, Rust stable, and the Windows SDK (for rc.exe).

```
cargo build --release
```

The program is `target\release\blisstudio.exe`. `PLAN.md` is the plan; `log.md` holds what was
found and decided, newest first.

## Licence

MIT. See `LICENSE`. The sign-in and the MCP client come from NoteFetch, and through it from
plaud-cli by Lee Gonzales, also under the MIT licence.
