# BlisStudio log

Newest entry at the top. Each question is followed by an `ANSWER:` line.

## Entry 37 — The maintenance workflow, and what its first run found (2026-12-28)

**It is set up.** Say "let's maintain BlisStudio" in this project: Claude confirms that the workflow is starting, then goes through it.
It is on the branch `maintenance`, not pushed. No credits were spent, and the released program is unchanged.

**BlisStudio 1.2.0 works with Suno today,** in everything the check-up could try. One thing should be mended soon: see "To mend".

### How it works

VidFetch has a written check-up, for YouTube, with live tests. This follows it, with one command that does the routine part:

- **The check-up** takes about 45 seconds. It only reads, shows no window, makes no sound, and leaves your own BlisStudio alone. It uses
  BlisStudio's own code to read Explore, a creator, a playlist and comments, and to play, jump and pause a song.
- **Suno's server** is compared, word by word, with the last time: new tools, tools gone, and anything newly required.
- **`docs\browser-map.md`** lists each thing that still needs the internal browser, and what would replace it. The aim is to empty it.
- **Suno's developer API**: its site is watched, and the questions to answer once it opens are written down.
- **New features bring their own checks.** The check-up complains if something new uses the browser and is not in the list.

I also added these: known security faults in the libraries BlisStudio uses, reports on GitHub, GitHub's builds, Suno's
release notes, the date of Suno's terms, and, every three months, the guide's facts, updating, and screen reader checks.

### What the first run found

**Suno's server** has 64 tools, 3 more than on 29 November. None has gone. **Nothing new replaces the internal browser yet.** New:

| New | What it could mean for BlisStudio |
|---|---|
| Models v6.1 and v6.1-wild, for paid plans | Nothing to do: BlisStudio takes the list of models from Suno |
| Your albums, and their songs | Albums could be added to the Show tree. Making and publishing them is still only on suno.com |
| What stems, MIDI and sounds cost | BlisStudio could say the price before the first time, not only after |
| A warning when Suno replaces an artist's name in your description | BlisStudio could tell you. It says nothing now |
| Ask Suno can now give a song's notes and chords | It may work already, by asking. Untried |
| A holiday collection to cover | A small extra |

**Suno's developer API is not open to the public.** Its site, platform.suno.com, now shows a sign-in page, "Make music with the Suno API", with no
documents or prices that I can see without signing in. In late October Suno told Music Business Worldwide that it was still a
test for chosen partners; I read that in another company's summary. The page speaks of making songs, covers and mashups, and not of
libraries or playlists, so even when it opens it may not do all that the present server does.

**Spin,** Suno's new way of reshaping songs, is only in its phone apps. The server does not offer it.

### To mend

1. **Soon: a key Suno now requires when making songs.** Its server lists it as required for the eight tools that make songs, stems, sounds and speech.
   BlisStudio does not send it. I checked three of the eight with requests that could make nothing: Suno does not insist yet. On the day it does,
   making songs would stop for everyone. It also has a benefit: after a lost connection, BlisStudio could safely ask again without paying twice.
2. **The stems question is probably out of date.** BlisStudio offers "Stems alone" at one download credit each. Suno now says that one credit
   opens the song and all its stems. I did not try it, as it would spend a credit.
