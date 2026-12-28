# What BlisStudio still does through suno.com's pages

Everything here goes through the hidden browser (`src\web.rs`), because Suno's MCP server has no tool
for it. The aim is to empty this table: each line that gets a tool moves to `feature-map.md`, and once
the last has gone the browser can go too.

At each check-up, read every new tool, argument and reply field against the "Would be replaced by"
column. `maintenance\check.py` complains if a `Task` in `web.rs` is missing here.

| What | In `web.rs` | Live check | Would be replaced by |
|---|---|---|---|
| Playing a song never downloaded | `WebPlayer` | live_explore_play_and_comments | A stream address in `audio-retrieve` or `audio-wait`, or the `create:playback` scope offered to the MCP server |
| Rename a playlist | `RenamePlaylist` | live_change | A playlists tool that edits |
| Delete a playlist | `DeletePlaylist` | live_change | A playlists tool that deletes |
| Make a playlist public or private | `Visibility` | live_change | A playlists tool with visibility |
| Rename a workspace | `RenameWorkspace` | none | A workspaces tool that edits |
| Delete a workspace | `DeleteWorkspace` | none | A workspaces tool that deletes |
| Move a song to the trash | `TrashSong` | none | A tool that trashes songs |
| List the trash | `ListTrash` | live_signed_in_pages | A library list that includes the trash |
| Restore a song | `RestoreSong` | none | A tool that restores |
| Restore a playlist | `RecoverPlaylist` | none | A tool that restores |
| Delete for good | `Purge` | none, on purpose: it is final | A tool that deletes for good |
| Discover: For you, Explore, search, creators, playlists, albums, genres, following | `Browse` | live_explore_play_and_comments, live_creator_and_playlist, live_signed_in_pages | Search or lists of other people's public songs; profiles; follows |
| Follow or unfollow | `Follow` | none: it reaches a real person | A follow tool |
| Read comments | `Comments` | live_explore_play_and_comments | A comments tool (`audio-retrieve` gives only their number) |
| Write a comment | `PostComment` | none: it reaches a real person | A comments tool |
| Notifications | `Notifications` | live_signed_in_pages | A notifications tool |
| Sign in, so that the above work | `sign_in_suno`, `check` | live_signed_in_pages | Nothing: it goes when they have all gone |
