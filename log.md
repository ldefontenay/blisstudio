# BlisStudio log

Newest entry at the top. Each question is followed by an `ANSWER:` line.

## Entry 1 — What Suno's MCP server can do, and how BlisStudio can play songs (2026-11-29)

### The probe

`spike\suno-probe` is NoteFetch's Plaud probe pointed at Suno. You signed in once in the browser.
Suno let BlisStudio register itself, with no key or approval needed, and gave every permission
asked for. The access key lasts 15 minutes and renews itself.

The server has 61 tools, 5 built-in pages for chat apps, and 2 prompts. Between them they cover
nearly all of suno.com:

- creating songs, simple or custom, with the advanced controls, voices, custom models and Max Mode;
- Cover, Extend, Mashup, Get whole song, and editing a song by describing the change;
- stems, two or twelve;
- MIDI in and out;
- uploading audio;
- Sounds and Speech;
- analysis: tempo, key and sections;
- timed lyrics, word by word;
- a free "ask about this song", 200 a day;
- the library, search, likes, playlists and workspaces;
- publishing and remix settings;
- account and credits;
- all of Visuals.

`docs\feature-map.md` lists each tool and where it will go in BlisStudio.

Missing from the server: deleting songs, comments, the public feed, following, and other people's
profiles.

What was spent:

- **A test song:** a 30-second instrumental on v6-mini cost 10 credits and made two songs, both
  titled "BlisStudio probe". You have 2,490 credits left.
- **A test download:** the first download of one of those songs used a download credit, leaving
  26. Asking again for the same song was free.

### Playing songs

No tool gives an address to stream from, not even for a song just made. What I found:

1. **A song downloaded once streams free afterwards.** `audio-download` then answers at once, with
   no credit, giving a link that lasts an hour. The link allows seeking, so VidFetch's player can
   stream from it: no file is kept, and seeking and speed work. Each time you play, BlisStudio asks
   for a fresh link.
2. **A song never downloaded** answers "requires credit". As you asked, Enter then opens its
   suno.com page in your browser, without asking, and Download stays its own command.
3. **Through a browser inside BlisStudio**, which is what you suggested. This would use WebView2,
   the Edge engine that is part of Windows 11, as an invisible window that BlisStudio controls.
   - You would sign in to suno.com in it once. Its window would be shown for that only, and it is a
     normal web page, so JAWS reads it as Edge does.
   - To play, BlisStudio would load the song's page in that hidden browser and drive the page's own
     player: play, pause, seek, speed and volume. It would read the position back, so all
     BlisStudio's keys and announcements still work.
   - This is a real browser, signed in as you, playing your own songs as suno.com does. Nothing is
     faked or copied from your own browser. It would stream every song, free, even one still being
     made.

   The costs of option 3:
   - Suno's terms forbid "robots, scraping, or similar data gathering". Playing your own songs
     through Suno's own player gathers no data, but it is automation of their site. It is a grey
     area, not clearly allowed. The account at risk is yours, so this is your decision. Making it
     an option you turn on would keep the decision visible.
   - It breaks when Suno changes its site. I would keep it in one module, so it is easy to fix, or
     to remove once Suno adds streaming.
   - Signing in to Google inside an embedded browser is often refused by Google. Suno's other
     sign-ins (email, Apple, Discord, Microsoft) should work. Which do you use?
   - The sound comes from Edge, not VidFetch's player. Speed keeps its pitch, as in a browser, but
     the "skip silence" mode would not be available there.
   - It adds a little to the program, as the WebView2 engine is already in Windows.
4. **Asking Suno.** Their sign-in server already lists a `create:playback` permission, which is not
   yet offered to the MCP. Streaming may be coming. A short note from you, as a blind user building
   an accessible client, could help. I can draft it.

My suggestion:

- Build 1 and 2 first, in phase 2. They work today and are within the rules.
- Build 3 in phase 2b if you choose it, as an option in Options: "Play songs through Suno's
  website".
- Send the note in 4 now.

### Project files

`CLAUDE.md`, `PLAN.md` and this log are now in place, in the same form as VidFetch and NoteFetch.
`docs\suno-tools.json` holds the tool list, with a readable version in `suno-tools-summary.txt`.
Your sign-in and Suno's replies are in `test-data`, which git ignores.

Nothing is committed yet. I have not yet created the git repository.

### Questions

**Q1.** Option 3, the browser inside BlisStudio: shall I build it, as an option, in phase 2b? Or
wait to see whether Suno adds streaming?

ANSWER: Build it in phase 2b. This is a real useability /quality of life issue and I'm willing to take the risk for the cause and to explain myself to Suno if needed.

**Q2.** Which do you use to sign in to suno.com: Google, Apple, Discord, Microsoft, email or phone?
This decides whether option 3's sign-in will work.

ANSWER: Apple currently. Could change to email if needed.

**Q3.** Shall I draft the note to Suno asking for a stream address in the MCP?

ANSWER: Yes please, and find out whom to send it to, especially if they have an accessibility contact.

**Q4.** May I create the git repository and make a first commit, on `main`, of the project files,
`docs` and the probe? No test data is included. I would not push anything.

ANSWER: Yes

**Q5.** The two test songs, "BlisStudio probe", are in your library. No tool can delete them. Keep
them for testing playback in phase 2, or delete them on suno.com when you like?

ANSWER: Keep for now.