3. **A library with known faults** (serde_json, which reads Suno's answers). From the descriptions the risk to BlisStudio looks small, and the mend is a simple update.

### Two things to know

- **Suno's terms** (3 September 2026) forbid "data mining, robots, scraping, or similar data gathering". Reading suno.com's pages in the internal browser may
  come under that; I cannot say how Suno sees it. It is one more reason to move to the official server whenever we can.
- **Not checked:** search, the trash, notifications and For you, as the check-up's own browser is not signed in to Suno; changing playlists; and the
  program's windows, as nothing in them has changed.

### Questions

**Q1.** Shall I make version 1.2.1 with the three things to mend? It would come with a short test for you, and the first song made with it would cost
about 10 credits.

ANSWER: Yes

**Q2.** Would you sign in the check-up's own BlisStudio, once? The steps are in `test-maintenance-1.txt`.

ANSWER: Yes

**Q3.** Once it is signed in, may each check-up also make an empty playlist called "BlisStudio check", rename it, make it public for a few seconds, then
private, and delete it? That is the only way to know that those still work. Nothing else of yours is touched, but that part is untried.

ANSWER: Yes

**Q4.** Would you sign in to platform.suno.com with your Suno account, and tell me what it offers you? Only you can see past its sign-in page. Please do not buy
anything or make a key yet.

ANSWER: Yes. I can also authorise you to do a self-drive to explore.

**Q5.** Which of the new things would you like, if any: albums, prices said beforehand, the artist's name warning?

ANSWER: I believe all could be useful, with the object of offering parity with the website.

**Q6.** May I merge `maintenance` into `main` and push it? It releases nothing.

ANSWER: Yes


## Entry 36 — Reports by email, and 1.2.0 released (2026-12-28)

**1.2.0 is released,** as you agreed, with reports by email added. The online guide is updated with it. The Mastodon post is in
`docs\mastodon-1.2.0.txt`, for you to post.

**Help, Report a problem** now offers three ways, with a short explanation of each first:

- **Write an email,** where Enter goes: a new email in the person's email program, to your bulk address, with the subject,
  the headings and the versions filled in. If Windows has no email program, the text is copied instead, and BlisStudio says so.
- **Copy for an email,** for those who read their email on a website.
- **Use GitHub,** as before.

The address is in the program, the guide has the three ways, and nothing is sent until the person sends it. To
change the address one day takes one line, and a new version.

**You have not tried this part, as it was built after test 21.** I checked the window with the accessibility probe, and that
the copied text is right. I did not press Write an email, as it would have opened your own email program. When you have a
moment, please press it once: if anything is odd, I will mend it in a 1.2.1.

**Later the same day:** you tried Write an email, and it works well.

No credits were spent: still 54 of the 200.

### Question

**Q1.** What next? I suggest waiting a week or two for what users say, then choosing from their reports and the ideas kept for
later: saved styles, "play next", notes on songs, and a test by someone who uses NVDA.

ANSWER:


## Entry 35 — Test 21 passed, and reports without GitHub (2026-12-26)

Test 21 is all good, headset buttons included. `round-4` is merged into `main` and pushed, as you agreed. 1.2.0 is still not
released: that waits for you to say so.

### Reports from people who do not use GitHub

You are right that GitHub is a hurdle: an account, then a page made for programmers. These are the ways round it:

| Way | For the person reporting | For you |
|---|---|---|
| **Email, to an address only for this** | Easiest: everyone knows how, and you can write back | One address to set up. It will be public, so some spam |
| A web form (Microsoft or Google Forms) | No account needed; a few boxes to fill in | You can only answer if they leave an address. I would need to check how the form reads with a screen reader |
| A mailing list or group | They must join first | Users can help each other, but it needs looking after |
| BlisStudio sends the report itself | Easiest of all | Needs a server to receive them, to run and keep safe. Too much for now |

**I suggest email first, with GitHub kept as the second choice.** Report a problem would ask which, with email as the
default. It would open the person's email program with the address, the headings and the versions filled in. Many people read
their email on a website, where that does nothing, so a third button would copy the address and the headings, to paste
into any email.

For the address, a free one at Outlook.com, Gmail or Proton Mail, named after the work and not after you, is enough. One
address could serve BlisStudio, VidFetch and NoteFetch, with the app's name in each subject line. Please do not use your
personal address: it would be in the program and on GitHub, for good.

This is small to build once there is an address. Nothing is started.

### Questions

**Q1.** Shall I build it that way? If so, which address? Once it is written here it will be public with the next push, so write it
only when you are happy with that.

ANSWER: Yes, do it that way. I've already provided my bulk gmail address, laurentd@gmail.com, for other projects and haven't had any problems, so please use that for now.

**Q2.** Is there anything else you want in 1.2.0, or have you found anything while living with it? The ideas left for later are
saved styles, "play next", and notes on songs.

ANSWER: No, happy for the current feature set to be released as is now post tests.


## Entry 34 — Media keys, Report a problem, a listening tutorial, and less memory (2026-12-26)

Everything from your answers is built, on the branch `round-4`. It is not pushed, and 1.2.0 is still not released.
**It is ready for you to try: `test-milestone-21.txt`.** No credits were spent: still 54 of the 200.

### Your two questions

**Could the sign-in from your own browser be copied to the internal one?** Technically, sometimes. I advise against it, and
we ruled it out at the start, for these reasons:

- Your browser keeps its sign-ins encrypted, so that no other program can use them. BlisStudio would have to break into that
  store, which is exactly what password-stealing programs do. Antivirus programs look for it, and people would be
  right not to trust an app that did it.
- Chrome and Edge keep making it harder, so it would break often.
- The sign-in BlisStudio does get from your own browser is a pass for Suno's official connection only. It does not open
  suno.com's pages, so it cannot be turned into the other kind.

Signing in once in the internal browser is the safe way to the same result, and it lasts.

**Can the two internal browsers use less memory?** Yes, a good deal. They are two pages of one browser, with one sign-in, but
each page of suno.com is large. BlisStudio now closes a page that has nothing to do, and opens it again by itself.

| What BlisStudio's hidden browser uses | Before | Now |
|---|---|---|
| A song playing, just after reading a list | about 660 MB | the same |
| A song playing, 2 minutes after the last list | about 660 MB | about 370 MB |
| No song for 10 minutes, and nothing else asked | about 660 MB | nothing |

The cost: the first song after those 10 minutes took about 4 seconds to start in my test, instead of 1 to 3. A paused song keeps
its page. I also tried putting the page to sleep instead of closing it, but suno.com did not wake up properly.

### What is new

- **Media keys.** Play or pause, next, previous and stop work in any program, as do most headsets' buttons. Windows
  decides which program they are for, so other music players keep them when BlisStudio has no song. In another
  program BlisStudio says nothing when you press them; in BlisStudio they say what F7 and F9 say. These keys also went
  straight to suno.com's hidden page before, behind BlisStudio's back. That is now turned off.
- **Report a problem,** in the Help menu. It first says that reports are public and need a free GitHub account, then opens
  the page with headings to write under. Only the versions of BlisStudio and Windows are filled in.
- **Tutorial 11, Suno's music in the background.** Listening is now also in "Start here" ("I just want to listen"), What
  BlisStudio is, the table for people who know suno.com, Discover, the README and the release notes.
- **Signing in with your own browser is clearly the second choice.** The menu item now ends in "(limited)". Its question
  begins by saying that Sign in to Suno is the best choice for nearly everyone, and Enter there is now Cancel. The guide and
  the release notes say the same.

### Not tried

A whole sign-in with your own browser, a real headset, and NVDA. While testing, my script opened the pages of public songs
on suno.com in your web browser a few times: you can close them.

### Question

**Q1.** May I merge `round-4` into `main` and push it to GitHub? It would not release anything, and the online guide would
stay as it is.

ANSWER: Yes


## Entry 33 — Your first list for 1.2, and thoughts on what comes next (2026-12-25)

**1.2.0 is merged into `main` and pushed, and not released.** I will release it only when you say so. The online guide used
to update itself at each push, which would have described 1.2.0 before anyone could have it. It now waits for a release.

Your list is done, on the branch `round-4`, not pushed. **It is ready for you to try: `test-milestone-20.txt`,** which is
short. No credits were spent: still 54 of the 200.

### What changed

- **F6 says nothing** when you leave a song playing.
- **The music is lowered outside the Play window,** to 30 percent, on from the start. All options has a check box for it,
  and the level, from 5 to 100 percent. F11 and F12 outside the Play window change that level and keep it. The volume
  you use in the Play window comes back when you do. "Outside" means after F6: going to another program with the Play
  window open does not lower it.
- **"Pause/resume"** in the Playing menu.
- **Sign in using your own web browser,** in the File menu, for the user who asked. Your usual sign-in is unchanged. See below.

### Context menus, checked one by one

| Where | Before | Now |
|---|---|---|
| Songs | Yes, some keys missing | Also About the music, Ask Suno, Save as MIDI, and the stems' files |
| Creators, playlists, albums, genres | Yes | The same, with the keys for the page and the link |
| Show tree | Only on playlists and workspaces | Every line: show it, fetch it again, or find |
| An empty list | Only a refusal | New song, Find, Fetch again, Back |
| Play window | None | Everything its keys do |
| Lyrics boxes | Windows' own | The same, with the section tags and "Which section am I in?" |
| Your voices | None | Open its page, copy its link, make a new one |
| Prompt history | Yes | No change |

To give the menus keys to teach, the list has five new ones. Ctrl+E, Ctrl+B and Ctrl+K do what they do in the Play window:
extend, about the music, and ask Suno. Ctrl+O opens the song's page, and Ctrl+C copies its link. Comments and
notifications are plain text to read, so they keep Windows' own menu.

### Signing in with your own browser

It works for what goes through Suno's official connection: songs, playlists, credits, creating and downloading. It
**cannot** cover what BlisStudio does on suno.com's own pages: streaming, Discover, comments, notifications, the trash, and
renaming or deleting playlists. Those need BlisStudio's internal browser signed in, and another browser cannot hand its
sign-in over. We agreed never to copy it. BlisStudio explains this before it opens the page.

So it suits exactly the people you describe: those who play songs in their own browser, or make voices there. Anyone can
still choose Sign in to Suno later and have everything. **I have not tried a whole sign-in this way,** as it needs an
account: that is step 7 of the test. The same route was already there, for when the internal browser cannot start.

### Two faults found and mended

- **"suno.com could not be reached" just after starting,** which I could not explain in entry 32. BlisStudio was opening a
  page of its own over the song's. It could have happened to anyone playing a song in the first seconds.
- **Streamed songs started at full volume** for about a quarter of a second. Lowered music would have made that plain.

### Custom models and Visuals: are they worth it?

- **Custom models:** trained on suno.com, on some plans, with your own songs, so that new ones sound more like you. That
  is worth it to someone with a body of their own recordings and a sound to keep. BlisStudio already offers any
  you have, in the Model box. I would add nothing until a user asks.
- **Visuals:** cover pictures and videos. For a blind musician the use is sharing: most places people post music want
  a video or a picture. One command, "Make a video to share", might be worth it. The rest would be hard to judge without
  sight. It spends Visuals credits, and I have not checked what Suno's tools can do. I would wait here too.

### What I would do instead

In the order I would choose. None of it is started.

1. **Report a problem,** in the Help menu: opens a report on GitHub with the version filled in, and nothing private. You
   have users now, and this makes hearing from them easy. Small.
2. **Media keys:** the play and next keys many keyboards have, working even when BlisStudio is not in front. The natural
   next step after leaving a song playing. Small to medium.
3. **Saved styles:** name a style you like, such as "my folk sound", and pick it in New song, Cover and Extend. Prompt history
   keeps what you sent; this keeps what works. Medium.
4. **Play next:** a key that puts a song in line after the one playing, from any list. Medium.
5. **Notes on songs:** a line of your own on any song, such as "good chorus, weak ending", said with it in the list and
   found by Find. With many takes of the same title, this does what a glance does for others. It would be kept on your
   computer only. Medium.
6. **An NVDA user's test.** BlisStudio is built to speak through NVDA, but as far as this log shows only JAWS has been
   used to test it. If one of your new users has NVDA, a round with them would teach us most of all.

### Questions

Q1. Which of these ideas would you like, if any, while you live with 1.2?

ANSWER: 1 and 2, the rest for later.

Q2. Lowering the music is on from the start, for everyone. Is that right for new users, or should it start off?

ANSWER: Right for feature to be on by default.

## Entry 32 — Songs go on playing while you do other things (2026-12-24)

**Version 1.1.0 is published**, as you asked, with the Mastodon post in `docs\mastodon-1.1.0.txt`. I have not posted it.

Playing in the background, item 28, is built on the branch `round-3`, as version 1.2.0. **It is ready for you to test:
`test-milestone-19.txt`.** Nothing of it has been pushed. No credits were spent: still 54 of the 200.

### How it works

- **F6 in the Play window leaves the song playing** and goes back to the list. F6 again brings the window back, and
  so does Enter on the song that is playing. There is a button for it too. Escape still stops the song, as you agreed.
- **Keys that work in every BlisStudio window,** so you can pause without leaving your lyrics: F7 pauses or goes on,
  Shift+F7 stops, F8 says what is playing, F9 and Shift+F9 are next and previous, F11 and F12 are quieter and louder.
  The same are in a new Playing menu, Alt+Y.
- **Discover, the trash, comments and playlist changes no longer wait for a song to end.** Songs now have a hidden
  page of their own. This also deals with Explore arriving only after Escape, which you met in test 16.
- **It keeps quiet.** When one song follows another out of sight, the new name is not said. A song that fails is said.
  Read-along is silent until you go back to the Play window.
- **New songs do not interrupt** one that is playing. If you paused it, they play as usual.
- **Songs marked with Delete** go to the trash when you leave the Play window, as when you close it.

I also mended a fault that was already in 1.1: if a song ended while a question window of its own was open, such as Ask
Suno, BlisStudio could have crashed. I found it by reading the code; nobody has reported it.

### What I checked

With two public songs, muted and signed out, in the running app: a song streamed without a gap while Explore was read; all
the keys worked in the Play window, the list, All options and a question; one song followed another out of sight, and the
last one ended quietly; closing BlisStudio while a song played worked. The 101 automatic tests pass, and the
accessibility probe found nothing wrong in the Play window.

**Not tried:** a downloaded song left playing, comments and trash during a song, and the keys while typing in New song. They
need your sign-in, and are in the test. JAWS has not been heard with any of it.

**Two things to know:**

- Two hidden pages use more memory than one: about 900 MB for both, by Windows' own count, which counts shared
  memory more than once.
- Once, just after starting, a song said "suno.com could not be reached". It did not happen again in three tries. I
  made BlisStudio try again where I could see a cause, but I cannot be sure that was it.

One of my tests opened a song's page on suno.com in your own web browser. You can close that tab.

### Questions

Q1. If the test goes well, shall I merge this into `main`, push it to GitHub, and publish version 1.2.0?

ANSWER: Murge and push, but don't release yet. I may want to round this version out a bit more over the next few days.

Q2. After that, which would you like first: custom models, or Visuals?

ANSWER: Undecided. These features don't really excite me at the moment and I need to understand the value they might provide more clearly. Let me know your thoughts re any other features or refinements. This is turning out to be a really good app and has already gathered positive feedback from new users, including an experienced blind developper. 

## Entry 31 — Version 1.1.0 is ready to try (2026-12-24)

Thank you for your answers. Everything agreed for 1.1 is now built, on the branch `round-2`. A short test is in
`test-milestone-18.txt`. Nothing has been pushed. No credits were spent by me: still 54 of the 200.

- **The song that "could not be played", and then played** (test 17, step 7). There were two faults. BlisStudio gave
  up at the first error from suno.com's player, even one it gets over by itself; now it presses Play again and
  gives it 8 seconds. And after giving up, it went on pressing Play out of sight, which is why the song played.
  I also found that a song asked for while the sign-in was being checked did not wait for the check. I
  worked these out from the code. With a public song, I checked that a passing error no longer stops it, and that a
  song waits for the check. I could not make your exact message happen again.
- **Your wording:** "Continuous playback", "Play earcons" and "Offer test versions when checking for updates". The
  menu matches, and so does "Earcon volume".
- **Prompt history:** in New song, Alt+P. Your answer to entry 30 was to add it, and entry 29, Q1 was still blank, so I
  built what I suggested there: the last 50 prompts, in a plain file, forgotten on signing out. Delete takes one
  out. It starts empty, and fills as you create.
- **The guide is complete:** your point about finding your own way of working is in "Start here". There are five more
  tutorials: fix one line, make a song longer, a hummed tune, your own voice, and stems for a music program.

All 101 automatic tests pass. The accessibility probe found nothing wrong in the prompt history window. I checked putting
a prompt back, and deleting one, in the running app with made-up prompts. **I have not carried out
tutorials 6 to 10 step by step with real songs,** as they cost credits: they are written from the windows
themselves and from what your earlier tests showed.

**After the test:** the prompt history has a context menu to use, copy or delete a prompt, and Ctrl+C copies. The Delete key
already deleted one; I checked it with a real key message. The Mastodon post is in `docs\mastodon-1.1.0.txt`.

### Questions

Q1. If the short test goes well, shall I merge this into `main`, push it to GitHub, and publish version 1.1.0?
The release notes are in `docs\release-notes-1.1.0.md`.

ANSWER: Yes. Also write a mastodon post explaining the changes from the previous release in a way that will be attractive to users.

Q2. After that comes 1.2: songs that go on playing while you do other things. Is that still what you would
like next?

ANSWER: Yes for now.

## Entry 30 — Round 2 is built, with the first half of the new guide (2026-12-24)

Items 9 to 21, 29 to 39 and your two File Explorer ideas are done, on the branch `round-2`. **It is ready
for you to test: `test-milestone-17.txt`.** Nothing of it has been pushed. No credits were spent: still 54 of the 200.

**The 1.0.1 draft release is ready for you to publish** on GitHub, as you agreed in entry 28.

### What changed: focus and speech

- **Nothing interrupts your typing.** What finishes while a window is open gives a sound and a few words. If it
  has a window of its own, that opens once you close the one you are in.
- **Focus stays put.** The song you are on, and the songs you chose, stay so when the list changes or is
  fetched again. The tree keeps its place, and its open branches.
- **Going back shows the old list at once,** on the same song, with nothing fetched. Delete in the tree
  taking out a search was already in 1.0.1.
- **Several downloads or playlist changes** go one after another, in order, with one question for all the
  download credits.
- **The context menu** holds only what fits the row. The Remix submenu's letter is now I.
- **A song's state** ("still being made", "failed") comes right after its title.
- **Closing BlisStudio** during a download, an upload or a change asks first.

### What changed: comforts

- **In the Play window, Ctrl+L likes the song, and Delete marks it for the trash** (29). It goes there when you
  close the window, as suno.com's page is busy playing until then. Delete again takes the mark off. There
  is no other question.
- **New song says the cost** (30), in its first line, as do Cover and the others. Suno gives apps no price, so
  BlisStudio measures what the last one took. Until it has seen one, it says "usually 10".
- **Ctrl+G, What is going on** (31), in the View menu and the Play window.
- **Options, All options** (32): every setting in one window, with the download folder.
- **Streaming stays off** once you turn it off (33). **An empty library** says to press Ctrl+N (34).
  **Test versions** are offered only if you ask, in All options (35).

### What changed: underneath

- At start, your account, credits, songs and playlists are asked for together (36), so your songs should show sooner.
- Lyrics timing stops being asked for once you leave a song (37).
- The largest file is now ten, and my testing commands are gone from the released program (38).

### The guide

The first half is new. It has contents with links, "Start here" for three kinds of reader, the words you will meet,
five tutorials, a table for people who know suno.com, and "When something goes wrong". Tutorial 2,
describing the song you want, is the one I most want your opinion on. The descriptions of everything
follow as Part 2, in a better order and brought up to date, but not rewritten yet. Still to come: more
tutorials (fix one line, make a song longer, a hummed tune, your own voice, stems for a music program).

### What I checked, and what I could not

- All 99 automatic tests pass, as do the 3 that open the real windows. The accessibility probe found nothing wrong
  in the Options window. In the running app, signed out and with made-up songs, I checked focus, going
  back, the menus, the questions, and marking songs in the Play window.
- **Not tried for real, as it needs your account or credits:** several downloads, several playlist changes, the
  measured cost, the quicker start, liking from the Play window, a marked song reaching the trash, and
  closing during a download. The test covers most of these.

The history of prompts waits for your answer to entry 29, Q1.

### Questions

Q1. If the test goes well, shall I add the history of prompts and the rest of the guide before releasing 1.1,
or release 1.1 as it is and put them in 1.2? I suggest adding them first.

ANSWER: Yes, add them first.

Q2. Is the guide's new half the right shape and tone? Please say if anything is too long, too simple or
too chatty, before I write the rest in the same way.

ANSWER: Its good.

## Entry 29 — Your milestone 16 answers, and the 1.0.1 draft release (2026-12-24)

Thank you: nearly everything passed. What you raised is mended, and in 1.0.1:

- **Clear puts everything back to the defaults** (step 3): Simple, no words, every setting, and the
  workspace. In Cover, Extend, Mash up and Edit with words the settings go back too, and the song's
  own style stays. In Edit the song's text, its own words come back, as before.
- **The box is empty once the song is made** (step 19). Until then the words stay, so nothing is lost
  if Suno fails. The settings you used stay for the next song. The same goes for Sound effect and
  Speech, though Speech keeps its style of speaking, as it did before.
- **Getting out of a Discover search** (step 12). Choosing Creators under the search in the tree made
  BlisStudio forget the way back. It is now taken as part of the same search: Backspace goes
  from the creator to the creators, then to the list you started from, and the search leaves the tree.
- **Delete in the tree** takes out a search, or anything opened from Discover, that you left there. It
  asks nothing, as nothing on suno.com changes. This was planned for 1.1. The tree's context menu
  has it too. I also mended a trap beside it: Delete on something in the tree that is not a playlist
  could offer to delete the playlist in the list.
- **Explore arriving only after Escape** (step 13) is as designed for now: the song and Explore share one
  internal browser. Playing in the background (1.2) has to solve that anyway.

What I checked: all 92 automatic tests, the tests that open the real windows, and the way back and
Delete in the real tree, with made-up lists. **Not tried for real:** New song emptying after Suno has made
a song, as that costs credits. No credits were spent.

**A history of prompts** is a good idea, and I have put it on the list for 1.1. Until then, Create, Make this
song again, with changes, brings back the words of any song you have.

### Questions

Q1. What should the history of prompts hold? I suggest the last 50 things you sent to New song, in a
list you open from New song, where Enter puts one back in the window. It would be a plain file on
your computer, like the drafts, and signing out would forget it.

ANSWER:

## Entry 28 — Round 1 is built: version 1.0.1 (2026-12-24)

Thank you for your answers. Items 1 to 8, the guide's mistakes (22 to 24) and your point about
Ctrl+F are done, on the branch `fixes-1.0.1`. **It is ready for you to test:
`test-milestone-16.txt`.** Nothing has been pushed or released. No credits were spent: still 54 of
the 200.

### What changed

- **What you type is kept** (3): in every window that makes or writes something, on Escape, when
  Suno refuses, and after closing BlisStudio. The Remix windows, Edit the song's text and comments
  keep a draft for each song. Clear is Alt+E in all of them, and asks first. In the Remix windows
  Weirdness had that letter, so it is now Alt+D.
- **Publishing** (1) changes only the song the question names. **Trash** (2), and New playlist with
  several songs, use the songs you chose, whatever happens to the list meanwhile.
- **Never paid for twice** (4): if the connection is lost while creating, BlisStudio looks in your
  library for up to a minute and says what it found. Waiting for a song also survives a short loss
  of connection now.
- **No more jam** (5): a list being read stops for a song, and is read afterwards. A change, such as
  moving to the trash, finishes first, and the song waits for it.
- **Signing out** (6) forgets everything of the account, drafts too, as you may share the computer.
  The question says so when there are drafts.
- **F5** (7) and **signing in** (8) no longer get stuck. A cancelled sign-in leaves your list alone.
- **Ctrl+F** works like File Explorer's search: Escape or Backspace goes back to the list and song
  you were on, and the search leaves the tree. The same goes for anything you go back from in
  Discover. To keep one of those in the tree, choose another list in the tree instead.
- **The guide:** signing in comes first, the wrong steps are put right, and it says plainly what goes
  through suno.com's own pages. The README no longer says "early beta".

### What I checked, and what I could not

- All 89 automatic tests pass, 10 of them new. Three more open the real windows, type in them,
  close them and open them again; they pass too. The probe found nothing wrong in five of the
  windows with the new button.
- I made item 5 happen in the real app, signed out and muted, by playing a song from Explore over a
  list being read. That showed two more faults, now mended: the stopped page's error was taken for
  the song's, so it would not play, and it could also make the sign-in check say "not signed in".
- **Not tried for real:** a connection lost at the moment of creating, as I cannot do that safely
  with your credits. Its parts are tested. Trash, publishing, Find and signing out need your
  account, so they are in your test.

### For later

- I found your Claudio and Clipman tutorials. I will read them before writing the new guide, in
  round 2.
- The list and tree could go further towards File Explorer. Going back could show the old list at
  once, instead of fetching it again, and Delete in the tree could remove a Discover search. I
  suggest both for round 2.

### Questions

Q1. If your test goes well, may I merge this, push it to GitHub, and make the draft release 1.0.1
for you to publish?

ANSWER: Yes.

Q2. Should the two File Explorer ideas above go into round 2?

ANSWER: Yes please.

## Entry 27 — A critical review of version 1.0.0, and a plan to go through together (2026-12-23)

You asked for a critical look at the code, the design and the guide, as a blind screen reader user
would meet them, and a plan before any change. **Nothing in the app or the guide has changed.** No
credits were spent and nothing was sent to Suno.

How I did it: I read all the code and the guide, and ran the automatic checks. All 79 tests pass (5
more need a real sound file or your Windows account, and were skipped). **The faults below come
from reading the code.** I have not made them happen in the running app, so each one gets
confirmed before it is mended. I tried to check where focus lands in New song with the probe, but
the window did not open in my test copy, so item 22 is from the code too.

Every item has a number, so you can answer with "yes to 1 to 8, not 14".

### In short

- The foundations are good: real Windows controls, labels in the right order, plain error
  messages, safe answers first, sounds, and speech that reaches both JAWS and NVDA. None of that
  needs redoing.
- **Eight faults should be mended soon**, as they can touch the wrong song, spend credits twice,
  lose your writing, or stop part of the app working until it is restarted. I suggest a 1.0.1 for
  them.
- The commonest annoyance is likely to be **focus moving, or a window opening, when you did not
  ask for it**.
- The biggest improvement would be **letting music play while you do other things**.
- The guide is accurate on most things, but its first example is wrong, and it reads as a
  reference book more than a way in.

### Part 1. Mend first (suggested for 1.0.1)

1. **Publishing can publish more than it asks about.** With several songs chosen, the question
   names one song, but all the chosen ones are made public.
2. **Move to trash can take the wrong songs.** With several chosen, BlisStudio remembers their
   places in the list, not the songs. If new songs arrive while the question is open, the places
   shift. They can be restored from the Trash, but it should never happen. BlisStudio could also
   close by itself.
3. **What you type is lost on Cancel or Escape.** New song says "What you typed is kept for next
   time", and it is not. The Remix, Speech, Sound effect, Edit the song's text and Comments windows
   lose it too, without a word. Also, if Suno refuses a cover or an extension, the lyrics typed
   for it are gone. I suggest keeping a draft for each window, even after closing BlisStudio.
4. **A song could be made, and paid for, twice.** When the connection fails in the middle of a
   request, BlisStudio sends it again, up to three times. That is right for reading a list, but
   wrong for making something: the first request may have arrived. Instead it should look in your
   library, and tell you what it found.
5. **Playing a streamed song can jam changes on suno.com.** If you start one while the internal
   browser is busy, such as while songs move to the trash or a Discover list loads, that work is
   dropped without a word. Everything after it (trash, Discover, comments, renaming) then waits
   for ever, until BlisStudio is restarted.
6. **Signing out leaves some of the last account behind** until BlisStudio closes: Discover lists,
   voices, custom models, and what was last typed. This matters when two people share a computer.
7. **Get the list again (F5) can stay refused.** If the connection fails at the wrong moment, F5
   says it is already fetching, for as long as BlisStudio is open.
8. **Signing in can wait for five minutes.** Browsers sometimes open a spare connection and send
   nothing on it. BlisStudio would wait on that one and miss the real reply. Also, any refusal when
   renewing the sign-in, even "too many requests", is taken to mean you must sign in again.

### Part 2. Focus and speech

9. **Focus jumps in the list after a removal.** When a song reaches the trash some seconds later,
   the list goes to where it was, even if you have moved on. The next Enter or Delete then acts on
   a different song. Focus should stay on the song you are on.
10. **Focus jumps in the Show tree.** When the lists are refreshed, the tree goes back to the list
    being shown, and a branch closes if its count has changed.
11. **Windows open while you are typing.** Answers, details, credit questions and the Play window
    open as soon as they are ready, even in the middle of a lyric in New song. I suggest they wait:
    a sound and "Ask Suno has answered" now, and the window once you close the one you are in.
12. **Downloading several songs stacks questions,** one for each song needing a credit, each on top
    of the last. One question would do: "4 of these 10 need a download credit each. Spend 4?"
13. **"One after another" is not true for downloads and playlists.** They all start at once, so
    songs can go into a playlist in the wrong order, and Suno may refuse some.
14. **Several songs chosen are lost as a choice** when the list refreshes or a new song arrives.
15. **The way back misses Find.** After Ctrl+F, Escape does not go back to the list you were in.
16. **Menus.** In the context menu, "Edit the song's text" and "Remix" share the letter X. In the
    Song menu, "Make private" and "Save as a MIDI file" share V. On someone else's song the context
    menu offers things that only refuse, and leaves out Follow, Comments and Songs by this creator.
17. **Rows that are not songs,** such as creators or "More from this page", can be sent to Like,
    Copy link or Add to playlist.
18. **Say what matters first in a row.** "Still being made" and "failed" come last, after the style,
    length and date. I suggest straight after the title.
19. **Ctrl+T and Ctrl+Shift+T count long lines wrongly.** A lyric line too long for the box wraps,
    and each piece counts as a line. The line number is then too high, and a tag can land in the
    middle of a sentence.
20. **Closing the Play window can freeze BlisStudio** for some seconds if a downloaded song is
    still opening on a slow connection. JAWS would hear nothing meanwhile.
21. **Small things:**
    - A song being ready plays the same sound as a list arriving. A special one for it is in the
      app, but never used.
    - A second WAV or MIDI file of the same name is called ".mp3" at its end.
    - "Playing the first" is said even when a Play window is already open and nothing plays.
    - If one of the two takes fails, nothing says so.
    - Closing BlisStudio during a download, an upload or trash changes gives no warning.
    - Volume when streaming goes back to full each time BlisStudio starts.
    - A long upload on a slow connection may be cut off at 90 seconds. This needs a test.
    - The README still says "This is an early beta".

### Part 3. The guide

22. **Example 1 is wrong at its second step.** It says focus is on Simple, and to press Tab to reach
    the description. Focus is already in the description, so Tab leaves it. Example 2 has you press
    Enter after adding the Verse tag, but you are already on a new line.
23. **The examples come before Signing in,** which they need. Signing in should be step one.
24. **Streaming contradicts itself:** "off until you turn it on", then "signing in turns it on". About
    and the introduction say BlisStudio works through Suno's official connection, without
    mentioning the internal browser. Both should say so plainly.
25. **It never explains Suno's own words.** Weirdness, style influence, variety, Max Mode; cover,
    extend or edit with words; playlist or workspace; song credits or download credits.
26. **It says how to describe a sound effect, but not a song,** which is what most people want.
27. **It is dense:** no list of contents, some very long paragraphs, and the Play window's keys are
    in the text rather than the table of keys.

The shape I suggest, keeping what is already well written:

- **Contents**, with a link to each part, and three ways in: "I'm new to Suno", "I know suno.com",
  "I know BlisStudio".
- **Your first song in five minutes:** sign in, make it, hear it. Nothing else.
- **Describing the song you want:** a simple recipe (kind of music, mood, voice, instruments), with
  good and weak examples to compare, and what to change when Suno gets it wrong.
- **If you know suno.com:** a table of what you know there and where it is here.
- **Recipes,** each a few steps: choose between two takes; fix one line of a song; make a song
  longer and join it up; turn a hummed tune into a song; sing in your own voice; get stems into a
  music program.
- **Suno's words explained,** a short glossary.
- **When something goes wrong:** no sound, a song that opens in the browser, no credits, a song
  that failed, signing in again.
- **Tips for JAWS and NVDA,** then the reference parts, with keys grouped by window.

### Part 4. Making it nicer to use

28. **Play in the background.** Today the Play window must close before you can do anything else. I
    suggest that closing it can leave the song playing, with a few keys in the main window to
    pause, go on and hear what is playing. Then you could browse, write lyrics or read comments
    while listening. This is the biggest piece of work here, and needs the most testing. Trash and
    Discover also use the browser that plays streamed songs, so they need a second hidden page or
    must wait. I would try that out first.
29. **Choose between two takes in the Play window:** like, or move to trash, without leaving it. After
    making a song, that is what everyone does next.
30. **Say the cost before Create.** New song says what you have, but not what this will take.
31. **"What is going on":** one command that says what is being made, downloaded or waiting.
32. **An Options window,** with the download folder in it. Today that means editing a text file.
33. **Respect streaming being turned off.** Signing in again turns it back on. One sign-in for both
    was your decision and stays; this only remembers a "no".
34. **An empty library should say** "Press Ctrl+N to make your first song", not only name suno.com.
35. **Betas only for those who ask.** At present every user of 1.0 would be offered the next beta.

### Part 5. Speed, and the code itself

36. **Start quicker.** Your account, credits, downloaded songs and list are fetched one after
    another. Fetching them together should show your songs sooner.
37. **Fewer needless requests.** Playlists, voices and models are fetched again after each song of a
    large change; once at the end is enough. Lyrics timing goes on being asked for, up to ten
    minutes, for songs you have skipped.
38. **Tidy the largest file.** `ui.rs` is about 6,500 lines, and the released program contains my
    testing commands, some of which change an account. They only work if someone sets them up on
    purpose, but they do not belong in a release.
39. **A safer way to handle the main window's data.** Items 2 and 11 share a cause: the code can
    change the same data twice at once while a question is open. Mending that properly
    prevents more faults of this kind.

### The order I suggest

- **Round 1, version 1.0.1:** items 1 to 8, and the guide's wrong steps and contradictions (22 to 24).
  A short test for you, mostly without credits.
- **Round 2, version 1.1:** focus and speech (9 to 21), the safer data (39), and the small comforts
  (29 to 35). The tidying (36 to 38) goes along with it.
- **The guide,** written alongside round 2 and read by you part by part (25 to 27).
- **Round 3, version 1.2:** playing in the background (28), on its own, as it touches the most.
- Custom models and Visuals after that. This also stands in for entry 26, Q1, unless you would
  rather have one of those sooner.

### Questions

Q1. Do you agree with the order: 1.0.1 for safety, 1.1 for focus and comforts with the new guide,
then playing in the background? Is there any item you would drop, or move earlier?

ANSWER: I agree, happy with the order you suggest.

Q2. When something finishes while you are typing in another window (item 11), what would you like? I
suggest a sound and a short announcement, with its window opening when you close the one you are
in. The other way is that it never opens by itself, and you fetch it with a key.

ANSWER: Sounds good.

Q3. For playing in the background (item 28), should Escape in the Play window stop the song, as now,
with another key to leave it playing? I suggest that, so nothing you know changes.

ANSWER: Yes.

Q4. Should what you typed be kept only until BlisStudio closes, or on your computer until you use it
or clear it (item 3)? I suggest on your computer, with a Clear button in the window. Your lyrics
would then be in a plain file in BlisStudio's own folder.

ANSWER: Sounds great.

Q5. The guide: does the shape in part 3 suit you? Which recipes would you add, and are there things
you found hard at the start that it should say?

ANSWER: I like the shape you suggest. See if you can find the tutorials file I created for Andre Loui's Clipman and Shaun Preece's Claudio, which are a good source of inspiration for the hands-on structured discovery I like to use.

Q6. As a daily user, what annoys you most in BlisStudio that is not in this list?

ANSWER: New app, still need to live with it forr a while. However, it could be good to see whether the list and tree view could be optimised to work more like Windows Explorer. E.g. ctrl+f to find songs opens a new branch at the bottom of the tree and one can't get rid of it. Think through how to do that -- pressing escape or backspace to get out of the search results without having the tree remaining altered. I haven't rubbed along with the app sufficiently to propperly understand my preferences and use-case frictions.

## Entry 26 — Your answers: the free account, and version 1.0.0 (2026-12-23)

Thank you for the free-account test (`test-milestone-15.txt`). As you said it is good enough for
a first release, and asked me to publish it (entry 25, Q1), **BlisStudio 1.0.0 is released**, and
is the latest release on GitHub. No song credits were spent: still 54 of the 200.

### What your test found, and what changed

- **The plan said twice.** Suno's own words already named the plan ("Your suno.com plan doesn't
  include Sounds"), and BlisStudio then said "Your Suno plan may not include this". Now, when
  Suno has said so, BlisStudio adds only "Account, Get more credits on suno.com, shows Suno's
  plans."
- **Downloads on a free plan.** The message named a menu item wrongly, and did not say why there
  were no download credits. On a free plan it now says: "... Suno's free plan has no download
  credits, so it cannot be downloaded. It still plays in BlisStudio if you stream songs using the
  internal browser, in the Options menu."
- **Your voice's page.** The guide now says what More actions offers: Edit, Share and Move to
  trash, as you found.
- **Songs in your own voice take longer,** several minutes on a free plan. The guide now says to
  wait for the ready sound.
- **New in the guide: "On a free Suno account"**, from your test: what works, what the free plan
  does not include (sound effects, stems, downloads; MIDI needs Premier), and the two models it
  offers.

### Version 1.0.0

- Merged into main and pushed to GitHub, with the tag v1.0.0. GitHub built and tested it, then
  made the release; I wrote its notes in plain words, as VidFetch's are (they are also in
  `docs\release-notes-1.0.0.md`), and published it.
