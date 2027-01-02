//! The context menu, the menu bar as it opens, and the main window's keys.

use super::*;

pub(super) fn context_menu(hwnd: HWND, app: &mut App, at: LPARAM) {
    let lb = list(hwnd);
    let (x, y) = (
        (at.0 & 0xFFFF) as i16 as i32,
        ((at.0 >> 16) & 0xFFFF) as i16 as i32,
    );
    let mut point = POINT { x, y };
    unsafe {
        if (x, y) == (-1, -1) {
            // From the keyboard: at the chosen song, or the list's corner.
            let i = SendMessageW(lb, LB_GETCARETINDEX, None, None).0.max(0) as usize;
            let mut r = RECT::default();
            SendMessageW(
                lb,
                LB_GETITEMRECT,
                Some(WPARAM(i)),
                Some(LPARAM(&mut r as *mut RECT as isize)),
            );
            point = POINT {
                x: r.left + 8,
                y: r.bottom,
            };
            let _ = ClientToScreen(lb, &mut point);
        } else {
            // A right click chooses the song under it first.
            let mut p = point;
            let _ = ScreenToClient(lb, &mut p);
            let hit = SendMessageW(
                lb,
                LB_ITEMFROMPOINT,
                None,
                Some(LPARAM(((p.y as isize) << 16) | (p.x as isize & 0xFFFF))),
            )
            .0;
            if (hit >> 16) & 0xFFFF == 0 {
                select_only(lb, (hit & 0xFFFF) as usize);
            }
        }
    }
    let Some(song) = chosen(hwnd, app).cloned() else {
        // An empty list still has things to do.
        let items = [
            (IDM_CREATE, "New &song...\tCtrl+N", false),
            (IDM_FIND, "&Find songs...\tCtrl+F", false),
            (IDM_REFRESH, "Fetch the list &again\tF5", false),
            (IDM_BACK, "&Back to the list before\tBackspace", false),
        ];
        let id = popup(hwnd, point, &items);
        if id != 0 {
            command(hwnd, app, id);
        }
        return;
    };
    let song = &song;
    let play_words = if playable(app, song) {
        "&Play\tEnter"
    } else {
        "&Play on suno.com\tEnter"
    };
    let like_words = if song.liked {
        "Un&like\tCtrl+L"
    } else {
        "&Like\tCtrl+L"
    };
    let public_words = public_words(song);
    // Only what works on this row (log entry 27, item 16): someone else's
    // song, or a creator or playlist, has other things to offer.
    let theirs = others(song);
    let row_only = not_a_song(song);
    let only_more = more_row(song);
    let by = creator_of(song).is_some();
    let play_words = match song.status.as_str() {
        "creator" => "&List their songs\tEnter",
        "public-playlist" | "album" => "&List its songs\tEnter",
        "genre" => "&List what is in it\tEnter",
        "more" => "&Fetch more\tEnter",
        _ => play_words,
    };
    let items = [
        (IDM_PLAY, play_words),
        (IDM_DOWNLOAD, "&Download...\tCtrl+D"),
        (IDM_DETAILS, "Song d&etails\tAlt+Enter"),
        (IDM_EDIT_SONG, "Edit the song's te&xt...\tF2"),
        (IDM_ANALYSIS, "A&bout the music\tCtrl+B"),
        (IDM_ASK, "As&k Suno about this song...\tCtrl+K"),
        (IDM_LIKE, like_words),
        (IDM_SONG_PUBLIC, public_words),
        (IDM_COMMENTS, "Comme&nts\tCtrl+Shift+C"),
        (IDM_CREATOR, "Son&gs by this creator"),
        (IDM_FOLLOW, "&Follow this creator"),
        (IDM_UNFOLLOW, "&Unfollow this creator"),
        (-3, "Rem&ix"),
        (0, ""),
        (-1, "&Add to playlist"),
        (IDM_REMOVE, "&Remove from this playlist\tDelete"),
        (-2, "Move to &workspace"),
        (IDM_OUT_OF_WORKSPACE, "&Take out of this workspace"),
        (IDM_TRASH_SONG, "Move to tras&h...\tDelete"),
        (IDM_RESTORE, "Re&store from the trash"),
        (IDM_PURGE, "Delete per&manently...\tDelete"),
        (0, ""),
        (IDM_OPEN_PAGE, "&Open on suno.com\tCtrl+O"),
        (IDM_STUDIO_OPEN, "Open in Studio and analy&ze stems..."),
        (IDM_STUDIO, "Export Studio pro&ject (multitrack)..."),
        (IDM_COPY_LINK, "&Copy link\tCtrl+C"),
        (IDM_MIDI, "Sa&ve as a MIDI file..."),
    ];
    let in_playlist = matches!(app.view, View::Playlist(..));
    let in_workspace = matches!(app.view, View::Workspace(..));
    let in_trash = app.view == View::Trash;
    let is_playlist = trashed_playlist(song);
    let id = unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let (Ok(playlists), Ok(workspaces)) = (CreatePopupMenu(), CreatePopupMenu()) else {
            let _ = DestroyMenu(menu);
            return;
        };
        fill_group_menus(app, playlists, workspaces);
        for (id, text) in items {
            let t = wide(text);
            match id {
                IDM_PLAY if row_only => {
                    let _ = AppendMenuW(menu, MF_STRING, id as usize, PCWSTR(t.as_ptr()));
                }
                _ if only_more => {}
                0 => {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
                }
                IDM_CREATOR | IDM_FOLLOW | IDM_UNFOLLOW if !by || in_trash => {}
                // Enter does this on a creator.
                IDM_CREATOR if song.status == "creator" => {}
                IDM_FOLLOW if row_only && song.liked => {}
                IDM_UNFOLLOW if row_only && !song.liked => {}
                IDM_COMMENTS if in_trash => {}
                IDM_DETAILS | IDM_LIKE | IDM_COMMENTS | -3..=-1 if row_only => {}
                IDM_DOWNLOAD | IDM_EDIT_SONG | IDM_SONG_PUBLIC | IDM_TRASH_SONG | -2 if theirs => {}
                IDM_STUDIO_OPEN | IDM_STUDIO
                    if theirs
                        || matches!(app.view, View::Web(..))
                        || in_trash
                        || !app.signed_in
                        || app.acting.is_some() => {}
                IDM_ANALYSIS | IDM_ASK | IDM_MIDI if theirs || row_only || in_trash => {}
                IDM_EDIT_SONG if in_trash => {}
                -3..=-1 if in_trash => {}
                -3 => {
                    if let Ok(sub) = CreatePopupMenu() {
                        for (rid, words) in REMIX_ITEMS {
                            if theirs && [IDM_WORDS, IDM_WHOLE, IDM_STEMS].contains(&rid) {
                                continue;
                            }
                            let w = wide(words);
                            let _ = AppendMenuW(sub, MF_STRING, rid as usize, PCWSTR(w.as_ptr()));
                        }
                        // Once the stems are made, their files.
                        if !theirs && crate::stems::of(&song.id).is_some() {
                            let w = wide("Download the stems into a &folder...");
                            let _ = AppendMenuW(
                                sub,
                                MF_STRING,
                                IDM_STEM_FILES as usize,
                                PCWSTR(w.as_ptr()),
                            );
                        }
                        let _ = AppendMenuW(menu, MF_POPUP, sub.0 as usize, PCWSTR(t.as_ptr()));
                    }
                }
                -1 | -2 => {
                    let sub = if id == -1 { playlists } else { workspaces };
                    let _ = AppendMenuW(menu, MF_POPUP, sub.0 as usize, PCWSTR(t.as_ptr()));
                }
                // Only what applies to this list: a context menu is made
                // for the moment, unlike the menu bar.
                IDM_REMOVE if !in_playlist => {}
                IDM_OUT_OF_WORKSPACE if !in_workspace => {}
                // In the trash, a song can be heard and restored; a
                // playlist there can only be restored.
                IDM_RESTORE | IDM_PURGE if !in_trash => {}
                IDM_RESTORE | IDM_PURGE => {
                    let _ = AppendMenuW(menu, MF_STRING, id as usize, PCWSTR(t.as_ptr()));
                }
                IDM_PLAY | IDM_DETAILS | IDM_OPEN_PAGE | IDM_COPY_LINK
                    if in_trash && is_playlist => {}
                IDM_DOWNLOAD | IDM_LIKE | IDM_SONG_PUBLIC | IDM_TRASH_SONG if in_trash => {}
                _ => {
                    let _ = AppendMenuW(menu, MF_STRING, id as usize, PCWSTR(t.as_ptr()));
                }
            }
        }
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            point.x,
            point.y,
            None,
            hwnd,
            None,
        )
        .0;
        let _ = DestroyMenu(menu);
        id
    };
    if id != 0 {
        command(hwnd, app, id);
    }
}

