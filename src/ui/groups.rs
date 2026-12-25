//! Playlists and workspaces: new, rename, delete, publish, and songs put in,
//! taken out and moved.

use super::*;

/// The playlist or workspace chosen in the Show tree, or else the one shown:
/// true for a playlist.
pub(super) fn group_target(hwnd: HWND, app: &App) -> Option<(bool, Group)> {
    let tv = tree(hwnd);
    let picked = item_view(tv, selected_item(tv)).and_then(|i| app.offered.get(i));
    let view = match picked {
        Some(v @ (View::Playlist(..) | View::Workspace(..))) => v,
        // In the tree, on something else: not the one shown, which is not
        // what is under the keys.
        _ if unsafe { GetFocus() } == tv => return None,
        _ => &app.view,
    };
    let find = |groups: &[Group], id: &str, name: &str| {
        groups
            .iter()
            .find(|g| g.id == id)
            .cloned()
            .unwrap_or(Group {
                id: id.to_string(),
                name: name.to_string(),
                ..Group::default()
            })
    };
    match view {
        View::Playlist(id, name) => Some((true, find(&app.playlists, id, name))),
        View::Workspace(id, name) => Some((false, find(&app.workspaces, id, name))),
        _ => None,
    }
}

/// The Library items, worded for the playlist or workspace they act on, and
/// whether each applies.
/// `close`: a list the Show tree is on that can be taken out of it instead.
pub(super) fn group_items(
    target: Option<&(bool, Group)>,
    close: Option<&View>,
) -> [(i32, String, bool); 3] {
    if let Some(v) = close {
        let mut items = group_items(None, None);
        items[1] = (
            IDM_DELETE_GROUP,
            format!(
                "&Take {} out of the tree\tDelete",
                v.name().replace('&', "&&")
            ),
            true,
        );
        return items;
    }
    match target {
        Some((playlist, g)) => {
            let what = if *playlist { "playlist" } else { "workspace" };
            let name = g.name.replace('&', "&&");
            let public = if *playlist && g.public {
                format!("Make playlist {name} &private")
            } else if *playlist {
                format!("Make playlist {name} &public")
            } else {
                "Make this playlist &public".to_string()
            };
            [
                (
                    IDM_RENAME_GROUP,
                    format!("&Rename {what} {name}...\tF2"),
                    true,
                ),
                (
                    IDM_DELETE_GROUP,
                    format!("&Delete {what} {name}...\tDelete"),
                    true,
                ),
                (IDM_PUBLIC, public, *playlist),
            ]
        }
        None => [
            (
                IDM_RENAME_GROUP,
                "&Rename this playlist or workspace...\tF2".into(),
                false,
            ),
            (
                IDM_DELETE_GROUP,
                "&Delete this playlist or workspace...\tDelete".into(),
                false,
            ),
            (IDM_PUBLIC, "Make this playlist &public".into(), false),
        ],
    }
}

pub(super) const NO_GROUP: &str = "This is not a playlist or a workspace. Choose one in the Show tree first: they are in its Playlists and Workspaces branches.";

pub(super) fn what(playlist: bool) -> &'static str {
    if playlist { "playlist" } else { "workspace" }
}

/// Renames the playlist or workspace, on suno.com's own page, as Suno lets
/// apps do it only there (log entry 6).
pub(super) fn rename_group(hwnd: HWND, app: &mut App) {
    let Some((playlist, g)) = group_target(hwnd, app) else {
        return refused(hwnd, app, NO_GROUP);
    };
    if needs_sign_in(hwnd, app) {
        return;
    }
    let what = what(playlist);
    let Some(name) = crate::namebox::ask(
        hwnd,
        &format!("Rename {what} - BlisStudio"),
        &format!("&New name for the {what} {}:", g.name.replace('&', "&&")),
        &g.name,
        check_group_name,
    ) else {
        return say(hwnd, "Nothing renamed.");
    };
    let name = name.trim().to_string();
    if name == g.name {
        return say(hwnd, &format!("The {what} is already called {name}."));
    }
    let task = if playlist {
        Task::RenamePlaylist {
            id: g.id.clone(),
            name: name.clone(),
        }
    } else {
        Task::RenameWorkspace {
            id: g.id.clone(),
            old: g.name.clone(),
            name: name.clone(),
        }
    };
    let doing = format!("Renaming the {what} {} to {name}, on suno.com.", g.name);
    act(hwnd, app, task, &doing, g);
}