- Your beta.2 copy, or any beta, finds it with Help, Check for a newer version.

### What comes after version 1

From your earlier answers: custom models (entry 25, Q3), then Visuals, Suno's images and videos
(entry 22). Anything you or other users find in 1.0.0 comes first.

Q1. Which would you like next: fixes from what users report, custom models, Visuals, or
something else?

ANSWER:

## Entry 25 — Your answers: your own voice, a free account, towards version 1 (2026-12-20)

Thank you for the answers to entry 24 and `test-milestone-14.txt`, and for the comments working at
last. The test is `test-milestone-15.txt`: trying BlisStudio with a free Suno account. No song
credits were spent: still 54 of the 200.

### Your answers, in short

- Q1, beta.3: none, as you said. The next release is v1.0.0.
- Q2, before version 1: you would like to try what works on a free Suno account. That is the new
  test, and I have made it possible (below).
- Q3, custom models: we explore them after version 1.

### Male or female in Cover (your test, step 9)

Cover and Extend offer only "Suno chooses" or your own voices, because Suno's tools for cover and
extend take no vocal gender, only a voice. New song is the only one where Suno takes Male or
Female. For a cover sung by a man or a woman, say so in Style, such as "female vocals". The guide
now says so.

### Managing your voices (your question)

What Suno lets apps do with voices is only to list them, with each one's name, description, and
whether it is yours and public, and to sing in them. There is no way for an app to play, rename or
delete one. So:

- **New: Create, Your voices...** lists your voices and those you have loved, such as
  "Accessibility test My Voice - Dec 20, yours, private. Just testing the recording workflow with
  Jaws." Enter on one opens its own page on suno.com, in your browser. "Make a new voice" is in
  the same window.
- I read your test voice's page, signed in, pressing nothing that changes anything. It has a
  **Public** switch (off), **Create with Voice**, **Favorite this Voice**, **More actions**, and a
  player. I could not open More actions from a script, so I cannot say what is in it; renaming and
  deleting are most likely there. If you look, please say what you find (test step 9).

**Loving other creators' voices:** yes, I think your impression is right. A voice made public has
its own page with "Favorite this Voice", and Suno lists the voices you have loved alongside your
own; its tool for finding voices also finds "any public one they may sing in". suno.com's own
Voices page also says "For your use only... only you can use it to create" of your own recording,
so a voice stays yours unless you make it public. I have not seen a public voice of someone else
to prove it.

Your note on headsets is now in the guide: a headset keeps JAWS's speech out of the recording and
out of the check that the voice is yours.

### Found and fixed: Sign out left suno.com signed in

To try a free account, you sign out and sign in with the other account. I found that this would
have gone wrong: **Sign out** forgot BlisStudio's own sign-in to Suno, but BlisStudio's internal
browser stayed signed in to suno.com. Signing in again then goes through that browser, so it
would most likely have signed you straight back in to your own account, without asking.

Now Sign out also makes the internal browser forget suno.com. I proved it on a copy of
BlisStudio's browser folder, while BlisStudio was closed: signed in before, then forgotten, then
signed out when BlisStudio started again. The copy is deleted.

### Plan refusals said plainly

A free account will meet refusals, such as Male or Female needing a paid plan. BlisStudio already
says these in Suno's own words. When those words are about the plan, it now adds: "Your Suno plan
may not include this. Account, Get more credits on suno.com, shows Suno's plans." I do not know
Suno's exact words for these, so your test will show whether this catches them.

### Questions

Q1. After the free-account test, and anything it finds, I will make **v1.0.0**: merge this work
into main, push it to GitHub, and make the release as a draft, with release notes in plain words,
for you to publish, or for me to publish if you say so here. Is that right?

ANSWER: Yes, please publish it for me.

## Entry 24 — Your answers: Make again, section tags, a worked example, your own voice (2026-12-14)

Thank you for the answers to entry 23 and `test-milestone-13.txt`. The test is
`test-milestone-14.txt`. No song credits were spent: still 54 of the 200.

### Can you change the words of a song? (your question)

Partly. **Edit the song's text** changes the lyrics Suno keeps with the song: those shown on its
suno.com page, those L and Shift+L read in the Play window, and those a cover sings by default.
It does **not** change what is sung: the audio stays as it was made. To have new words sung:

- **Edit this song with words** (Remix menu), such as "change the second line of the chorus to
  ...": Suno makes a new song that keeps the rest of the old one's audio. It costs song credits.
- **Cover this song**, with your new lyrics typed in: the whole song sung again, in its style.
- **Make this song again, with changes** (new, below): a new song from the old one's words.

### The releases, and updating (test steps 1 to 3)

I published both drafts for you, as you asked: **v0.1.0-beta.2** is now the latest release, and
the README's Download links reach it. I then tried updating for real, in a scratch folder: beta.1
said "BlisStudio v0.1.0-beta.2 is available", installed it, started again by itself with
"BlisStudio is updated to version 0.1.0-beta.2", and the next check said "This is the latest
version". The new copy matched the release exactly. So steps 1 to 3 need nothing more from you.

For next time, I can publish drafts for you whenever you say so in the log, as I did this time,
so you need not find GitHub's Edit control at all.

### Comments (test step 5)

Thank you for trying. I think the copy you tried was built before my last change to posting,
made early on 14 December. I found why posting failed, and changed it; the copy you test now has
the change:

- suno.com's comment box belongs to the page's own code, which keeps the words as a draft and
  posts that draft on Enter. BlisStudio's scripts could not reach that code at all, so the page
  never knew about the words, whether typed or not.
- BlisStudio now has the browser run a small fixed script of its own inside the page's code. It
  gives the draft your words, checks they arrived, and asks the page to send them, as Enter does.
  If the page's code has not yet taken the box over, it waits for it, up to 10 seconds.
- It knows a comment was posted only from suno.com's reply, or from the box emptying.

I tried it twice with a dry run, which posts nothing: the draft took the words and was cleared
again. Sending is still **untested**, as only a real comment proves it. Please try test step 4,
on a song of your own if you can; if it fails, BlisStudio now quotes what suno.com said.

### New: Make this song again, with changes (idea 1)

**Create, Make this song again, with changes**, also first in the context menu's Remix submenu,
opens the New song window in Custom, with the song's title, lyrics, style and model filled in.
Change what you like, then Create. It makes a new song from those words, not from the old
one's sound; suno.com calls this "reuse prompt". It works on other people's songs too, from what
their page shows. Untested against Suno, as it spends credits; filling in the window is checked
by a test.

### New: section tags in every lyrics box (idea 2)

In the lyrics boxes of New song, Cover, Extend, Mash up and Edit the song's text:

- **Ctrl+T** opens a short menu of the tags Suno reads: Intro, Verse, Pre-chorus, Chorus, Bridge,
  Hook, Instrumental break, Outro and End, each with its letter, such as V for Verse. The one
  chosen goes on a line of its own: after the line, if you are at the end of one, with you on a
  new line below it; before the line, if you are in it; or on an empty line, there. BlisStudio
  says "Verse added", or "No tag added" if you press Escape.
- **Ctrl+Shift+T** says where you are, such as "Chorus 2, line 3", "On the tag Verse", or "A
  blank line, in Bridge".

I checked the menu and where tags go with the probe, in the Edit window; what is said is checked
by tests, but not by ear.

### New: Getting started, in the guide (idea 5)

The guide (F1) now begins with three worked examples, as NoteFetch's tutorials do: a song from a
few words, your own lyrics with section tags, and making it again with changes. Each says what
you will learn, the steps with what you will hear, and what just happened.

### New: your own voice (idea 3)

**Create, Make your own voice, on suno.com...** asks Suno for its voice page and opens it in your
own browser. Suno lets apps use voices, but making one is done on suno.com: it needs a recording
of you singing, at least 10 seconds, then a check that the voice is yours. I read the page,
signed in, without pressing anything: it is suno.com's Create page, whose Voice button opens
"Create a Voice" with three buttons, Record, Upload Audio and Select from library, and Suno's
advice (a quiet spot, at least 10 seconds, sing in the style you want). Those buttons have
names; I cannot tell from here how well recording goes with JAWS.

When you come back to BlisStudio, it asks Suno for your voices again. Your voices, and those you
have loved on suno.com, are then offered:

- in New song, in **Vocal gender, or your own voice**, after Male and Female;
- in Cover and Extend, in a new **Voice** box (Alt+O);
- in Speech, as before.

A voice always sings, so with Instrumental ticked, BlisStudio says so and takes you to the box.
Your account has no voices yet, so this is checked with made-up ones in the probe, and
**untested** against Suno.

### Custom models (idea 4, explored)

On suno.com, some plans can train a **custom model** on your own songs, so that new songs sound
more like yours. Suno lets apps list them and make songs with them, but not train them; training
is done on suno.com. Your account has none, own or shared. As it cost little, the Model boxes of
New song and the Remix windows now offer any you have, after Suno's own, as "Your model" and its
name. Nothing more is planned unless you would like it (Q3).

### Questions

Q1. Shall I make **v0.1.0-beta.3** from this round, a draft as before, so that you can update to
it from beta.2 with Help, Check for a newer version? That would also try updating once more, from
your own copy.

ANSWER: No, you've tested the functionality and I trust that it works.

Q2. For **v1.0.0**: what is left, as I see it, is a comment posted for real (test step 4), and
anything you find in this test. Once those are settled, I will make v1.0.0 as a draft, with
release notes in plain words, as you agreed in entry 23. Is there anything else you would like in
version 1?

ANSWER: I'd like to test what works on a free Suno account.

Q3. Custom models: is this worth more for you, such as a page in the guide on training one on
suno.com, or is listing them enough?

ANSWER: I'd be interested in exploring the usecase. Maybe after releasing v1?

## Entry 23 — Your answers: posting comments, the first releases, towards version 1 (2026-12-13)

Thank you for the answers to entry 22 and `test-milestone-12.txt`. The test is
`test-milestone-13.txt`. No song credits were spent: still 54 of the 200.

### Two releases, as drafts (Q1: "Yes")

- **v0.1.0-beta.1** is what you tested in entry 22, as merged into main. It is a draft on GitHub,
  with blisstudio.exe and blisstudio.zip.
- **v0.1.0-beta.2** adds everything below. It is a draft too.

Drafts are seen by no one but you. To publish one, open its page on GitHub
(github.com/ldefontenay/blisstudio/releases), choose Edit, then Publish release. Please leave
"Set as a pre-release" unticked. If it is ticked, the README's Download links, which point to the
latest release, do not reach it.

To try updating for real (test step 1): publish beta.1, download it into a folder of its own, and
start it. Then publish beta.2, and in beta.1 choose Help, Check for a newer version.

### Posting a comment (your test, step 3)

Your comment did not post, and BlisStudio said nothing was wrong. I found out why, with posting
blocked in my copy so that nothing reached suno.com:

- BlisStudio's words did reach the box, and the page took the Enter.
- But the page sent nothing to suno.com. It can tell a key pressed by a script from a real one,
  and ignores the script's.
- BlisStudio had thought it posted because the words showed on the page. They were only in a
  hidden copy of the box, kept to size it.

So BlisStudio now types the words and presses Enter through the browser's own keyboard, which the
page cannot tell from yours. I tried the typing half with a dry run, which types and posts
nothing: your words arrive in the box in a quarter of a second. Posting is decided only by suno.com's
reply, or by the box emptying, so a hidden copy can no longer fool it.

I tried a second time with posting blocked, to see what happens after Enter. Claude Code's own
safety check stopped me, as a mistake there could have posted on a stranger's song. So pressing
Enter is **untested**. Please try it on a song of yours (test step 3).

### Focus in the comments window (your test, step 1)

You found focus in the box to write in, not on the comments. BlisStudio now puts it on the comments
again once the window has fully opened, at the top. The probe found it there.

### New: edit a song's title, lyrics and description