/// As any menu opens: grey what cannot apply, tick what is on, and word Like
/// for the chosen song. Every item is in the menu bar, so the whole bar is set
/// each time.
pub(super) fn init_menu(hwnd: HWND, app: &mut App) {
    let bar = unsafe { GetMenu(hwnd) };
    if let (Some(p), Some(w)) = (
        submenu_with(bar, IDM_NEW_PLAYLIST),
        submenu_with(bar, IDM_NEW_WORKSPACE),
    ) {
        fill_group_menus(app, p, w);
    }
    let enable = |id: i32, on: bool| unsafe {
        let _ = EnableMenuItem(
            bar,
            id as u32,
            MF_BYCOMMAND | if on { MF_ENABLED } else { MF_GRAYED },
        );
    };
    let song = chosen(hwnd, app);
    let signed = app.signed_in;
    let in_trash = app.view == View::Trash;
    // A song that can be heard; in the trash, a playlist cannot.
    let heard = song.is_some_and(|s| !trashed_playlist(s));
    // A song that can be changed: not one in the trash.
    let a_song = song.is_some_and(|s| !not_a_song(s)) && !in_trash;
    let usable = a_song && signed;
    enable(IDM_SIGN_OUT, signed);
    for (id, _) in SONG_ITEMS {
        enable(id, listen::is_open());
    }
    enable(IDM_PLAY, heard);
    let has_page = heard && !song.is_some_and(more_row);
    enable(IDM_OPEN_PAGE, has_page);
    enable(IDM_PROJECTS, signed && app.acting.is_none());
    enable(IDM_COPY_LINK, has_page);
    enable(IDM_DOWNLOAD, usable);
    enable(IDM_MIDI, usable);
    enable(IDM_ANALYSIS, usable);
    enable(IDM_ASK, usable);
    let discover = matches!(app.view, View::Web(..)) || song.is_some_and(others);
    let creator = song.is_some_and(|s| creator_of(s).is_some());
    enable(IDM_CREATOR, creator);
    enable(IDM_FOLLOW, creator && signed);
    enable(IDM_UNFOLLOW, creator && signed);
    enable(IDM_COMMENTS, a_song);
    enable(IDM_WRITE_COMMENT, a_song && signed);
    enable(
        IDM_MORE,
        matches!(&app.view, View::Web(p, _) if web_base(p) != "following"),
    );
    enable(
        IDM_STEM_FILES,
        usable && song.is_some_and(|s| crate::stems::of(&s.id).is_some()),
    );
    enable(
        IDM_DETAILS,
        heard && signed && !song.is_some_and(not_a_song),
    );
    enable(
        IDM_EDIT_SONG,
        usable && !discover && song.is_some_and(|s| !not_a_song(s)),
    );
    enable(IDM_NEW_PLAYLIST, usable);
    enable(IDM_NEW_WORKSPACE, usable);
    enable(IDM_TRASH_SONG, usable);
    enable(IDM_RESTORE, song.is_some() && signed && in_trash);
    enable(IDM_PURGE, song.is_some() && signed && in_trash);
    for (id, _) in REMIX_ITEMS {
        enable(id, usable);
    }
    // What works only on the user's own songs.
    for id in [
        IDM_DOWNLOAD,
        IDM_MIDI,
        IDM_ANALYSIS,
        IDM_ASK,
        IDM_NEW_WORKSPACE,
        IDM_TRASH_SONG,
        IDM_STEM_FILES,
        IDM_WORDS,
        IDM_WHOLE,
        IDM_STEMS,
    ] {
        if discover {
            enable(id, false);
        }
    }
    let usable_own = usable && !discover;
    enable(IDM_STUDIO_OPEN, usable_own && app.acting.is_none());
    enable(IDM_STUDIO, usable_own && app.acting.is_none());
    unsafe {
        let t = wide(song.map_or("Make p&ublic...", public_words));
        let _ = ModifyMenuW(
            bar,
            IDM_SONG_PUBLIC as u32,
            MF_BYCOMMAND | MF_STRING | if usable_own { MF_ENABLED } else { MF_GRAYED },
            IDM_SONG_PUBLIC as usize,
            PCWSTR(t.as_ptr()),
        );
    }
    enable(
        IDM_REMOVE,
        song.is_some() && signed && matches!(app.view, View::Playlist(..)),
    );
    enable(
        IDM_OUT_OF_WORKSPACE,
        song.is_some() && signed && matches!(app.view, View::Workspace(..)),
    );
    for i in 0..app.menu_playlists.len() as i32 {
        enable(IDM_PLAYLISTS + i, usable);
    }
    for i in 0..app.menu_workspaces.len() as i32 {
        enable(IDM_WORKSPACES + i, usable);
    }
    enable(IDM_CREDITS, signed);
    enable(IDM_MORE_CREDITS, signed);
    enable(IDM_NOTIFICATIONS, signed);
    enable(IDM_REFRESH, signed);
    enable(IDM_FIND, signed);
    enable(IDM_CREATE, signed);
    enable(IDM_UPLOAD, signed);
    enable(IDM_FROM_MIDI, signed);
    enable(IDM_SOUND, signed);
    enable(IDM_SPEECH, signed);
    enable(IDM_MAKE_VOICE, signed);
    enable(IDM_VOICES, signed);
    let like = if song.is_some_and(|s| s.liked) {
        "Un&like\tCtrl+L"
    } else {
        "&Like\tCtrl+L"
    };
    let check = |id: i32, on: bool| unsafe {
        let _ = CheckMenuItem(
            bar,
            id as u32,
            (MF_BYCOMMAND | if on { MF_CHECKED } else { MF_UNCHECKED }).0,
        );
    };
    unsafe {
        let t = wide(like);
        let _ = ModifyMenuW(
            bar,
            IDM_LIKE as u32,
            MF_BYCOMMAND | MF_STRING | if usable { MF_ENABLED } else { MF_GRAYED },
            IDM_LIKE as usize,
            PCWSTR(t.as_ptr()),
        );
        let at = config::VOLUMES
            .iter()
            .position(|v| v.0 == app.cfg.sound_volume)
            .unwrap_or(0) as u32;
        let _ = CheckMenuRadioItem(
            bar,
            IDM_VOLUME_QUIET as u32,
            IDM_VOLUME_LOUD as u32,
            IDM_VOLUME_QUIET as u32 + at,
            MF_BYCOMMAND.0,
        );
    }
    let target = group_target(hwnd, app);
    let close = closable(hwnd, app);
    for (id, text, applies) in group_items(target.as_ref(), close.as_ref()) {
        let t = wide(&text);
        unsafe {
            let _ = ModifyMenuW(
                bar,
                id as u32,
                MF_BYCOMMAND
                    | MF_STRING
                    | if applies && signed {
                        MF_ENABLED
                    } else {
                        MF_GRAYED
                    },
                id as usize,
                PCWSTR(t.as_ptr()),
            );
        }
    }
    check(IDM_SOUNDS, app.cfg.sounds);
    check(IDM_PLAY_NEXT, app.cfg.play_next);
    check(IDM_PLAY_NEW, app.cfg.play_new_songs);
    check(IDM_WEB_PLAY, app.cfg.play_through_website);
}