/// Moves the playlist or workspace to the trash on suno.com, after asking.
pub(super) fn delete_group(hwnd: HWND, app: &mut App) {
    let Some((playlist, g)) = group_target(hwnd, app) else {
        return refused(hwnd, app, NO_GROUP);
    };
    if needs_sign_in(hwnd, app) {
        return;
    }
    let what = what(playlist);
    let songs = if playlist {
        "Its songs stay in your library."
    } else {
        "Its songs may go to the trash with it, as Suno decides; they can be recovered there too."
    };
    let question = format!(
        "Delete the {what} {}? It goes to the trash on suno.com, where it can be recovered. {songs}",
        g.name
    );
    if !message::ask(hwnd, &question, "&Delete", "&Keep it", false) {
        return say(hwnd, "Nothing deleted.");
    }
    let task = if playlist {
        Task::DeletePlaylist { id: g.id.clone() }
    } else {
        Task::DeleteWorkspace {
            id: g.id.clone(),
            old: g.name.clone(),
        }
    };
    let doing = format!("Deleting the {what} {}, on suno.com.", g.name);
    act(hwnd, app, task, &doing, g);
}

/// Makes the playlist public, after asking, or private again.
pub(super) fn publish_group(hwnd: HWND, app: &mut App) {
    let Some((playlist, g)) = group_target(hwnd, app) else {
        return refused(hwnd, app, NO_GROUP);
    };
    if !playlist {
        return refused(
            hwnd,
            app,
            "Only a playlist can be made public. Workspaces are always private to you.",
        );
    }
    if needs_sign_in(hwnd, app) {
        return;
    }
    let public = !g.public;
    if public
        && !message::ask(
            hwnd,
            &format!(
                "Make the playlist {} public? Anyone will be able to find it and play it on suno.com.",
                g.name
            ),
            "Make &public",
            "&Keep it private",
            false,
        )
    {
        return say(hwnd, "The playlist stays private.");
    }
    let task = Task::Visibility {
        id: g.id.clone(),
        public,
    };
    let doing = format!(
        "Making the playlist {} {}, on suno.com.",
        g.name,
        if public { "public" } else { "private" }
    );
    act(hwnd, app, task, &doing, g);
}

/// The Show tree's context menu: the Library items, for the playlist or
/// workspace chosen.
pub(super) fn tree_menu(hwnd: HWND, app: &mut App, at: LPARAM) {
    let tv = tree(hwnd);
    let (x, y) = (
        (at.0 & 0xFFFF) as i16 as i32,
        ((at.0 >> 16) & 0xFFFF) as i16 as i32,
    );
    let mut point = POINT { x, y };
    unsafe {
        if (x, y) == (-1, -1) {
            // From the keyboard: under the chosen item. TVM_GETITEMRECT is
            // given the item in the rectangle's place.
            let mut r = RECT::default();
            *(&mut r as *mut RECT as *mut isize) = selected_item(tv).0;
            SendMessageW(
                tv,
                TVM_GETITEMRECT,
                Some(WPARAM(1)),
                Some(LPARAM(&mut r as *mut RECT as isize)),
            );
            point = POINT {
                x: r.left + 8,
                y: r.bottom,
            };
            let _ = ClientToScreen(tv, &mut point);
        } else {
            // A right click chooses the item under it first.
            let mut hit = TVHITTESTINFO {
                pt: point,
                ..Default::default()
            };
            let _ = ScreenToClient(tv, &mut hit.pt);
            let h = SendMessageW(
                tv,
                TVM_HITTEST,
                None,
                Some(LPARAM(&mut hit as *mut TVHITTESTINFO as isize)),
            )
            .0;
            if h != 0 {
                SendMessageW(
                    tv,
                    TVM_SELECTITEM,
                    Some(WPARAM(TVGN_CARET as usize)),
                    Some(LPARAM(h)),
                );
            }
        }
    }
    let target = group_target(hwnd, app);
    let close = closable(hwnd, app);
    // Only what applies: a context menu is made for the moment.
    let groups = group_items(target.as_ref(), close.as_ref());
    let mut items: Vec<(i32, &str, bool)> = Vec::new();
    let chosen = item_view(tv, selected_item(tv)).and_then(|i| app.offered.get(i));
    if let Some(view) = chosen {
        items.push((IDM_TREE_SHOW, "&Show this list\tEnter", false));
        // F5 is for the list shown.
        if *view == app.view {
            items.push((IDM_REFRESH, "&Fetch it again\tF5", false));
        }
    }
    let applying = groups.iter().filter(|(_, _, applies)| *applies);
    items.extend(applying.map(|(id, words, _)| (*id, words.as_str(), false)));
    if chosen.is_none() {
        // A branch, such as Playlists: what can be done from anywhere.
        items.push((IDM_FIND, "&Find songs...\tCtrl+F", false));
        items.push((IDM_FIND_ALL, "Find on &suno.com...\tCtrl+Shift+F", false));
    }
    let id = popup(hwnd, point, &items);
    if id != 0 {
        command(hwnd, app, id);
    }
}

/// A name Suno will take for a playlist or workspace, or what is wrong.
pub(super) fn check_group_name(name: &str) -> Option<String> {
    match name.trim().chars().count() {
        0 => Some("Type a name, then press Enter.".into()),
        n if n > 100 => Some(format!(
            "That is {n} characters; Suno takes names of up to 100. Make it shorter, then press Enter."
        )),
        _ => None,
    }
}