**Song, Edit the song's text**, or **F2** in the list, opens one window:

- **Title**;
- **Lyrics**, where Enter starts a new line;
- **Description on its suno.com page**: suno.com shows it under the song. Left empty, it stays as
  it is, as Suno does not let BlisStudio read it.

Save sends only what you changed. It is free, and it changes the words, not the music. Suno times
new lyrics again for the read-along (L in the Play window). This was in the plan's phase 2 ("edit
details") and was missing. I tried it on your untitled qawwali: renamed, then back to "Untitled".

### Your Visuals questions (Q2)

1. **Yes, Suno makes a cover image for every song by itself**, as it makes the song. BlisStudio
   does not show them, as there is nothing to hear in them.
2. **Agreed: Visuals after version 1.** Images and videos matter less to blind users, and they
   spend Visuals credits.

### What blind users find hard on Suno (your idea: a search)

I read the American Foundation for the Blind's review of Suno (AccessWorld, spring 2025), an
AppleVis thread ("Suno accessibility is falling apart, piece by piece"), and a 2026 test of 30 AI
tools with a blind user, which rated Suno "largely inaccessible". What they found, and where
BlisStudio stands:

- **No sign when a song is ready; you have to keep checking.** BlisStudio: a sound and an
  announcement, and it can play by itself.
- **Unlabelled buttons; buttons named only by a number**, such as comments and likes.
  BlisStudio: every control is named, which the probe checks each round.
- **The model menu and the instrumental and custom checkboxes cannot be reached** with NVDA or
  VoiceOver. BlisStudio: ordinary Windows controls in the Create window.
	- **Focus jumps away from dialogs**, such as while lyrics are written. BlisStudio: focus stays
  where you are.