/// The main window's shortcuts. F1 is the dialog's own, as WM_HELP, and
/// Alt+Enter is caught in the message loop.
pub(super) fn shortcut(key: u16, on_list: bool, on_tree: bool) -> Option<i32> {
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    if down(VK_CONTROL) && down(VK_SHIFT) && !down(VK_MENU) && key == u16::from(b'F') {
        return Some(IDM_FIND_ALL);
    }
    if down(VK_CONTROL) && down(VK_SHIFT) && !down(VK_MENU) && key == u16::from(b'C') {
        return Some(IDM_COMMENTS);
    }
    if down(VK_CONTROL) && down(VK_SHIFT) && !down(VK_MENU) && key == u16::from(b'N') {
        return Some(IDM_NOTIFICATIONS);
    }
    if down(VK_MENU) || down(VK_SHIFT) {
        return None;
    }
    if on_list && down(VK_CONTROL) {
        if key == 0x20 {
            return Some(IDM_TOGGLE_CHOSEN);
        }
        // A list box moves the choice with Ctrl and an arrow, as without:
        // these move without changing what is chosen.
        if key == 0x26 {
            return Some(IDM_CARET_UP);
        }
        if key == 0x28 {
            return Some(IDM_CARET_DOWN);
        }
        if key == u16::from(b'A') {
            return Some(IDM_CHOOSE_ALL);
        }
        if key == u16::from(b'C') {
            return Some(IDM_COPY_LINK);
        }
    }
    if down(VK_CONTROL) && key == u16::from(b'M') {
        return Some(IDM_MORE);
    }
    if !down(VK_CONTROL) {
        if let Some(what) = listen::key_for(key, down(VK_SHIFT)) {
            return SONG_ITEMS.iter().find(|(_, w)| *w == what).map(|(i, _)| *i);
        }
        return match key {
            k if k == VK_F5.0 => Some(IDM_REFRESH),
            0x08 if on_list => Some(IDM_BACK),
            // Delete on a song takes it out of the playlist; in the Show
            // tree, it deletes the playlist or workspace, after asking.
            k if k == VK_DELETE.0 && on_list => Some(IDM_DELETE_KEY),
            k if k == VK_DELETE.0 && on_tree => Some(IDM_DELETE_GROUP),
            k if k == VK_F2.0 && on_tree => Some(IDM_RENAME_GROUP),
            k if k == VK_F2.0 && on_list => Some(IDM_EDIT_SONG),
            _ => None,
        };
    }
    match key as u8 {
        b'I' => Some(IDM_CREDITS),
        b'D' => Some(IDM_DOWNLOAD),
        b'L' => Some(IDM_LIKE),
        b'F' => Some(IDM_FIND),
        b'N' => Some(IDM_CREATE),
        b'G' => Some(IDM_DOING),
        // The same keys as in the Play window.
        b'B' => Some(IDM_ANALYSIS),
        b'K' => Some(IDM_ASK),
        b'E' => Some(IDM_EXTEND),
        b'O' => Some(IDM_OPEN_PAGE),
        _ => None,
    }
}