/// Asks the worker to make `change` to the chosen songs.
pub(super) fn change(hwnd: HWND, app: &mut App, change: Change) {
    let songs = chosen_songs(hwnd, app);
    if songs.is_empty() {
        return no_song(hwnd, app);
    }
    change_these(hwnd, app, change, songs);
}

/// Asks the worker to make `change` to `songs`, leaving out any row that is
/// not a song, such as a creator.
pub(super) fn change_these(hwnd: HWND, app: &mut App, change: Change, mut songs: Vec<Song>) {
    songs.retain(|s| !not_a_song(s));
    if songs.is_empty() {
        return refused(
            hwnd,
            app,
            "This is not a song, so it cannot go into a playlist or workspace. Choose a song first.",
        );
    }
    if needs_sign_in(hwnd, app) {
        return;
    }
    if songs.len() > 1 {
        say(hwnd, &format!("Changing {} songs.", songs.len()));
    }
    // A new playlist or workspace is made once, with every song put in it.
    if matches!(change, Change::NewPlaylist(_) | Change::NewWorkspace(_)) {
        let song = songs.remove(0);
        let also = songs
            .iter()
            .map(|s| (s.id.clone(), suno::title_of(s)))
            .collect();
        return change_one(app, change, song, also);
    }
    for song in songs {
        change_one(app, change.clone(), song, Vec::new());
    }
}

/// Sends one song's change to the worker.
pub(super) fn change_one(app: &mut App, change: Change, song: Song, also: Vec<(String, String)>) {
    // Out of the playlist or workspace shown, the song leaves the list.
    let leaves = matches!(
        (&change, &app.view),
        (Change::RemoveFromPlaylist(_) | Change::OutOfWorkspace(_), _)
            | (
                Change::MoveToWorkspace(_) | Change::NewWorkspace(_),
                View::Workspace(..)
            )
    );
    if !matches!(change, Change::Visibility(_)) {
        left_changed(app, |v| {
            matches!(v, View::Playlist(..) | View::Workspace(..))
        });
    }
    send(
        app,
        Command::Change {
            change,
            title: suno::title_of(&song),
            id: song.id,
            list: app.list,
            leaves,
            also,
        },
    );
}

/// Fills a submenu with `groups`, numbered from `base`, then a separator and
/// the item that makes a new one. The one shown now (`skip`) is left out.
pub(super) fn fill_groups(
    menu: HMENU,
    groups: &[Group],
    skip: Option<&str>,
    base: i32,
    new: (i32, &str),
) -> Vec<Group> {
    let offered: Vec<Group> = groups
        .iter()
        .filter(|g| Some(g.id.as_str()) != skip)
        .take(MOST_IN_MENU as usize)
        .cloned()
        .collect();
    unsafe {
        while GetMenuItemCount(Some(menu)) > 0 {
            let _ = DeleteMenu(menu, 0, MF_BYPOSITION);
        }
        for (i, g) in offered.iter().enumerate() {
            // An ampersand in a name is a letter key in a menu; doubled, it
            // is just an ampersand.
            let t = wide(&g.name.replace('&', "&&"));
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                (base + i as i32) as usize,
                PCWSTR(t.as_ptr()),
            );
        }
        if !offered.is_empty() {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        }
        let t = wide(new.1);
        let _ = AppendMenuW(menu, MF_STRING, new.0 as usize, PCWSTR(t.as_ptr()));
    }
    offered
}

/// The submenu of `menu` that holds command `id`, at any depth below it.
pub(super) fn submenu_with(menu: HMENU, id: i32) -> Option<HMENU> {
    unsafe {
        for i in 0..GetMenuItemCount(Some(menu)).max(0) {
            let sub = GetSubMenu(menu, i);
            if sub.is_invalid() {
                continue;
            }
            if (0..GetMenuItemCount(Some(sub))).any(|j| GetMenuItemID(sub, j) == id as u32) {
                return Some(sub);
            }
            if let Some(found) = submenu_with(sub, id) {
                return Some(found);
            }
        }
    }
    None
}

/// The Add to playlist and Move to workspace submenus, filled afresh.
pub(super) fn fill_group_menus(app: &mut App, playlists: HMENU, workspaces: HMENU) {
    let shown_playlist = match &app.view {
        View::Playlist(id, _) => Some(id.clone()),
        _ => None,
    };
    let shown_workspace = match &app.view {
        View::Workspace(id, _) => Some(id.clone()),
        _ => None,
    };
    app.menu_playlists = fill_groups(
        playlists,
        &app.playlists,
        shown_playlist.as_deref(),
        IDM_PLAYLISTS,
        (IDM_NEW_PLAYLIST, "&New playlist..."),
    );
    app.menu_workspaces = fill_groups(
        workspaces,
        &app.workspaces,
        shown_workspace.as_deref(),
        IDM_WORKSPACES,
        (IDM_NEW_WORKSPACE, "&New workspace..."),
    );
}