- **Filters with no word of which is chosen.** BlisStudio: the Show tree and Find.
- **Choosing several songs is made for a mouse.** BlisStudio: Shift and Ctrl with the arrows.
- **Extend adds fields with no word that they appeared.** BlisStudio: Extend has a window of its
  own. (BlisStudio cannot crop, as Suno's tools have no way to.)
- **No volume control**, on suno.com's player. BlisStudio: the Play window has one.
- **Deleting songs keeps getting harder.** BlisStudio: Delete, and the trash.
- **Replacing a section of a song is hard**, with nothing to help line new lyrics up with the old.
  BlisStudio cannot replace a section, as Suno's tools have no way to. What it has is Extend from
  any time, and the timed lyrics (L), which say where each line falls.
- **"Reuse prompt" is hard to use.** BlisStudio: see idea 1.

So BlisStudio already covers most of it. Ideas of my own for version 1, for you to choose from (Q1):

1. **Make again with changes**: the Create window, filled in with a song's own style, lyrics and
   settings, to change and send. suno.com calls this "reuse prompt", which the AppleVis users
   found hard.
2. **Section tags while writing lyrics**: in the Create window's lyrics box, a key that adds
   [Verse], [Chorus], [Bridge] and so on, and one that says which section the cursor is in.
3. **Make your own voice**: opens suno.com's page for it, where you record and verify. Once made,
   it is in the Create window's voices. suno.com's recording page may not be easy to use; I have
   not looked yet.
4. **Custom models**, for plans that have them: in the Create window, beside the models.
5. **A first-run tour in the guide**: a worked example from signing in to the first song,
   in NoteFetch's form. That is the plan's phase 8.

### Questions

Q1. Which of ideas 1 to 5 would you like in version 1? My suggestion: 1, 2 and 5, which help most.
3 and 4 can wait.

ANSWER: Good, but have 3 as the next priority, then we can explore 4.

Q2. For version 1 itself: once these are done and tested, shall I make v1.0.0, a draft as before,
with release notes in plain words, as VidFetch's are?

ANSWER: Yes.

## Entry 22 — Your answers: comments in one window, More row, stems message, GitHub (2026-12-13)

Thank you for the answers to entry 21 and the two tests. The test is `test-milestone-12.txt`. No
credits were spent: still 54 of the 200 song credits.

### Posting a comment (your test, step 4)

It failed because suno.com's comment box has no Post button. I looked at the page's own code for
the box: pressing Enter in it posts, and Shift+Enter starts a new line. BlisStudio now types your
words into the box and presses Enter, as you would. It then waits for suno.com's reply, or for your
comment to show on the page.

**Still untested**, as posting reaches a real person: please try it again (test step 3). If it
fails, the message now says what happened, and your words are kept.

### Reading and writing in one window (entry 21, Q2)

Ctrl+Shift+C now opens one window with both:

- **Comments**, to read with the arrows, as before. Focus starts here.
- **Your comment** (Alt+Y): type, then press Enter, or the Post button. Enter while you are reading
  the comments does nothing, so you cannot post by mistake from there.
- **Close**, or Escape.

Once your comment is posted, BlisStudio says so and reads the comments again, so you hear yours
among them. Song, Comments on this song, Write a comment, opens the same window with focus in the
box.

I checked the window with the accessibility probe: every control has its name, the letters are
unique, and focus starts on the comments.

### "More from this page", at the end of the list (your test 10, step 10)

Your idea. Discover lists now end with a row, "More from this page: press Enter to fetch more".
Enter on it does what Ctrl+M does. The song before it stays chosen, so Down Arrow goes on into what
came. Ctrl+M still works anywhere in the list. Creators you follow has no such row, as it already
lists them all. Tried on Explore: the row is last, and Enter on it fetches.

### Stems take a while (your test 10, step 12)

Downloading stems now starts by saying: "Downloading the 4 stems of ... This may take a minute or
two, as suno.com sends them a few at a time. You will hear when they are done."

### GitHub (entry 21, Q1: "Yes, go ahead")

- **Merged.** Phase 2 and everything since is merged into main, as you had tested it.
- **Checked.** I searched every commit for anything private: tokens, signed links, your email,
  your Suno name. None was found. Commits carry your name and email as their author, as
  VidFetch's do.
- **Published.** BlisStudio is now public on GitHub, at github.com/ldefontenay/blisstudio, with a
  README in VidFetch's form.
- **Build workflow.** It builds, tests and checks each push, as VidFetch's does. A version tag such
  as v0.1.0 makes a draft release with blisstudio.exe and blisstudio.zip, for you to check and
  publish.
- **Guide workflow.** It puts the guide on the web, at ldefontenay.github.io/blisstudio/userguide.
- **Help, Check for a newer version** (new), from VidFetch. It looks on GitHub, and offers to
  install a newer version. It checks the file against the checksum GitHub publishes, puts it in
  place of the old one, and starts BlisStudio again. BlisStudio also looks once when it starts,
  and only speaks if there is something newer.

There is no release yet, so the update check can only say "This is the latest version". It can be
tested properly once there are two releases (Q1).

### Next

The plan's phase 6 is done, apart from a first release (Q1). Phase 7 is Visuals: images, videos,
characters and Sequences. They spend Visuals credits, so I would ask before any test (Q2).

### Questions

Q1. Shall I make a first release, v0.1.0-beta.1, as a draft for you to check and publish? Then a
second small one, so that Check for a newer version can be tried for real.

ANSWER: Yes.

Q2. Phase 7, Visuals, next? I would start with what Suno's tools offer for a song's cover image and
video, and ask before spending any Visuals credits.

ANSWER: Before going there, a few questions:
1. Is Suno already making cover images for the songs we've created while testing?
2. This may not be a big priority for blind users, so may wish to move to release v1 before doing this.

## Entry 21 — Comments, albums and genres, notifications (2026-12-13)

You had to go before finishing the tests, so I carried on with the plan from entry 20 as far as I
could without you. Everything here is on the `phase-2` branch. The test is
`test-milestone-11.txt`. `test-milestone-10.txt` is still open, so finish that one first if you
can. No credits were spent: still 54 of the 200 song credits.

### Comments (entry 20, Q2)

I went ahead with what I proposed, as you had not answered yet. If you would rather have them in
the main list, say so in Q2 of entry 20.

- **Song, Comments on this song, Read the comments**, or **Ctrl+Shift+C**, reads the song's
  comments from its page on suno.com and shows them in a window to read with the arrows. Escape
  closes it. Most liked come first. For each one you hear who wrote it, when, where in the song
  (if they marked a time), and how many likes. Then come their words, then the replies under it.
  It reads up to about a hundred. If suno.com has more, the window says so.
- **Write a comment**, in the same submenu, asks for your words, up to 500 characters. Then it
  asks again before posting, because anyone can read a comment and the creator is told. If posting
  fails, your words are kept for next time. **Untested**: I would not post to a real person from my
  tests, so please try it (test step 4).
- Reading works on any song, yours or anyone's. Tried on a public song: 60 comments, with their
  replies.

### Albums and genres in Find on suno.com

suno.com's search also finds albums and genres. They now come after the playlists, such as "JAZZ,
album, by K:AI, 10 songs, 44 minutes" and "Anime Piano, genre". Each has its own branch in the
tree under the search, and Ctrl+Down reaches them too. Enter on an album lists its songs. Enter
on a genre lists suno.com's page for that genre. Backspace comes back.

Tried with "jazz piano": 18 songs, 10 creators, 25 playlists, 20 albums and 25 genres. I tried
reading an album's page and a genre's page, but not pressing Enter on them in the list, so that is
in the test.

Hooks, suno.com's short videos, each hold a song. They already show in the list as that song.

### Notifications

**Account, Notifications**, or **Ctrl+Shift+N**, reads your notifications from suno.com, such as
who followed you or liked a song. They show in a window, like the comments. Your account has none
at the moment, so I have only seen "No notifications here yet." I cannot yet see what a real one
looks like. The window gives each one as a sentence, such as "Ana liked "Rain", 2 days ago", and
under that the page's own words for them, in case my sentences are wrong. When you have some,
please tell me how it reads (test step 8).

### Next: phase 6, account and polish

The rest of phase 6 needs you:

- **Self-update** would check GitHub for a newer release, as VidFetch does. That needs the
  repository on GitHub (Q1).
- **The release workflow** builds the exe on GitHub when a version is tagged, as VidFetch's does.
  That needs GitHub too.
- Credits and plan, and Get more credits, are already done.

So I stopped here. Phase 7 is Visuals, which spends Visuals credits, and phase 8 is the guide,
which grows with each phase.

### Questions

Q1. Shall I put BlisStudio on GitHub now, public like VidFetch, so that self-update and the
release workflow can be built? I would check that nothing private is in it first, and I would ask
again before pushing. Or should it wait until phase 2 is merged into main?

ANSWER: Yes, go ahead, whichever way round makes most sense.

Q2. Comments are in a window you read, and writing one goes through two small questions. Would you
rather write in the same window as you read, with a Post button?

ANSWER: Yes, both reading and writing in the same window would be best.

## Entry 20 — Your answers: going back, jumping between kinds, stems, Unfollow (2026-12-13)

Thank you for the answers to entry 19 and `test-milestone-9.txt`. Everything here is on the
`phase-2` branch. The test is `test-milestone-10.txt`. No credits were spent this time: still 54
of the 200 song credits.

### Going back, like a folder (your test, step 4)

- **Backspace in the list** goes back to the list you came from, on the row you left. For
  example: Explore, then Enter on a playlist, then Backspace takes you back to Explore, on that
  playlist. It works however you got there: Enter on a creator or a playlist, Songs by this
  creator, Find on suno.com. Lists already read come back at once.
- **Escape** goes back the same way. When there is nowhere to go back to, it does nothing.
- **With nowhere to go back to, Backspace goes up to the Show tree**, on the list you were in,
  and says so. That is the "up a level" for lists chosen in the tree, such as a playlist of yours.
- Choosing a list in the tree starts afresh, with nothing to go back to.
- View, Back to the list before, does the same as Backspace.

I tried it against suno.com with a copy of BlisStudio's browser (deleted afterwards): Explore,
Ctrl+Down to its playlists, Enter on "Best of Rap", Backspace, and I was back on "Best of Rap" in
Explore.

### Jumping between kinds (Q1: "Maybe use ctrl+up and down arrow?")

Done as you suggested. In a Discover list holding more than one kind, Ctrl+Down goes to the first
of the next kind, such as from the songs to the first playlist, and says "Playlists: 36
playlists." Ctrl+Up goes back to the first of this kind, then to the first of the kind before. At
either end it says so, such as "These songs come first."

One thing gives way: in such a list, Ctrl and an arrow no longer move without choosing. Shift and
the arrows still choose several, and everywhere else Ctrl and the arrows work as before.

### Stems: asked which way (Q3: "I'd rather be asked")

When a song's stems would need download credits, the question now has three answers:

- "Not now", which comes first and is what Enter gives;
- "Download the song, 1 credit": the song goes into your download folder, and its stems then come
  free;
- "Stems alone, N credits": a download credit for each stem.

The question says that these are download credits, not song credits, and how many you have.

### Discover: Unfollow and more songs (Q2: "That order is right")

- **Unfollow this creator**, in the Song menu (Alt+S, then N), next to Follow. If suno.com asks
  first, BlisStudio answers Unfollow. **Untested**, as it would change who you follow; please try
  it in the test.
- **More songs from this page**, in the View menu, or **Ctrl+M**: a creator's page first brings
  about a hundred of their songs. Ctrl+M reads the page again, further down, and says how many
  more came, such as "35 more". The row you were on stays chosen. Tried on Suno's own page: 40
  songs, then 75.

### Found along the way

While testing I thought that switching to another window and back moved focus to the Show tree.
It was my test script, not BlisStudio, so nothing changed.

### Next

Comments, then albums, genre and style pages and hooks, then notifications. Then phase 6.

### Questions

Q1. Is Backspace going up to the Show tree, when there is nowhere to go back to, what you
expected?

ANSWER: Yes, very good.

Q2. Comments next. My plan: **Song, Comments...** opens a window with the song's comments, one a
line, such as "Ana: love the bass line, 2 days ago, 3 likes", read from suno.com's page, and a
box to write your own, with a Post button. Reading costs nothing. Posting reaches a real person,
so I would not post from my tests: you would try it. Does that suit you, or would you like the
comments in the main list instead, like songs?

ANSWER: The window is good.

## Entry 19 — Your answers: the tree, restoring, others' songs and stems (2026-12-13)

Thank you for the answers to entry 18 and `test-milestone-8.txt`. Everything here is on the
`phase-2` branch. The test is `test-milestone-9.txt`. Development spending: no song credits
(still 54 of the 200), and the one download credit you agreed to (Q1).

### The Show tree (your design note, step 14)

You were right that fetching on every arrow was bad. It is now like this:

- **Arrowing fetches nothing.** The tree is quick to explore, and nothing is said but the items
  themselves.
- **Enter fetches the list you are on** and moves to it, as before. **Tab**, or anything else that
  takes focus out of the tree inside BlisStudio, fetches it too. Switching to another window does
  not.
- **Discover lists are kept** once read, so going back to one shows it at once, with no work for
  the browser. F5 fetches it again. Liking a song or following a creator updates what is kept.
- **A level deeper (your idea 2):** once a Discover list holding several kinds has been read, it
  gets a branch for each kind: "Songs, 20", "Creators, 5", "Playlists, 8". Each shows only that
  kind. Explore has Songs and Playlists, and a search has all three.
- If a list is still waiting to be read when you choose another one, only the newest is read.

Some further ideas, for you to choose from (Q1):

- a key in the list that jumps to the next kind, such as from the last song to the first creator;
- Discover rows that start with their kind, such as "Playlist: Best of Jazz", if the branches are
  not enough.

### From your test

- **Restoring several from the trash (step 3):** found and fixed, and tried against your trash
  with a copy of BlisStudio's browser. suno.com sends the trash's list a moment before it shows
  the rows. A restore that came straight after the page loaded looked for the rows too soon, found
  none, and said the trash no longer held the song. It now waits for the rows. I restored your
  "18th-century Ship Firing" sound effect this way, then moved it back to the trash. Also, a row
  with no link of its own can no longer borrow the next row's song.
- **Creators you follow (step 14):** it worked when I tried it, so I could not see what went
  wrong. It now waits longer for the "following" button, and presses it again if the list does
  not open. Your test may have been caught by the arrows: each one queued a page to read, one
  after another. That no longer happens.
- **Someone else's song in your own playlist (step 17):** Suno's list does say whose a song is,
  but BlisStudio was not reading it. Now it is. Such a song reads "Title, by handle". Follow this
  creator, Songs by this creator and Alt+Enter work on it, and Download and the rest say they work
  only on your own songs. This works in Liked songs too.
- **"Too many downloads at once" (steps 18 and 20):** BlisStudio asked Suno for every stem's file
  at once. Now it asks for them two and a half seconds apart. If Suno still says to slow down, it
  waits and tries again, longer each time, for up to about a minute and a half. If a file fails
  part way, it says how many were saved first.

### Stems and download credits (Q1: "Yes")

Proven with one of my probe mashups, which cost one download credit:

1. Before, each of its stems needed a download credit.
2. I downloaded the mashup itself.
3. Then all four stems came free, as MP3 and as WAV.

So when the stems of a song never downloaded would need credits, BlisStudio now asks: "Download
the song too, for 1 credit". It saves the song in your download folder, then its stems. It never
spends a credit on a stem itself.

### Discover next (Q2: "aim for parity") and phase 6 (Q3: "Yes")

This round was the fixes and the tree. Next, in this order unless you say otherwise (Q2):

1. Unfollow, and "more songs" on a creator's page when you ask for them.
2. Comments: reading them on a song, then writing one. Writing reaches a real person, so I would
   test that only through you.
3. Albums, genre and style pages, and hooks, from search, as tree branches like the others.
4. Notifications.

Then phase 6, account and polish.

### Questions

Q1. Is fetching on Enter or Tab right? Would either of the further ideas above help, or something
else?

ANSWER: Fetching on enter and tab is right. Also implement: "- a key in the list that jumps to the next kind, such as from the last song to the first creator;" Maybe use ctrl+up and down arrow?

Q2. Is that order right for the rest of Discover? Is there anything on suno.com you miss most?

ANSWER: That order is right.

Q3. Downloading the song to free its stems costs one credit and also gives you the song. Is that
the right offer, or would you rather be asked each time which way?

ANSWER: I'd rather be asked, because there is a difference between download credits and song credits.

## Entry 18 — Your answers, stems in a folder, and Discover (2026-12-05)

Thank you for the answers to entry 17 and `test-milestone-7.txt`. Everything here is on the
`phase-2` branch. The test is `test-milestone-8.txt`. No credits were spent this time: still 54 of
the 200.

### From your test of milestone 7

- **Choosing with Shift and the arrows (step 1):** how many are chosen is now said once you stop
  pressing, about 0.7 seconds after the last key, so JAWS can read the song first. Ctrl+A says it
  the same way, after JAWS has read the list.
- **Restoring several from the trash (step 4):** the songs you chose were my speech tests. I
  believe their rows in suno.com's trash have no link to a song page, which is how BlisStudio
  finds a row. Such a row is now found by its Restore button, which names the song. I could not
  check it, as I don't use your own sign-in for changes.
- **About the music and Ask Suno (step 8):** they no longer say they may take a minute.
- **Shift+L on an instrumental (step 11):** it now says read-along is on, but this song has no
  lyrics to follow.
- **The main window can't be reached while the Play window is open (step 12):** the Play window
  now has its own keys. Ctrl+B is About the music and Ctrl+K is Ask Suno about this song. The
  answer opens over the Play window.

### Suno's speech: what it is for (step 13)

You're right that it is not ElevenLabs. Suno made Speech for spoken parts of music, not for
narration on its own:

- intros and spoken interludes;
- spoken word over a beat, with "Music under the speech";
- voice tags and jingles.

A take is a song in your library like any other, so it can be covered, extended or mashed up with
a song. For narration that must sound natural, ElevenLabs is the better tool, and Upload audio
brings its recordings into Suno, as you found.

### Stems into a folder (Q1: "B sounds good")

The Get stems window now ends with three choices:

- "Then download them into a folder as WAV files, best for a music program" (the first);
- "Then download them into a folder as MP3 files, which are smaller";
- "Leave them on suno.com for now".

When the stems are ready, they go into a folder named after the song, such as "Night stems", in
your download folder. Each file is named after its part and take, such as "Night - Vocals, take
1.wav". Your memory is right: Suno offers each stem as WAV, which is lossless, so it is the better
choice for a DAW.

Stems BlisStudio makes no longer appear in My songs. Suno sends a stem as an ordinary song,
titled such as "Night - Vocals", with nothing to mark it as a stem, so BlisStudio remembers the
stems it made. Stems made before this change, or on suno.com, still show. **Song, Download the
stems into a folder...** downloads them again, from the song they came from.

**Download credits:** Suno counts stems as downloads.

- The stems of a song I had downloaded came free.
- A stem of a song never downloaded needed a download credit. You have 26.

So BlisStudio asks first, saying how many credits it would spend. Q1 is about finding out more.

### Discover: other people's music (Q3)

Suno's MCP server only deals with your own songs. It has no explore, search or follow, and it
answers "not found" when asked for someone else's song. So Discover reads suno.com's own pages
in the internal browser, as the trash does. It reads what each page is sent and what the page
shows, never takes the page's sign-in, and asks Suno for nothing the page doesn't ask for itself.
It uses the internal browser whether or not streaming is on.

The Show tree has a new branch, **Discover**, with:

- **For you**: suno.com's picks for you.
- **Explore**: Staff Picks, Best of v6, Songs to Remix and the like, then suno.com's playlists,
  such as Best of Jazz.
- **Creators you follow**: read from the list on your own profile page.

**View, Find on suno.com** (Ctrl+Shift+F) finds songs, creators and playlists by anyone. Each
search, creator or playlist you open is added under Discover until BlisStudio closes.

A song row says whose it is, such as "Sip Me Slowly, by Sheamus, jazz, piano-bar, 3 minutes 25
seconds, 11 plays". A creator row says "Shopping Town, creator, 411 followers, 1434 songs". A
playlist row says "Best of Jazz, playlist, by Suno, 20 songs". Enter does three things:

- on a song, it plays it through the internal browser, if streaming is on;
- on a creator, it lists their songs, about the first hundred;
- on a playlist, it lists its songs.

In the Song menu:

- **Songs by this creator** (Alt+S, Y);
- **Follow this creator** (Alt+S, I), pressed on their own page as you would.

On someone else's song, these also work:

- Like;
- Add to playlist;
- Song details, from what the page said;
- Cover, Extend and Mash up, when its creator allows remixes.

Download, Move to trash, stems, About the music and the rest work only on your own songs, and
say so.

What I tried, from a copy of BlisStudio's browser folder, made while BlisStudio was closed and
deleted afterwards, as before:

- **Explore:** 74 songs and 30 playlists.
- **Search for "jazz piano":** 18 songs, 10 creators and 25 playlists.
- **For you:** 35 songs.
- **A creator's songs:** 40, before I let it scroll further.
- **Staff Picks:** 22 songs.
- **Your following list:** read as one creator, by name and handle.
- **Playing:** someone else's public song played.

The page also shows the last song you played, in its player bar. That song is left out, as it
had crept into the search results.

**Not tried:**

- Following, liking or adding someone else's song to a playlist. Each notifies a real person or
  changes your account, so I left them for you.
- Covers and extensions of someone else's song, as they spend credits.
- Creators you follow, from BlisStudio's own menus, as that needs its own sign-in.

As with streaming, this automates suno.com's own site, which its terms forbid. It gathers nothing
but what you are shown, and you have accepted that for streaming. It may stop working when Suno
changes its site.

### Checked

- `cargo clippy` and `cargo test`: clean, 69 tests passing. New tests cover Discover's row
  wording, the search address, and naming stem files.
- The accessibility probe:
  - the Get stems window and the new Download the stems window read cleanly;
  - the Discover branch and its items read well in the tree;
  - the list rows read as above;
  - the Song and View menus have no repeated letters.

### Questions

Q1. Stems and download credits. Shall I spend **one** download credit to learn whether
downloading a song makes its stems free? I would download one of my probe mashups, which has
stems, then check its stems without spending anything. If they come free, BlisStudio could offer
"download the song first, for 1 credit" instead of spending one for each stem. That's 4 credits
for vocals and instrumental, or 24 for twelve parts.

ANSWER: Yes

Q2. Discover, next. suno.com has more:

- comments on songs;
- albums;
- genre and style pages, such as "jazz piano";
- hooks, its short videos;
- notifications;
- Unfollow;
- more of a creator's songs on request.

Which matter to you, once you have tried Discover?

ANSWER: Ideally all of them. I'd like to be able to engage with Suno as fully as possible without its poor interface getting in the way, and the fact that the interface is so poor has limited my mindset on how I can get the most out of it. So aim for parity, because I need to discover what matters to me through exploration.

Q3. After Discover, phase 6, account and polish, as before?

ANSWER: Yes.

## Entry 17 — Your answers, choosing several songs, and the rest of phase 5 (2026-12-04)

Thank you for the answers to entry 16, and to `test-milestone-5b.txt` and `test-milestone-6.txt`. I'm
very glad it is encouraging. Everything here is on the `phase-2` branch. The test is
`test-milestone-7.txt`.

### What I spent

10 more song credits, 54 of the 200 in all (Suno's count: 2,380 before, 2,370 after). They went on
two takes of speech, to find out how to stop speech running on (below). Everything new in phase 5
is free: Suno charges nothing for its analysis, its answers or its timed lyrics.

### Choosing several songs (your request)

The list now chooses several songs at once, with the usual Windows keys:

- Shift with the up or down arrow, Home or End, chooses every song from where you started.
- Ctrl with the up or down arrow moves without changing what is chosen, and says the song and
  whether it is chosen. Ctrl+Space then chooses the song you are on, or leaves it out, and says how
  many are chosen.
- Ctrl+A chooses every song in the list.
- A plain arrow chooses one song, as before.

Then Delete moves them all to the trash, after one question, one after another, and you hear as
each goes. In a playlist, Delete takes them all out of it. Download, Restore from the trash, Add to
playlist and Move to workspace work on them all too. New playlist and New workspace make one, with
every chosen song in it. Play, details and the rest work on the song you are on. Delete
permanently works on one song only, as it cannot be undone.

The accessibility probe pressed these keys in a made-up list and read what JAWS would be given. It
found what was expected each time: 3 chosen after Ctrl+Space, 6 after Ctrl+A. I have not tried
several songs against your real library, as that needs BlisStudio's own sign-in, which I don't use.

### Ctrl+E in the Play window (5b)

As you asked, pressing Create in the Extend window now closes the Play window, and focus goes back
to the list. When the new songs are ready, the first plays as usual.

### Uploads: why your spoken word wasn't sung

From Suno's help and from people who use it: a cover keeps much of how its source is performed,
because Audio influence starts high. A spoken recording tends to stay spoken, and Suno puts music
around it, as you heard. To have it sung, try a cover with:

- Audio influence low, such as 20;
- a style that asks for singing, such as "melodic female vocals, sung";
- the words typed into Lyrics, a line each.

Suno decides in the end, and its two takes often differ, so a second try can help. This is now in
the guide, under "Your own audio".

### Sounds that come out as music (6, step 5)

That is how Suno's Sounds behaves. It was made for music production: samples, drum hits, loops and
effects to mix into songs. Its help says loops "may include full musical arrangements". So a scene,
such as a tall ship lifting anchor, tends to become a short piece of music about it. Suno's advice
for an effect:

- Describe one sound, briefly, in sound words: "whoosh", "rumble", "crash", "kick drum".
- Leave Loop unticked.
- If it comes out as music, ask for the parts: "heavy anchor chain rattling" rather than the scene.
  A length can help too, such as "5 second sound of...".

These are in the guide, under "Getting the sound you want".

### Speech that runs on (6, step 7)

When typed words are given with no length, Suno chooses the length itself, and often makes it
minutes long. Once your words are spoken, it fills the rest by repeating and improvising. That is
the "increasingly demented" voice you heard. Speech is still a beta at Suno. People report accents
that wander, and takes that stop in the middle of the last word.

So BlisStudio now fits the length to your words when Length is blank: about two words a second,
plus a little, and 15 seconds at least. I tried it for 10 credits. An 11-word sentence came out at
16 seconds, in both takes, spoken once, cleanly. The Length box now says "or blank to fit the
words". When Suno writes the words, it keeps choosing the length, which worked well for you.

The guide's advice for speech:

- Write for the ear: short sentences, with a comma or full stop wherever you want a breath.
- Describe the speaker as if casting them: age, warmth, accent, pace and mood.
- Listen to the end of each take.

### Stems out of Suno (6, step 10)

- **Cost:** in my test, downloading a stem of a song I had already downloaded needed no download
  credit. Reports say Suno counts a song and its stems as one download. Making stems costs song
  credits: 10 for vocals and instrumental, 50 for twelve parts.
- **Getting them out:** with several songs chosen, all the stems can be downloaded at once. Choose
  them in the list, with Shift and the arrows, then press Ctrl+D. Each stem is saved as an MP3 in
  the download folder, named after the song and the part, such as "Night - Vocals".
- **A zip file:** suno.com's own page offers stems as a zip. That download isn't one Suno's MCP
  server gives apps; it gives one file at a time. BlisStudio could gather them itself, though. See
  Q1.

### Phase 5: knowing your songs

Three new things, all free:

- **Song, About the music** (Alt+S, then B): the song's tempo, key and length, what Suno's models
  hear, and its sections. Suno lists the instruments, the mood and the like. A section is a time
  and a letter, such as "0:13 to 0:27, part B". Parts with the same letter hold the same music, so
  a letter that comes back is often the chorus. It opens in a box you can read with the arrows. The
  first time, Suno may take a minute or two to listen.
- **Song, Ask Suno about this song** (Alt+S, then K): type a question, such as "what instruments
  are playing?". Suno's music agent listens to the song and answers, usually within a minute, in
  the same kind of box.
- **Lyrics in the Play window:** L says the line being sung. Shift+L turns on read-along: each line
  is said as it starts, until you press Shift+L again. The words and their timings come from Suno,
  which times each word against the singing. The first time a song is played, Suno may take a few
  minutes to time it, and L says so meanwhile. An instrumental has no lines, and Suno could not
  time a mashup or the MIDI song I tried.

I checked each against Suno with my own tool. The analysis of a short guitar piece read: "Tempo: 70
beats a minute, 4 beats to the bar. Key: D major. Heard: solo instrument, no voice, guitar, pop."
The lyrics of your Siyavuma cover come out as lines, such as "0:31, Ngivula inhliziyo yami". Suno
sends some apostrophes garbled, and BlisStudio mends them.

### Checked

- `cargo clippy` and `cargo test`: clean, 66 tests passing. New tests cover reading the lyrics into
  lines, mending the apostrophes, the analysis in words, and which line is being sung.
- The accessibility probe on the new Song menu items: their letters, B and K, are not used
  elsewhere in that menu. The question box is the same box as New playlist, already probed.

### Not tried in BlisStudio itself

These need BlisStudio's own sign-in, which I don't use:

- several songs against your library;
- About the music and Ask Suno from BlisStudio's menus;
- L and Shift+L with real lyrics;
- Save as a MIDI file (still untested, as you agreed).

Suno's answers to the same calls were tried with my own tool, as above.

### Questions

Q1. Stems as one package. Which would you like, when Get stems finishes, or from a "Download all
the stems" item?
(a) a zip file, such as "Night - stems.zip", in the download folder;
(b) a folder named after the song, with the stems as MP3s inside it, which is easier to open and
listen through, and Windows can zip a folder with Send to;
(c) leave it as it is, choosing the stems and pressing Ctrl+D.
I would suggest (b).

ANSWER: B sounds good. I don't want stems cluttering the song list. Also, when I did download stems a while back from Suno's website as a zip file, I think the content were wav files, but not sure. Please check, as possibly wav files may be better for use in a daw for improved quality?

Q2. Read-along speaks over the music. Is that useful as it is, or would you rather it lowered the
music while a line is said?

ANSWER: Leave as is for now, I'll ask for an audio ducking feature later on if needed as a setting that can be toggled.

Q3. What next? Phase 5 is done, apart from your tests. The plan's phase 6 is account and polish:
your credits in detail, Get more credits, updating itself, and releases, which goes with putting
BlisStudio on GitHub. Phase 7 is Visuals. Shall I go on with phase 6, or is there something you've
missed while using it that should come first?

ANSWER: I'd like to be able to brows other user's music in the app. Suno's web app offers plenty of opportunity for discovery and following other users. I'd like BlisStudio to offer that too. This may rely heavily on the internal browser. Please investigate and see what may be possible, implementing what you can.

## Entry 16 — Milestones 6 and 7: Sounds, Speech, Stems and MIDI (2026-12-03)

Thank you for renewing the probe's sign-in, and for the answers in entry 15. With the sign-in I
could try each new thing against Suno myself before handing it to you. Everything here is on
the `phase-2` branch. The test is `test-milestone-6.txt`, and it also holds the milestone 5b steps
you haven't done yet.

### What I spent

44 song credits of the 200 you gave, measured from Suno's own count (2,424 before, 2,380 after):

| What | Credits |
|---|---|
| Upload audio, a 20-second tune | 0, as far as I can tell |
| Two sound effects | 2 |
| Two sound loops | 2 |
| Two takes of speech, words typed | 10 |
| Two takes of speech, words written by Suno: failed | 0 |
| Two takes of speech, words written by Suno | 10 |
| Stems, vocals and instrumental, of the 30-second probe song | 10 |
| Save as MIDI: refused, needs the Premier plan | 0 |
| Two songs from a MIDI file: dropped by Suno | 0 |
| Two songs from a MIDI file | 10 |

They are all in your library, with "BlisStudio" and "probe" in their titles, so you can listen to
them or delete them. I did not change anything else in your account.

### Upload audio works

I sent a 20-second tune the way BlisStudio does. Suno took it, named it as asked, and had it ready
within a minute. Suno described it ("an electronic instrumental track featuring a synthesizer"),
and wrote "[Instrumental]" as its lyrics. I didn't record the credits before the upload, but they
were 2,424 just after, and nothing in the account's usage suggests it cost anything.

### Milestone 6: Sound effects and Speech

Two new items in the **Create** menu, each with its own window. The accessibility probe read both,
and found no defects.

- **Sound effect...** (Alt+C, then E): describe the sound, such as "rain on a tin roof". You can
  tick "Loop", for a sound made to repeat without a join, and choose a tempo and a key to fit it to
  a song. Suno makes two, for 1 credit each. The keys are read as words, such as "F sharp minor",
  as a "#" is read out as "number".
- **Speech...** (Alt+C, then P): two radio buttons choose "Speak these words exactly" or "Let Suno
  write the words, from what you describe". Then come the words, the delivery (such as "calm
  narrator, warm"), the voice (Suno chooses, a man's voice or a woman's voice), music under the
  speech, length, workspace and title. Suno makes two takes, for 5 credits each.

Your own suno.com voices would be in the Voice box too, but you have none yet, so I could not try
that.

When Suno cannot make something, BlisStudio now says so in Suno's own words. My first try at
speech written by Suno failed with "Prompt likely malformed". It was "a ten second welcome to an
accessible music app", with a length and a woman's voice. A plainer request worked: "Welcome the
listener to BlisStudio, a music app made for blind people, in a friendly way."

### Milestone 7: Stems and MIDI

- **Create, Get stems, the song's parts...** (also in the context menu, under Remix): a small window
  with two radio buttons:
  - "Vocals and instrumental, 4 stems, 10 song credits";
  - "Twelve parts, such as drums, bass and strings, 24 stems, 50 song credits".

  Each stem is a song in your library, such as "BlisStudio probe - Vocals". The probe song's split
  took under a minute. With 24 stems, "Ready" says how many there are and names the first, rather
  than reading all 24 names.
- **Create, New song from a MIDI file...** (Alt+C, then D): choose a .mid file, then describe the
  song, or leave the description blank. Suno makes two songs that play its notes.
  - My first test melody was mostly a plain scale. Suno dropped both songs without a word and
    charged nothing, most likely because its copyright check matched the notes.
  - BlisStudio now notices a dropped song rather than waiting on it, and says why it may have
    happened. Before this change, it would have waited about 10 minutes.
  - A less ordinary melody worked.
- **Song, Save as a MIDI file...** (Alt+S, then V): asks first, as it costs 10 credits. Suno then
  writes the song's notes into a .mid file, saved in the download folder. **Suno refused it on your
  plan:** "MIDI transcription needs a Premier plan." So BlisStudio says that, and the rest of this
  item is untested. The question it asks says so too.

### Checked

- 63 automatic tests pass, 7 of them new. Clippy finds nothing.
- The accessibility probe read the Sound effect, Speech and Get stems windows, and found no defects.

### Not tried in BlisStudio itself

I tried each of Suno's tools with the probe, which takes the same steps as BlisStudio's code. But
BlisStudio itself needs your sign-in, so its menus and windows have only been driven by you.

### Questions

Q1. Save as a MIDI file needs Suno's Premier plan. Keep it in the Song menu, where it says so
when chosen? Or take it out until you have Premier?

ANSWER: Keep it for now, noting that its untested.

Q2. The rest of the plan's phase 5 is:
- analysis: a song's tempo, key and sections;
- "Ask about this song";
- the lyrics timed to the music, so that the Play window can say the line being sung.

After that, the plan has account and polish (such as updating itself), then Visuals. Shall I go
on with the rest of phase 5?

ANSWER: Yes

## Entry 15 — Your milestone 5 answers, Ctrl+E, and Upload audio (2026-12-03)

Thank you for the answers in `test-milestone-5.txt`, `test-milestone-4f.txt` and entry 14. I am
glad it opens up parts of Suno you could not use before. Everything here is on the `phase-2`
branch. The test is `test-milestone-5b.txt`.

### The trash, just after starting (4f, step 1)

You were right that the browser needed time, but the fault was BlisStudio's. While suno.com's home
page was still opening, BlisStudio asked for the trash. Then it read the home page, which had
finished loading first, found no trash there, and said "The trash is empty."

Now each page BlisStudio asks for is known by its own number, and the trash is read only from the
trash page. Asked 0.3, 1.5 and 3 seconds after starting, it listed all 61 songs and 1 playlist
each time.

### New songs: ready means ready (milestone 5, Cover)

The player started before the cover was ready, then waited, then played another song. The reason:
Suno says a song is ready as soon as it can stream, a minute or so before it is finished. suno.com's
page for a song still streaming has no Play button of its own yet, so BlisStudio pressed the next
Play button it found, which was another song's.

Now:

- BlisStudio waits until Suno says the song is finished, not just streaming. The earcon and the
  announcement come a little later, and then the right song plays.
- The list line that said the song was being made is changed to the finished song, at once,
  keeping your place in the list.

### Get the whole song, on a song that is not an extension (step 10)

Suno's own words were "Audio is not an extension". Now BlisStudio says: "That song is not an
extension, so there is nothing to join. Get the whole song works on a song that Extend made:
choose one of those, then try again."

### Mash-ups without singing (your question)

Yes, that is how Suno works, though not what you would expect. A mashup, like a cover, only sings
the lyrics it is sent. With none, it makes an instrumental.

The Mash up window now has "Sing both songs' lyrics, one after the other, if no others are typed
below", ticked the first time. BlisStudio fetches both songs' lyrics and sends them, the first
song's then the second's. Typed lyrics are sent instead. Untick it for an instrumental. Whether
Suno weaves the two sets of lyrics together well is up to Suno.

### Ctrl+E in the Play window (Q2)

As you asked, it is Ctrl+E, not a single key. It pauses the song and opens the Extend window, with
"Continue from" already holding the time you were at. Create there sends it. Cancel says "Nothing
made", and Play or pause carries on. A song still being made says so instead.

The accessibility probe read the Extend window opened this way. It found no defects, and the focus
was on "Continue from", holding 0:09.

### Upload audio (Q3)

There is a new item, **Create, Upload your own audio...**:

1. It opens Windows' own Open window, titled "Upload your own audio - BlisStudio". It shows audio
   files, such as MP3, WAV, M4A and FLAC, and has an Upload button.
2. BlisStudio sends the file to Suno, saying how big it is.
3. Then you hear when Suno has made it a song.

The song is named after the file. It goes to the top of My songs, where you can play, cover, extend
or mash it up like any other. Suno writes down the lyrics it hears, and may mishear some.

The probe read the Open window. Focus starts in "File name", and the type list says "Audio files"
with the endings it takes.

**Not tried against Suno.** I have no sign-in of my own to Suno's connection for apps (Q1), so
these are unknown:

- whether Suno's storage takes the file as BlisStudio sends it;
- which files and lengths Suno accepts;
- whether uploading costs anything. I believe uploading is free, but Suno's connection does not
  say.

The link the file is sent to is a credential, like a download link. It is never shown or logged.

### Checked

- 57 automatic tests pass. Clippy finds nothing.
- The probe read the Extend window from Ctrl+E, and the Open window for Upload.

### Questions

Q1. You offered me 200 credits to spend myself. To spend them, I need my own sign-in to Suno's
connection for apps. The probe in `spike\suno-probe` has one, but it ran out on 29 November, and
signing in again needs you at the browser. It is separate from BlisStudio's own sign-in, and keeps
its sign-in in `test-data`, which is never committed. To renew it, run these in a terminal, then
sign in to Suno in the browser that opens:

    cd %USERPROFILE%\dev\BlisStudio\spike\suno-probe
    cargo run -- login

Then I can try uploads and remixes myself, before asking you. Would you do that when you next can?

ANSWER: Done

Q2. After Upload audio, the plan's Create phase still has Sounds (short sound effects and loops)
and Speech (spoken words in a chosen voice). Then come Stems and MIDI. Which would you like next?

ANSWER: Do them in the existing order please.

## Entry 14 — Milestone 5: making songs from songs (2026-12-02)

You asked me to start the next milestone while you were away. It is the plan's phase 4, "Edit and
remix". Everything here is on the `phase-2` branch. The test is `test-milestone-5.txt`.

### What is new

Five things in the **Create** menu, and in a **Remix** submenu of the context menu
(Shift+F10, then X). Each works on the song chosen in the list:

- **Cover this song...** The song again, in a new style or voice.
  - It sings the song's own lyrics unless you type others, as suno.com does. Without lyrics, Suno
    would make the cover an instrumental.
  - The style starts as the song's own, to change.
- **Extend this song...** More of it, carrying on from a time you type, such as 1:30, or from its
  end if you leave it blank. Suno's new song holds only the part added, which is why the next
  item exists.
- **Get the whole song, after extending.** On an extension, joins it with the song it carries on
  from, into one song. Suno charges nothing for this, so BlisStudio asks nothing.
- **Mash up this song with another...** Blends it with a second song, chosen from the same list.
- **Edit this song with words...** You describe the change, such as "add a saxophone solo", and
  Suno makes it. This is suno.com's way of remixing, sampling, remastering or redoing a part,
  done in words.

The first four open the **Remix window**. It has the New song window's settings, and shows only
those that apply:

- the model;
- the length;
- weirdness, style influence and variety;
- styles to avoid;
- the workspace;
- Max Mode.

It adds **Audio influence**: how close to the original the new song stays.

The window's first line says what will be made, and how many song credits you have. As with
Create, you hear when the new songs are ready, they go to the top of My songs, and the first plays
if you have that on.

Your settings are kept from one remix to the next, such as the model and the workspace. What you
typed for one song is not: no lyrics or style carried over to another song.

If a song is still being made, or failed, BlisStudio says so rather than sending it.

### Not tried against Suno

**None of it has been tried**, as each one spends song credits. I would not do that without your
say-so, and you are away. These are the things I am least sure of:

- **Extending from the end.** BlisStudio asks Suno to carry on half a second before the end, in
  case the very end leaves it nothing to work from.
- **Get the whole song on a song that is not an extension.** Suno should refuse, and BlisStudio
  then shows Suno's own words.
- **Edit with words.** It sends your description with the song as the reference, as Suno's
  connection for apps describes. Whether Suno makes the change well is up to Suno.

### Checked

- 56 automatic tests pass, 8 of them new: what each kind sends Suno, and what it refuses, such as a
  time past the end, or a mashup without its second song. Clippy finds nothing.
- The accessibility probe read the Remix window for each kind, and found no defects. Every box
  has its label, and every letter is used once. The first box for each kind has the focus:
  - "Sing the song's own lyrics" for a cover;
  - "Continue from" for an extension;
  - "Mash up with" for a mashup;
  - "What to change" for an edit.

### Not done yet

- **Extending from where you are listening.** The plan has Extend starting from the Play window's
  place in the song. For now you type the time, which the Play window's T key tells you.
  - Q2 asks how you would like it.
- **Upload audio**, the last part of phase 4. It needs a file chooser and a wait while the file
  goes up. It is next, if you agree (Q3).

### Questions

Q1. The test asks you to make one cover, one extension, one whole song, one mashup and one edit
with words: five remixes. Each usually makes two songs. On the 30-second probe songs with
v6-mini, a Create cost 10 credits last time, so I expect about 10 credits each, about 50 in all,
plus nothing for the whole song. Is that all right? Or would you rather test only some?

ANSWER: Very happy to spend credits. I have more than I ever use in a month and this project is important. You can also spend credits yourself in development. Take a budget of 200 credits for now and see how you go with that.

Q2. Extending from the place you are listening: would you like a key in the Play window, such as
E, that opens the Extend window with that time filled in? Or is typing the time enough?

ANSWER: This could be an interesting feature to experiment with. Implement it for now, but don't make it an easy single keypress, as triggering it by accident could be annoying. something like ctrl+e could work.

Q3. Next, Upload audio: choosing a sound file from your computer, sending it to Suno, and then
covering or extending it as with any song. Shall I go on to that? Or would you rather I did
Sounds and Speech first, which the plan has at the end of the Create phase?

ANSWER: Lets go with upload audio first.

## Entry 13 — Your milestone 4e answers: the trash in 7 seconds, and the error after starting (2026-12-02)

Thank you for the answers in `test-milestone-4e.txt` and entry 12. Delete permanently worked, and
Captain Underpants is gone. Everything here is on the `phase-2` branch. The test is
`test-milestone-4f.txt`.

### "Could not fetch the trash" just after starting (your step 1)

You guessed right: the browser wasn't ready. As BlisStudio starts, its internal browser opens
suno.com out of sight, so that songs start quickly. Choosing Trash straight away sent it to the
trash page before that first page had finished. The first page was abandoned, and BlisStudio took
"abandoned" for "could not be reached". The first page could also finish loading after the
trash was asked for, and BlisStudio would then have looked for the trash on the wrong page.

Now an abandoned page is not taken for a failure, and BlisStudio waits for the change's own page.
I could not make it happen on purpose, as it depends on timing. Your step 1 tries it.

### The trash, faster (Q1)

You said: "Please look into it, with reading the page as done now as a backup."

I found how suno.com's trash page gets its list. It asks suno.com for 20 songs at a time, and each
reply says whether there are more.

My first thought was for BlisStudio to ask for the whole list itself, in one go. That would need
the sign-in key that suno.com's page keeps. My own tools refused to let me use it, and on
reflection they were right: it is your sign-in, and BlisStudio has no business taking it out of
the page.

So BlisStudio does something gentler. It listens to the replies the trash page is sent anyway, as
it scrolls. It asks Suno for nothing the page does not ask for itself, and the sign-in key never
leaves the page. This helps in two ways:

- **Faster.** BlisStudio knows the moment the last songs have come, instead of waiting to see
  whether more appear.
- **Surely complete.** The page itself says when there are no more, so this does not depend on
  BlisStudio's guess.

Reading the rows on the page is still done alongside, and alone if suno.com ever changes how its
page gets its list.

Your trash of 61 songs now comes in about 7 seconds: 6 for the songs and under 1 for the
playlist. Before, it took 10 to 12.

One oddity: suno.com's reply also gives a total, but it said 0 for your 61 songs, so BlisStudio
does not rely on it.

### Tried against Suno

From a copy of BlisStudio's browser folder, made while BlisStudio was closed and deleted afterwards:

- listing the trash, several times: 61 songs and 1 playlist, with the page saying it was the end;
- moving my probe song to the trash and restoring it, once more. It is back in your library.

No credits were spent. 49 automatic tests pass, one of them new, and Clippy finds nothing.

### Questions

None this time.

## Entry 12 — Your milestone 4d answers: Delete permanently, and the whole trash, faster (2026-12-02)

Thank you for the answers in `test-milestone-4d.txt`. I'm glad the Play window and moving songs to
the trash now behave. Everything here is on the `phase-2` branch. The test is
`test-milestone-4e.txt`.

### Delete permanently did not work (your step 7)

Captain Underpants is still in the trash: nothing was deleted. I looked at the trash page, without
pressing anything. Each song's row has its own button, "Delete Captain Underpants permanently", as
BlisStudio expected. What happens after that button is pressed, I could not see. My own tools
refused to let me press it, as it deletes something for good, and I did not try to get round that.

So I made BlisStudio's own step sturdier:

- It presses the button as a person's mouse would, as it does with suno.com's menus, rather than
  with a plain click.
- If suno.com then asks a question, BlisStudio presses its button that goes ahead, whatever its
  words (not Cancel or Keep). Before, it only knew a few words, such as "Delete" and "Confirm".
- It waits for the song's row to go, up to 12 seconds.
- If it still fails, the message now quotes what suno.com asked. If that happens, please copy the
  message into your answer, so I can see what the page wants.

**Still untested**, for the same reason. Your step 2 tries it on Captain Underpants again.

### Playlists cannot be deleted permanently (your step 8)

suno.com has no way to do it, as far as I can find:

- the trash page's Playlists tab has no buttons on its rows;
- the playlist's own menu, in the trash, offers Add songs, Edit playlist details, Create visual,
  Share, Make public and Recover playlist, and nothing else. I opened it without choosing anything.

So for a playlist, Delete permanently now says straight away that suno.com cannot do it, and that
the playlist stays in the trash.

### The whole trash, and faster

You suspected the trash might hold more than BlisStudio shows. I checked:

- I read the trash page slowly myself, giving it nearly a minute to load more. It held 62 songs,
  the same 62 that BlisStudio lists. So the whole trash does load.
- The page shows only about 15 to 24 rows at a time, and fetches 20 more as it is scrolled. That is
  why the earlier version lost some.

It is quicker now: BlisStudio scrolls on as soon as new rows appear, rather than waiting a whole
second each time. The end is when nothing new comes for two and a half seconds. The Playlists tab
no longer waits a fixed two and a half seconds either.

Your trash took 14 to 16 seconds; it now takes 10 to 12. Most of what is left is suno.com loading its page and
fetching each batch of 20. It cannot go much faster without asking Suno's servers for the list
directly, which I would not do without asking you, since it goes beyond using suno.com's pages.

### Tried against Suno

From a copy of BlisStudio's browser folder, made while BlisStudio was closed and deleted afterwards:

- listing the trash, three times: 62 songs and 1 playlist each time;
- moving my probe song to the trash, then restoring it: about 3 and 4 seconds. It is back in your
  library.

No credits were spent. 48 automatic tests pass, and Clippy finds nothing.

### Questions

Q1. The trash list could come in a second or two, rather than ten, if BlisStudio asked Suno's
servers for it in the way suno.com's own page does, from inside the internal browser. It would
still be your sign-in in BlisStudio's browser, and nothing copied from your own browser. But it is
a step beyond pressing suno.com's buttons, and Suno could change it without warning. When it
changed, BlisStudio would fall back to reading the page. Would you like me to look into it, or
keep reading the page?

ANSWER: Please look into it, with reading the page as done now as a backup.

## Entry 11 — Your milestone 4c answers: the stuck Play window, a quicker trash, Delete permanently (2026-12-02)

Thank you for the answers in `test-milestone-4c.txt` and entry 10. Everything here is on the
`phase-2` branch. The test is `test-milestone-4d.txt`.

### The Play window stuck on "waiting" (section 1)

You said: "a song ends and the next one loads and starts playing, but the player window thinks
its still waiting." I believe this is what happened:

- The next song in your list was one downloaded once, but whose file is not in your download
  folder. BlisStudio asks Suno for a fresh link to it, and shows "Waiting for ... from Suno"
  until the link comes. If Suno never answered, it waited for ever.
- Meanwhile, the song you heard was not BlisStudio's at all. When a streamed song ends,
  suno.com's own player goes on to a song of its own. The fix from entry 10 held it back in most
  cases, but not when the page started the sound another way, or when the end was noticed without
  the page saying so. And since BlisStudio thought nothing was playing, closing the window could
  not stop it. Playing another song through suno.com did, which is why that was the only way out.

Now:

- When the Play window moves on or closes, suno.com's page is told to stay silent, whether or not
  the song had started. If the page starts a sound by itself anyway, it is stopped as it begins.
- A song whose link has not come after 45 seconds says "could not be played: Suno took too long
  to send it", and Page Down goes on to the next.

I played one of my 30-second probe songs to its end through suno.com: the page loaded a song of
its own, and it stayed silent. I could not make the stuck case happen on purpose. So please watch
for it, as before.

### Moving to the trash, and why it was slower (section 2)

There were two reasons:

- Renaming works on a page BlisStudio has open already, while moving a song to the trash opens
  that song's page on suno.com first. Loading a page takes a second or two, and that cannot be
  avoided.
- After choosing Move to trash, BlisStudio waited two and a half seconds in case suno.com asked
  "are you sure?". It never does for songs. Now BlisStudio presses the question if it comes, but
  carries on as soon as the song is in the trash.

I timed it on a probe song: under 4 seconds once the page is in, about 2.5 seconds quicker than
before. Restoring it took under 4 seconds. The probe song is back in your library.

### Songs missing from the Trash list (section 4)

suno.com's trash page shows its rows a screenful at a time, and seems to drop the ones scrolled
past. BlisStudio read the rows only at the end, so the first ones (likely the newest) had gone.
It also stopped scrolling too soon if the next screenful was slow to come.

Now it reads the rows as it scrolls, and stops only when two rounds bring nothing new. Before, it
found 23 songs. Now it finds 61, which I take to be all of them.

If a song you have just moved to the trash is still missing, F5 fetches the trash again: suno.com
itself may take a moment to list it.

### Delete permanently (Q2)

You said: "Offer it. The aim is to get as close to parity as possible with the web app."

**Song, Delete permanently...**, or **Delete** in the Trash, deletes the chosen song for good.
It asks first, with Keep it as the default, since it cannot be undone. It uses the "Delete ...
permanently" button on each row of suno.com's trash page. For a playlist in the trash,
BlisStudio looks for the same button under the trash page's Playlists tab. If suno.com offers
none there, BlisStudio says so, and the playlist can be deleted on suno.com itself.

**Untested.** It cannot be tried without losing something for good, so I have not pressed it on
any of your songs. Your step 7 in the test tries it on one song you are sure you don't want.

### Step 7 of the last test

You left step 7 (Make private) blank. It is in the new test again, in case you missed it.

### Checked

- 48 automatic tests pass. Clippy finds nothing.
- Tried against Suno, from a copy of BlisStudio's browser folder, made while BlisStudio was
  closed and deleted afterwards:
  - listing the trash;
  - moving a probe song to the trash, then restoring it;
  - a song played to its end.
- No credits were spent.

### Questions

None this time.

## Entry 10 — Your milestone 4b answers: songs in the trash, publishing, the Trash (2026-12-01)

Thank you for the answers in `test-milestone-4b.txt` and entry 9. Everything here is on the
`phase-2` branch. The test is `test-milestone-4c.txt`.

### Two things that went wrong in your test

**A song you don't own played after a new song** (your step 4). When a song ends, suno.com's own
player moves on to a song of its own choosing. BlisStudio took that sound to be the next song it
had asked for, and so said the new song's title over someone else's song.

Now, once a song ends, the page may not start any sound until BlisStudio presses the next song's
own Play button. I played one of your songs to its end through suno.com, and nothing played after
it. With "Play the next song at the end" off, nothing plays after the end either, as it should.

**"The playlist was already private"** (your step 10). suno.com's menu item says "Make public"
whatever the playlist is, so BlisStudio read it wrongly. Your step 9 had in fact made BlisStudio
Test public.

BlisStudio now reads and flips the switch in the playlist's "Edit playlist details" box, which
shows the true state. I used it to make BlisStudio Test private again, as you meant in step 10. It
is in the trash, and private; I checked the switch on suno.com.

The Library menu's "Make this playlist public" is greyed out when a workspace or My songs is
chosen, as it cannot apply there. Menu bar items that cannot apply are greyed out, as agreed, so I
have left it.

### Older models (Q1)

suno.com itself offers only v6, v6-wild and v6-mini now, plus "Create Custom Model" from your own
uploads, at 100 credits. I read its model chooser, signed in as you, without choosing anything.

So the New song window already has the same models as the website, and there is nothing older to
try. Making a custom model is something for later, with Voices, as the plan has it.

### Publishing songs, and moving them to the trash

You asked for both in the test. Each Create makes two takes, and you want to clear out the one you
don't like.

- **Song, Make public...** asks first, then publishes the song through Suno's connection for apps,
  which allows it. A public song says "public" at the end of its line in the list.
  - **Make private** undoes it.
  - A song still being made is published once it is finished.
  - Suno allows 100 publishes a day.
- **Song, Move to trash...**, or **Delete** on a song, asks first, with Move to trash as the
  default, since the trash can restore it. Suno's connection for apps can't do it, so BlisStudio
  does it on the song's own suno.com page, out of sight, as with playlists.
  - The song leaves the list, and the next one is chosen.
  - In a playlist, Delete still takes the song out of the playlist, leaving it in your library.
- **Several at once.** If you press Delete on another song while one is still being moved, it
  waits its turn: "Waiting for the change under way to finish. Then: Moving ... to the trash." Each
  is said when done. So you can go down the list deleting the takes you don't want.

### The Trash (Q2)

**Trash** is now at the end of the Show tree. Choosing it reads the trash from suno.com's own page
and lists what is there: songs, then playlists, which say "a playlist". It takes about ten
seconds, as the page loads the trash a screenful at a time.

**Song, Restore from the trash** puts the chosen one back. It's in the context menu too. A song in
the trash can still be played. Workspaces in the trash are not listed yet: yours has none, so I
could not see how suno.com shows them.

### Tried against Suno

- Listing the trash worked: 23 songs and 1 playlist, in about 13 seconds.
- Moving one of my "BlisStudio probe" songs from phase 0 to the trash, then restoring it, worked:
  about 5 seconds and 3 seconds. Both probe songs are back in your library, checked on suno.com.
- Making BlisStudio Test private, as above.
- Not tried: publishing a song, as it publishes; and restoring a playlist from the BlisStudio Trash,
  though the page's own Recover playlist item is the one I used on 30 November.
- No credits were spent. As before, I worked from a copy of BlisStudio's browser folder, made
  while BlisStudio was closed and deleted afterwards.

### Checked

- 48 automatic tests pass. Clippy finds nothing.
- The probe reads Trash in the Show tree and finds no defects.

### Questions

Q1. When you move a song to the trash, the question has Move to trash as its default, so Enter
does it. Would you rather have no question at all for songs, since the trash can always restore
them? Or keep it?

ANSWER: Leave as is for now.

Q2. suno.com has "Delete permanently" in the trash too. Shall BlisStudio offer it, with a question
first? Or leave permanent deleting to suno.com?

ANSWER: Offer it. The aim is to get as close to parity as possible with the web app, avoiding a blind user having to engage with it as much as possible.

## Entry 9 — The Show tree, the Library menu, and your Create answers (2026-11-30)

Thank you for the answers in `test-milestone-3b.txt`, `test-milestone-4.txt` and entries 6 to 8.
Everything here is on the `phase-2` branch. The test is `test-milestone-4b.txt`.

### From your answers

- **New songs needed F5.** Fixed: when the songs are ready, they go straight to the top of My
  songs, keeping your place.
- **The credits lagged.** BlisStudio fetched them as Create began, before Suno had charged for
  the songs. Now it fetches them again once the songs are ready, so the New song window and Ctrl+I
  are right after each Create.
- **Play new songs when ready** is now on from the start, as you asked (entry 8, Q2).
- **Slowing down** is kept as it is now, as you found it much better.

### The Show tree

As you asked (entry 7, Q2), the Show box is now a tree, with Alt+W as before:

- My songs, Liked songs and Downloaded songs come first.
- Then a **Playlists** branch and a **Workspaces** branch. Each says how many it holds, such as
  "Playlists, 3". Right Arrow opens a branch and Left Arrow closes it. Enter opens or closes it
  too.
- Inside, each reads its name first, then its count, such as "BlisStudio Test, 1 song". Typing
  the first letters of a name goes to it.
- Resting on a list for half a second shows it, as before. Enter shows it at once and takes you to
  the list.
- After a search, "Songs found for ..." is at the bottom.

The probe reads it as a tree ("outline") named "Show:", with its items, and finds no defects.

### Renaming, deleting and publishing, through the internal browser

You asked for this in entry 6, and said yes to publishing (entry 7, Q3). Suno's connection for
apps cannot do any of it, so BlisStudio does it on suno.com's own page, out of sight, in its
internal browser.

There is a new **Library** menu, Alt+I. Alt+L is the list's own key, which is why it uses I. It
acts on the playlist or workspace chosen in the Show tree, and names it in each item, such as
"Rename playlist BlisStudio Test...". Its items:

- **Rename**, or F2 in the Show tree. A box asks for the new name, filled with the old one.
- **Delete**, or Delete in the Show tree. It asks first, with Keep it as the default. Suno then puts
  the playlist or workspace in its trash, where it can be recovered.
- **Make public** or **Make private**, for playlists. Making one public asks first.

The same items are in the Show tree's context menu, Shift+F10. In the Library menu, items that do
not apply are greyed out, such as when My songs is chosen, or Make public on a workspace.

BlisStudio says what it is doing, such as "Renaming the playlist ... on suno.com." A few seconds
later it plays the Done sound and says "Renamed the playlist ... to ...", or says why it could not.
The tree is then brought up to date from Suno.

**Tried against Suno:**

- Renaming a playlist worked: BlisStudio Test became BlisStudio Test 2, and back again.
- Renaming a workspace worked too: BlisStudio Test became BlisStudio Test 2, and back again.
- Each took about four to six seconds. I checked both names on suno.com each time, and both are
  back as they were.

**Not tried by me:**

- Delete and Make public, as one deletes and the other publishes. Your test does both, on the
  BlisStudio Test playlist.
- I don't know yet what Suno's own list says about a playlist in the trash. If Suno still lists it,
  it would come back into the tree when the tree is brought up to date from Suno. The test asks you
  to look.

### A mistake of mine

Your answer was to choose the best way to look at suno.com signed in (entry 7, Q1). I made copies
of BlisStudio's own browser folder in test-data while BlisStudio was closed, and used them only on
this computer. I have deleted all the copies now.

While reading the playlist page's menu, I opened its Delete playlist item, expecting a question
first. suno.com asks none: it moved the **BlisStudio Test** playlist to the trash at once. I
recovered it straight away, with the page's own Recover playlist item. It is back, with its song,
and I checked it on suno.com.

Nothing else was changed, apart from the renames above, which are undone. Because of this,
BlisStudio's own Delete always asks you first.

### Older models (your note in test 4)

The New song window offers exactly the models Suno lists for apps on your account. Suno's
connection for apps gives that list as `allowed_models`. In phase 0 it was v6-mini, v6 and v6-wild.

Suno's own description of making a song says that a model your plan does not hold "returns 403".
So older models such as v5 or v4.5 may be allowed on suno.com but not for apps. Or they may be
allowed but not listed. I can't tell without trying, and a try that works spends credits. See Q1.

### Checked

- 48 automatic tests pass. A new one checks that names with quotes or brackets cannot break out of
  the page's script.
- Clippy finds nothing.
- No song credits or download credits were spent.

### Questions

Q1. Shall I try an older model? I would add v5 to the Model box. A Create that Suno refuses spends
nothing, and BlisStudio would say what Suno said. If Suno accepts it, it makes two songs, about 10
to 20 credits. If yes, I'll make it a step in the next test rather than try it myself.

ANSWER: Yes

Q2. suno.com has a trash, for songs, playlists and workspaces. Would you like a Trash in the Show
tree, with Recover, done through the internal browser the same way?

ANSWER: Yes

Q3. You asked earlier whether the BlisStudio Test playlist and workspace could be deleted. The
test deletes the playlist, as a real try of Delete. Should it delete the workspace too? Its four
songs may go to the trash with it, as Suno decides, though they can be recovered.

ANSWER: Let me delete them as part of testing.

## Entry 8 — Create: making songs (2026-11-30)

You said yes to Create in entry 6, Q3. It is built on the `phase-2` branch, but not yet tried
against Suno, as that spends song credits. See Q1.

### What it does

- **Create, New song**, or Ctrl+N, opens the New song window. At the top it says how many song
  credits you have, and that each Create makes two songs.
- Two radio buttons choose the way:
  - **Simple**: a description, such as "a gentle folk song about the sea". Suno writes the rest.
  - **Custom**: your own lyrics and style.
- Then come the title, Instrumental, the model, the length, vocal gender, weirdness and the
  workspace. Custom also has styles to avoid, style influence, variety and Max Mode, which Suno
  says costs more credits.
- The boxes that do not apply to the way chosen are hidden, so Tab never lands on them.
- In the description and lyrics boxes, Enter starts a new line, so a slip of the finger never
  spends credits. Alt+R, or Create, makes the songs. Anywhere else, Enter creates, as usual.
- Anything that cannot be sent is refused with what is wrong, and focus goes to that box. For
  example, an empty description, a length that is not 15 to 360 seconds, or a weirdness above 100.
- What you typed is kept for the next New song while BlisStudio runs, even if you cancel. When a
  workspace is shown, it is chosen for the new songs.
- BlisStudio says "Creating two songs: ...". It then waits on Suno, out of sight, for up to ten
  minutes, and you can carry on meanwhile. Several creations can run at once.
- When the songs can be heard, a rising sound plays and BlisStudio says "Ready: Sea and Sea." My
  songs then shows them at the top, keeping your place, and the credits shown are brought up to
  date.
- **Options, Play new songs when ready**: with it ticked, the first new song starts in the Play
  window, and Page Down goes to the second. It is off for now (Q2). It never opens a second Play
  window over one that is open.
- Not yet: voices, custom models, and making songs from your own songs (cover, extend, remaster).
  Those come in the next milestones, as the plan has them.

### Checked

- 47 automatic tests pass, among them what is sent to Suno in each mode, what is refused, and how
  Suno's replies are read. Clippy finds nothing.
- With the probe, the New song window reads correctly in both ways: 21 controls in simple, 30 in
  custom, each named by its label, with no letter used twice.
- No credits were spent.

### Questions

Q1. Testing Create spends song credits. In phase 0, a 30-second instrumental on v6-mini cost 10
credits for its two songs. A full song on your plan's default model probably costs 10 to 20. The
test, `test-milestone-4.txt`, makes one Create in simple mode and one in custom mode: about 20 to
40 credits in all, out of your 2,500 a month. You run it, so you spend them, but I wanted you to
know first. Is that all right?

ANSWER: Yes, absolutely.

Q2. Should Play new songs when ready be on from the start? It is off now, so a new song never
interrupts what you are doing. Turned on, it opens the Play window by itself.

ANSWER: Have it on for now, it sounds engaging. I'll let you know if its problematic.

## Entry 7 — Your milestone 2c and 3 answers (2026-11-30)

### Done

- **The Show box starts with the name**, so first-letter navigation works: "BlisStudio test
  (playlist), 2 songs", "BlisStudio test (workspace), 1 song". The list's label and what is said
  follow, such as "BlisStudio test (playlist): 2 songs." "Downloaded songs, which play in
  BlisStudio" is now just "Downloaded songs", as every song plays in BlisStudio now.
- **The list after signing in again** now comes by itself. You had to press F5 because BlisStudio
  had started a new list number for the sign-in, and the songs that followed it still carried the
  old one, so the window set them aside.
- **One sign-in for everything.** "Sign in to suno.com for streaming" is gone from the File menu.
  File, Sign in to Suno does both, in the internal browser, as you tested.
  - When you turn on streaming, BlisStudio first checks, out of sight, whether the internal browser
    is signed in to suno.com. If it is, streaming just starts.
  - If it is not, BlisStudio offers to sign in to Suno there and then.
  - The page that hung JAWS was suno.com's full web app, which a signed-in browser goes on to. You
    will no longer be shown it.
- **The local copy.** A song BlisStudio downloads now plays from its file, at once and without the
  internet. That needed a note of which file is which song, so it applies to downloads from now
  on. A song downloaded before this needs Ctrl+D once more, which is free. If the file is moved or
  deleted, the song streams as before. The message now ends "From now on it plays from this local
  copy."
- **Speed** goes back to normal for every new song, including the next one at the end of a song,
  and each time the Play window opens.
- **Smoother at lower speeds**, for songs played in BlisStudio's own player. The sound is cut into
  overlapping pieces, which are faded into each other.
  - Before, each moment was made of two pieces, overlapping by half. Now it is made of four,
    overlapping by three quarters, and each piece is a little longer (43 ms rather than 32).
  - Each piece is also matched to the last over the whole overlap, not half of it.
  - The joins should be much less audible, especially in music. Streamed songs are slowed by the
    browser itself, which BlisStudio cannot change.
  - Untested by ear: only you can say whether it is better.

### Your question: renaming, deleting and making playlists public, through the internal browser

Suno's tools for apps cannot do these three things. suno.com can, so the internal browser could do
them out of sight, as it plays songs: open the playlist's page, then use its menu. You make a
strong case, and I would like to do it. But first I need to see how suno.com's playlist page and
its menus are built when signed in. My probe has only ever seen suno.com signed out, and a signed
out visitor has no playlists. Deleting your test playlist and workspace would come from the same
work.

### Questions

Q1. To learn how suno.com's playlist pages work, my probe needs a signed-in suno.com. Which do you
prefer?

- (a) I copy BlisStudio's own internal browser folder, with BlisStudio closed, into `test-data`,
  which git never commits. The probe then opens suno.com with your sign-in, and only looks at the
  "BlisStudio test" playlist's page, changing nothing. I delete the copy afterwards.
- (b) The probe opens its own browser window, and you sign in to suno.com in it once, as you did in
  BlisStudio's.

ANSWER: I dont mind, please choose the best option.

Q2. Your idea of a tree view instead of the Show box: My songs, Liked, Downloaded, then
"Playlists" and "Workspaces" branches that open with Right Arrow. JAWS reads tree views well, and
the branches would keep a long list of playlists out of the way. But choosing would take one more
step than now. With names first, first-letter navigation already works in the Show box. My
suggestion is to keep the box for now, and change to a tree if you find you have many playlists.
Is that all right, or would you like the tree now?

ANSWER: I'd like the tree now please. I don't have many playlists because using them has always been a pain, nevermind workspaces. But now I'll be in a much better position to enjoy what Suno has to offer, thanks to you! :)

Q3. Entry 6, Q1: you asked for a way to make an existing playlist public. Suno's tools for apps
cannot do that either, so it belongs with Q1's work, through the internal browser. Agreed?

ANSWER: Yes

## Entry 6 — Milestone 3: playlists and workspaces (2026-11-29)

You said yes to milestone 3 in entry 4, Q3. It is built on the `phase-2` branch.

### What Suno lets apps do

Suno's tools for apps can:

- make a playlist, private unless asked otherwise;
- add songs to a playlist, and take songs out;
- make a workspace;
- move songs into a workspace, and out of one.

They cannot rename, delete or reorder a playlist, or delete a workspace. That stays on suno.com.

### What BlisStudio does

The Song menu has four new items, and so does the context menu (Shift+F10):

- **Add to playlist**: a submenu of your playlists. Choose one, and the chosen song goes at its end.
  At the bottom, **New playlist...** asks for a name, makes a private playlist, and puts the song in
  it. The playlist being shown is left out of the submenu.
- **Remove from this playlist**, or **Delete** on the list: takes the song out of the playlist
  shown. It leaves the list there and then, and the next song is chosen. I did not make it ask
  first, as nothing is lost: the song stays in your library, and adding it back puts it at the end.
  The message says so.
- **Move to workspace**: a submenu of your workspaces, and **New workspace...**. As on suno.com, a
  song is in one workspace at most, so moving takes it out of any other.
- **Take out of this workspace**: when a workspace is shown.

Each change is announced, such as "Added Bubu-Bubu to playlist Night drive." The Show box's song
counts are then brought up to date. If Suno refuses a song, BlisStudio says why. In the menu bar,
items that cannot apply are greyed out as the menu opens, such as Remove when no playlist is shown.
The context menu leaves them out instead. Nothing here spends a credit.

### What I checked, and what I could not

- 40 automatic tests pass, including new ones for reading Suno's replies, and clippy finds nothing.
- In a scratch copy, the main window still reads correctly with the probe.
- Untested, as it needs your account, and changes it:
  - every one of these changes, against Suno itself;
  - the exact form of Suno's replies when making a playlist or workspace. The tool list does not
    show them, so BlisStudio reads the new ID from either of two likely places. If neither is
    there, it says Suno's answer could not be read, and suno.com will show the playlist anyway.
  - how JAWS reads the new submenus.

These are in `test-milestone-3.txt`. It makes one test playlist and one test workspace, named
"BlisStudio test". BlisStudio cannot delete them, so you would delete them on suno.com afterwards,
or keep them.

### Questions

Q1. New playlists are made private. Would you like BlisStudio to ask, each time, whether a new
playlist is public or private?

ANSWER: No. But create the option to make an existing playlist public.

Q2. Delete removes a song from the playlist without asking first, as above. Is that right?

ANSWER: Yes, good for now.

Q3. Next in the plan is Create: making songs, with simple and custom modes, then the earcon and
announcement when one is ready. That spends song credits when tested. Shall I go on to that next?

ANSWER: Yes please.

### Question from me:
Could functions such as deleting and renaming a playlist be acomplished using the internal browser? There's a strong accessibility case, so please do it if possible.

## Entry 5 — Your milestone 2b answers: one sign-in, focus, new names (2026-11-29)

### Done

- **The option is renamed** "Stream songs using internal browser", in the Options menu. The File
  menu item is now "Sign in to suno.com for streaming", and the guide and messages follow.
- **The download message** now ends "From now on it plays in BlisStudio's own player, which starts
  sooner." I did not write "locally": BlisStudio does not yet play the file it saved. It streams
  the song from Suno's download link, which is free once downloaded. See Q1.
- **Focus in the sign-in window.** I looked into it, as you asked, and found the cause rather than
  faking a click:
  - WebView2 never takes focus by itself when a page loads. Microsoft says this is by design,
    because it has no address bar. So BlisStudio now moves focus into the page each time a page of
    the sign-in finishes loading, but only while the sign-in window is the one in front, so it never
    pulls focus away from Apple's own window.
  - That alone was not enough. Watching with the probe, focus reached the page, then two seconds
    later Windows gave it back to BlisStudio's main window, every time. This happened because the
    sign-in window belonged to the main window. Now it is a window of its own, and focus stays in
    the page.
  - It now also comes to the front after the menu or question that opened it has closed.
  - Checked with the probe: focus lands on "Welcome to Suno | Suno - Web content" and stays there.
  - When the window goes, focus comes back to the list.
  - Because it is a window of its own, it now shows in Alt+Tab while it is open.
- **One sign-in for both**, as you suggested. File, Sign in to Suno now opens Suno's sign-in page
  in that same internal browser window, not in your own browser. Signing in there signs the
  internal browser in to suno.com as well.
  - Once Suno hands back to BlisStudio, the window goes by itself. BlisStudio then checks, out of
    sight, whether suno.com is signed in. If it is, BlisStudio turns on streaming and says "Signed
    in to suno.com for streaming too."
  - Alt+F4 in the window cancels the sign-in.
  - If the internal browser cannot start, the page opens in your own browser, as before.
  - Checked, not signed in: Suno's "Link Your Account" page loads in the window, then goes on to
    the same suno.com sign-in page as streaming uses. So one sign-in should serve both. Signing in
    to the end needs you.
- A small fix along the way: while the sign-in window is open, BlisStudio's own shortcuts, such as
  F5, are now left alone in it.

### About your answer to entry 4, Q1

You wrote: "I assume that any changes to the song on Suno would just create a new version." As far
as I know, yes. Every change Suno makes to the sound, such as remaster, extend, cover or replacing a
section, makes a new song in your library, with its own ID. Editing details changes only the title,
lyrics or style. So a downloaded song's sound does not change under it.

### Still untested, as it needs you

- Signing in to Suno to the end in the internal browser: Apple, then Suno's "allow BlisStudio"
  page, then the window going by itself.
- Whether suno.com is then signed in for streaming without a second sign-in.
- How JAWS reads the window now that focus goes into the page by itself.

These are in `test-milestone-2c.txt`. It is short, and spends nothing. To try Suno's sign-in, it
asks you to sign out of Suno in BlisStudio first, then sign in again.

### Questions

Q1. BlisStudio could play a song you have downloaded from the file it saved, rather than from
Suno's link. It would start at once, as in VidFetch, and work without the internet. It would apply
only to files BlisStudio downloaded and that are still where it put them. Shall I do that?

ANSWER:

## Entry 4 — Phase 2b: every song plays, through Suno's website (2026-11-29)

### Done from your answers in entry 3 and the milestone 2 test

- **Open the download folder**: File, Open the download folder in File Explorer.
- **v1 and v2 in file names**: a download is now named as the list names it, such as
  "Bubu-Bubu v2.mp3". It was little work after all. If that name is taken, " (2)" is still added.
- **A quicker start**, for songs downloaded once. The half second had two causes, both
  BlisStudio's, not silence in the file:
  - BlisStudio asked Suno for the song's link only after Enter. It now asks while you rest on a
    song, and for the next song while one plays, and keeps each link for 40 minutes.
  - The player opened the song's address twice, once for its length and once to play. Now once.

  I could not time it against a real song, as the probe's own sign-in has lapsed (more below), so
  this is for you to judge in the test.

### Playing every song

**Options, Play songs through Suno's website**, off until you turn it on. Then every song plays in
the Play window, with the same keys. A song you have downloaded still plays in BlisStudio's own
player; any other plays through suno.com's own player, in a browser hidden inside BlisStudio.
**File, Sign in to suno.com for playing** shows that browser on suno.com's sign-in page, once.
When you are in, it goes away by itself. Turning the option on offers to do it there and then.

What I found about suno.com, by opening it in that browser, not signed in, on a public song:

- The site has one lasting player, which BlisStudio can pause, move, speed up and make quieter,
  and which says where it is. A song's page has a Play button that starts it.
- The site does not play from an address BlisStudio could hand to its own player: it streams in
  small pieces through its own background script. So the browser has to play it, as planned in
  entry 1. That also means no "skip silence" there, and speed keeps the pitch as a browser does.
- Loading a song's page takes five to seven seconds before it will play. Moving from song to song
  inside the site, as the site does when you click a song, takes one or two. So when the option is
  on, BlisStudio opens suno.com out of sight as it starts, and moves within it. Measured, with a
  public song: about 2 seconds from Enter to sound for the first song, 1 second for the next.
- At the end of a song the site goes back to the start; BlisStudio hears that, and goes on to the
  next song as usual. Checked.
- The browser is Windows' WebView2, part of Windows 11. It normally needs a small extra file
  beside the program; BlisStudio starts it without, so it is still one file, now 1.6 MB.
- Its sign-in and pages are kept in `%LOCALAPPDATA%\BlisStudio\Browser`. Nothing is taken from your
  own browser. The guide explains all this, including Suno's terms, as you agreed in entry 1.

### What I checked, and what I could not

- 39 automatic tests pass, and clippy finds nothing.
- In a scratch copy, silent, not signed in to anything, on a public song: the Play window opens,
  reads correctly with the probe, plays the song, counts its time, and notices its end. The main
  window still reads correctly.
- No credits were spent.
- Untested, as it needs you:
  - signing in to suno.com in that browser, and above all whether **Apple's sign-in works inside
    it**, and whether BlisStudio then notices you are in;
  - your own songs, which are private, so a page I have never seen signed in;
  - every key in the Play window through the website;
  - how JAWS reads the sign-in window;
  - the quicker start for downloaded songs.

  These are in `test-milestone-2b.txt`. No step spends a credit.

### The probe's sign-in

The probe in `spike\suno-probe` has its own sign-in, in `test-data`. Suno refused to renew it today,
probably because last session's test renewed it from BlisStudio's side. It only matters when I
need to try something against your account myself; when it does, I will ask you to sign it in
again, which takes your browser for a minute.

### Questions

Q1. When the option is on, a song you have downloaded still plays in BlisStudio's own player,
which starts at once and can skip silence; others play through suno.com. Is that mix right, or
would you rather every song went the same way?

ANSWER: It makes sense to play downloaded songs locally. I assume that any changes to the song on Suno would just create a new version.

Q2. A song played through suno.com counts as a play there, as it would in your browser. Downloaded
songs played in BlisStudio do not. Is that all right?

ANSWER: Yes.

Q3. Next is milestone 3: making playlists, and adding and removing songs. Shall I go on to that once
you have tested this?

ANSWER: Yes.

## Entry 3 — Milestone 2: playing, downloading, lists, details, likes (2026-11-29)

### Done from your answers in entry 2

- Songs of one title side by side now read "v1", "v2" after the title. v1 is the older.
- Sign out asks first, with Stay signed in as the safe answer.
- Your name is in the exe's version information.
- The note to Suno is yours to send.
- Playlists: you can now see each playlist's songs in BlisStudio. Making playlists, and adding and
  removing songs, come in milestone 3. Suno's server has no way to rename or delete a playlist,
  or to delete a song.

### What there is now

- **The Play window**, VidFetch's, for songs downloaded once. Enter opens it and it starts
  playing. Same keys as VidFetch, apart from chapters: arrows, Home, End, T, volume, speed, and
  Page Down and Page Up for the next or previous song that can be played. At the end of a song the
  next one plays; Options, Play the next song at the end, turns that off.
- **Any other song** opens on suno.com, without asking, as you wanted. BlisStudio says why:
  "(title) has not been downloaded, so it opens on suno.com."
- **Download**, Ctrl+D or the new button. For a song never downloaded, it asks first, says how
  many download credits you have, and has Not now as the safe answer. A song downloaded before
  downloads again at no cost, without asking. Files go to Music\BlisStudio under the song's title,
  written under a temporary name and renamed when whole.
- **The Show box**, Alt+W, above the list: My songs, Liked songs, Downloaded songs, each playlist
  and each workspace, with their counts. The list's label says which list it is, always with L.
- **Find**, Ctrl+F: songs with those words in their title or style.
- **Song details**, Alt+Enter: style, length, date, model, who can see it, plays, likes, the
  description and the lyrics, in a window you read with the arrow keys.
- **Like**, Ctrl+L, which becomes Unlike on a song you like.
- Songs downloaded once say "downloaded" in the list.

### What I checked, and what I could not

- 39 automatic tests pass, and clippy finds nothing.
- With the probe, in a scratch copy, silent, signed in with the probe's sign-in:
  - the main window reads correctly with the Show box: "Show:, My songs";
  - BlisStudio found which songs were downloaded, opened the Play window on one of them by
    itself (a developer setting, as VidFetch has), fetched a fresh link from Suno, and played the
    30-second song to the end;
  - the Play window's controls all read correctly.
- No credits were spent.
- Untested, as I cannot press keys:
  - the Show box;
  - Find, Details, Like and Download;
  - every key in the Play window;
  - Page Down to another song;
  - how it all sounds with JAWS.

  These are in `test-milestone-2.txt`. Downloading a song you have already downloaded costs
  nothing; the test says which one to use, so no credit is spent unless you choose to.

### Questions

Q1. Only songs downloaded once can be played in BlisStudio. Of your 221 songs, I believe only
one or two have been downloaded, so nearly all still open on suno.com. Each first download uses a
download credit, and you have about 26 this month. The browser player agreed in entry 1 (phase 2b)
would play every song without a credit. Would you like that next, before playlists, or after?

ANSWER: Please do it next.

Q2. In the list, a song that plays in BlisStudio says "downloaded". Is that the right word, or
would you rather hear something like "plays here"?

ANSWER: Downloaded is good for now.

Q3. Downloads are named by the song's title alone, so two versions of one song become
"Bubu-Bubu.mp3" and "Bubu-Bubu (2).mp3". Would "Bubu-Bubu v1.mp3" and "Bubu-Bubu v2.mp3" be better?
That needs a little more work, as the v-number depends on the list it was chosen from.

ANSWER: v1 and v2 is more elegant, but if its a lot lof work, happy with just adding a number.

Q4. The Play window always starts a song from the beginning. VidFetch carries on where you
stopped. For songs, I thought starting from the beginning was more natural. Is it?

ANSWER: Yes

## Entry 2 — Phase 1 built: sign-in, your library, credits (2026-11-29)

### What there is

BlisStudio now opens as a window like VidFetch's: the Library list, a Play button, a Refresh
button and the Status box. The menus are File, Song, Account, View, Options and Help.

- **Sign in** (File menu) opens Suno's sign-in page in your browser, as NoteFetch does with Plaud.
  Escape in BlisStudio cancels. Sign out tells Suno the sign-in is finished with, then forgets it.
- **The library** lists all your songs, newest first, fetched 50 at a time until all have arrived.
  Each reads: title, the first eight words of its style, its length, the day it was made, and
  "liked" if you liked it. F5 fetches it again and keeps the song you were on.
- **Enter** on a song opens its page on suno.com. Playing inside BlisStudio is phase 2.
- **Ctrl+I** says your plan and credits. Account, Get more credits opens Suno's page for that.
- **Options**: Sounds on or off, and Sound volume. **Help**: the guide (a short one for now) and About.
- The first time it runs, a welcome note, then an offer to sign in.

### What I checked, and what I could not

- 25 automatic tests pass, among them that no Alt letter is used twice in the main window or in
  any menu. Clippy finds nothing. The release exe is 1.4 MB.
- The accessibility probe read the main window, signed out and signed in, and the welcome note.
  Every control has the right name, and no defects were found.
- Signed in, with a scratch copy of the probe's sign-in rather than yours, BlisStudio listed all
  221 songs and said "Signed in as" with your name, then "221 songs in your library." That used only free
  tools; no credits were spent.
- I could not press keys in it, so the menus, the context menu, Ctrl+I, sign-in through the browser
  and sign-out are untested. They are in `test-milestone-1.txt`.
- The probe's own sign-in in `test-data` has probably been renewed by that test, so the probe will
  need `login` again next time it is used. Nothing of yours outside `test-data` was touched.

### A bug found on the way

The sound player had room for four sounds, and the new fifth, Song ready, would have crashed
BlisStudio the first time a song finished. Fixed, with a test that plays every sound at every
volume.

### Questions

Q1. The sounds. BlisStudio shares NoteFetch's four sounds (done, finished, refused, attention),
on purpose, as the two come from the same family, and adds a fifth, Song ready: a rising chord,
slower than the others, for the moment a new song can be heard. You will first hear it in phase 3,
when making songs comes in. Are you happy for BlisStudio to share NoteFetch's sounds, or would
you rather it had its own?

ANSWER:
Happy with the same sounds.
Q2. Two songs of the same name. Suno makes two versions of each song, so the list often has two
"Bubu-Bubu" one under the other, told apart only by their length. Would you like something more,
such as "version 1" and "version 2", or is the length enough?

ANSWER:
The length may be clumsy to listen to. add "v1" and "v2" etc.
Q3. Writing to Suno. Suno has no accessibility contact that I could find. The only official ways
in are support@suno.com and a feedback form (forms.gle/TK4PPs6uHM5HTR9e8). The note is drafted
in `note-to-suno.txt`, in the BlisStudio folder. Git ignores that file, so it will never be
published. It asks for a stream address for songs, mentions the browser player BlisStudio may
offer until then, and asks whom to talk to about accessibility. It ends with "[your name]" for
you to fill in. Would you read it, change what you like, and send it yourself?

ANSWER:
Yes.
Q4. Your name in the exe. VidFetch's exe carries your full name as its "company". BlisStudio's
leaves it out for now, as the repository will be public and CLAUDE.md says no private details.
The MIT licence file has your name, as VidFetch's does. Would you like your name in the exe too?

ANSWER:
Yes.
Q5. "Play new songs when they are ready" is kept in the settings, set to no, but is not in the
Options menu yet. It comes with making songs, in phase 3, where it can be tried. Is that all right?

ANSWER:
Yes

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
