# BlisStudio

An accessible interface for [Suno](https://suno.com), built for screen reader users first: make
songs, sounds and speech, remix them, listen, and look after your library, with the keyboard and
real Windows controls.

A single Windows program. No installer and no runtime to install. It talks to Suno through Suno's
own MCP server, and plays songs through suno.com's own player when you choose to.

## Download

**[Download blisstudio.exe][exe]** or **[blisstudio.zip][zip]** (the same, zipped, which Microsoft
Edge objects to less). Windows 10 or 11, 64-bit.

Nothing to install: put it in a folder of its own and run it. It needs a Suno account, and uses
Microsoft Edge WebView2, which comes with Windows. Help, Check for a newer version keeps it up to
date. **The [BlisStudio guide](https://ldefontenay.github.io/blisstudio/userguide/) walks you
through it.**

BlisStudio is not signed with a code-signing certificate, so Windows SmartScreen may show "Windows
protected your PC" the first time; More info, then Run anyway, gets past it, once. Download it only
from [this repository's releases page][releases].

[exe]: https://github.com/ldefontenay/blisstudio/releases/latest/download/blisstudio.exe
[zip]: https://github.com/ldefontenay/blisstudio/releases/latest/download/blisstudio.zip
[releases]: https://github.com/ldefontenay/blisstudio/releases

Found a problem, or have an idea? Choose Help, Report a problem, to write an email, or
[open an issue][issues].

[issues]: https://github.com/ldefontenay/blisstudio/issues

Tested with JAWS. BlisStudio is not made or endorsed by Suno. Suno is a trademark of Suno, Inc.

## What it does

- **Your songs**, liked songs, playlists, workspaces and the trash, in a tree and a list. Find,
  details, likes, publishing, and moving to the trash and back.
- **Play** any song in a window of its own, with speed, seeking, and a timed-lyrics read-along.
- **Listen in the background**: leave a song playing while you browse, write, or work in another
  program. Your keyboard's or headset's play keys work, and the music is lowered under your screen
  reader.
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
