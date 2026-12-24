//! The list of songs and the Show tree: what they say, how they are filled
//! without moving the user, what is chosen, and the way back.

use super::*;

/// What a list holds, as said once it has all arrived.
pub(super) fn list_said(view: &View, count: usize) -> String {
    let songs = match count {
        1 => "1 song".to_string(),
        n => format!("{n} songs"),
    };
    match (view, count) {
        (View::Mine, 0) => "Your library is empty. Press Ctrl+N to make your first song.".into(),
        (View::Mine, _) => format!("{songs} in your library."),
        (View::Liked, 0) => {
            "You have not liked any songs yet. Ctrl+L likes the chosen song.".into()
        }
        (View::Downloaded, 0) => {
            "None of your songs has been downloaded yet. Ctrl+D downloads the chosen song.".into()
        }
        (View::Search(q), 0) => format!("No songs found for {q}."),
        (View::Search(q), _) => format!("{songs} found for {q}."),
        (v, 0) => format!("{} has no songs.", v.name()),
        (v, _) => format!("{}: {songs}.", v.name()),
    }
}

/// The list's label: which list it is, always with L as its letter.
pub(super) fn list_label(view: &View) -> String {
    let name = view.name().replace('&', "&&");
    match view {
        View::Mine | View::Liked | View::Downloaded => format!("&List, {name}, newest first:"),
        _ => format!("&List, {name}:"),
    }
}

/// One line of the Show tree: its words, its depth (0 or 1), and the list
/// it shows, as a place in `offered`, or None for a branch.
pub(super) struct TreeLine {
    pub(super) words: String,
    pub(super) depth: u8,
    pub(super) view: Option<usize>,
}

/// The Show tree's lines: the user's own lists, then a Playlists branch and
/// a Workspaces branch, then the songs last found (milestone 3 test: a tree,
/// so playlists and workspaces are each one step away, found by name).
pub(super) fn tree_lines(app: &App) -> (Vec<TreeLine>, Vec<View>) {
    let mut offered = vec![View::Mine, View::Liked, View::Downloaded];
    let mut lines: Vec<TreeLine> = ["My songs", "Liked songs", "Downloaded songs"]
        .iter()
        .enumerate()
        .map(|(i, w)| TreeLine {
            words: w.to_string(),
            depth: 0,
            view: Some(i),
        })
        .collect();
    let count = |n: i64| {
        if n == 1 {
            "1 song".to_string()
        } else {
            format!("{n} songs")
        }
    };
    let branch = |what: &str, n: usize| match n {
        0 => format!("{what}, none yet"),
        _ => format!("{what}, {n}"),
    };
    // Discover: other people's music, read from suno.com's own pages
    // (log entry 17, Q3).
    lines.push(TreeLine {
        words: "Discover".into(),
        depth: 0,
        view: None,
    });
    let discover = [
        View::Web("/explore/feed/for-you".into(), "For you".into()),
        View::Web("/explore".into(), "Explore".into()),
        View::Web("following".into(), "Creators you follow".into()),
    ];
    for v in discover.into_iter().chain(app.discovered.iter().cloned()) {
        lines.push(TreeLine {
            words: v.name(),
            depth: 1,
            view: Some(offered.len()),
        });
        offered.push(v.clone());
        // Once read, a list of several kinds has a branch for each, so
        // that songs, creators and playlists are each one step away.
        if let View::Web(path, name) = &v
            && let Some(all) = app.web_cache.get(path)
        {
            let parts: Vec<(&str, &str, usize)> = WEB_PARTS
                .iter()
                .map(|&(part, words)| {
                    (part, words, all.iter().filter(|s| in_part(s, part)).count())
                })
                .filter(|p| p.2 > 0)
                .collect();
            if parts.len() > 1 {
                for (part, words, n) in parts {
                    lines.push(TreeLine {
                        words: format!("{words}, {n}"),
                        depth: 2,
                        view: Some(offered.len()),
                    });
                    offered.push(View::Web(
                        format!("{path}#{part}"),
                        format!("{name}, {}", words.to_lowercase()),
                    ));
                }
            }
        }
    }
    lines.push(TreeLine {
        words: branch("Playlists", app.playlists.len()),
        depth: 0,
        view: None,
    });
    for g in &app.playlists {
        lines.push(TreeLine {
            words: format!("{}, {}", g.name, count(g.count)),
            depth: 1,
            view: Some(offered.len()),
        });
        offered.push(View::Playlist(g.id.clone(), g.name.clone()));
    }
    lines.push(TreeLine {
        words: branch("Workspaces", app.workspaces.len()),
        depth: 0,
        view: None,
    });
    for g in &app.workspaces {
        lines.push(TreeLine {
            words: format!("{}, {}", g.name, count(g.count)),
            depth: 1,
            view: Some(offered.len()),
        });
        offered.push(View::Workspace(g.id.clone(), g.name.clone()));
    }
    lines.push(TreeLine {
        words: "Trash".into(),
        depth: 0,
        view: Some(offered.len()),
    });
    offered.push(View::Trash);
    if let View::Search(q) = &app.view {
        lines.push(TreeLine {
            words: format!("Songs found for {q}"),
            depth: 0,
            view: Some(offered.len()),
        });
        offered.push(app.view.clone());
    }
    (lines, offered)
}

pub(super) fn tree(hwnd: HWND) -> HWND {
    unsafe { GetDlgItem(Some(hwnd), IDC_SHOW).unwrap_or_default() }
}

/// Fill the Show tree, if anything in it has changed, and choose the list
/// shown. A branch holding that list is opened.
pub(super) fn fill_show(hwnd: HWND, app: &mut App) {
    let (lines, offered) = tree_lines(app);
    let words: Vec<String> = lines
        .iter()
        .map(|l| format!("{}{}", l.depth, l.words))
        .collect();
    let tv = tree(hwnd);
    let shown = offered.iter().position(|v| *v == app.view).unwrap_or(0);
    // Someone looking through the tree stays where they are when it is
    // brought up to date; it goes to the list shown when that has changed,
    // or when they are elsewhere (log entry 27, item 10).
    let changed = app.tree_view.as_ref() != Some(&app.view);
    let here = (!changed && unsafe { GetFocus() } == tv).then(|| selected_item(tv));
    let on = here
        .and_then(|h| item_view(tv, h))
        .and_then(|i| app.offered.get(i));
    let on_branch = here
        .filter(|&h| h.0 != 0 && item_view(tv, h).is_none())
        .map(|h| branch_name(&item_words(tv, h)).to_string());
    let at = on
        .and_then(|v| offered.iter().position(|o| same_place(o, v)))
        .unwrap_or(shown);
    let is_wanted = |l: &TreeLine| match &on_branch {
        Some(b) => l.view.is_none() && branch_name(&l.words) == b,
        None => l.view == Some(at),
    };
    let mut chosen = None;
    unsafe {
        if words != app.tree_lines {
            // Branches open now stay open.
            let open: Vec<String> = tree_items(tv)
                .into_iter()
                .filter(|&(h, _)| {
                    SendMessageW(
                        tv,
                        TVM_GETITEMSTATE,
                        Some(WPARAM(h.0 as usize)),
                        Some(LPARAM(TVIS_EXPANDED.0 as isize)),
                    )
                    .0 & TVIS_EXPANDED.0 as isize
                        != 0
                })
                .map(|(_, w)| branch_name(&w).to_string())
                .collect();
            SendMessageW(tv, TVM_DELETEITEM, None, Some(LPARAM(TVI_ROOT.0)));
            // The last item at each depth: the parent of the next one down.
            let mut parents = [TVI_ROOT; 3];
            for l in &lines {
                let mut t = wide(&l.words);
                let d = l.depth as usize;
                let insert = TVINSERTSTRUCTW {
                    hParent: if d == 0 { TVI_ROOT } else { parents[d - 1] },
                    hInsertAfter: TVI_LAST,
                    Anonymous: TVINSERTSTRUCTW_0 {
                        item: TVITEMW {
                            mask: TVIF_TEXT | TVIF_PARAM,
                            pszText: PWSTR(t.as_mut_ptr()),
                            lParam: LPARAM(l.view.map_or(-1, |v| v as isize)),
                            ..Default::default()
                        },
                    },
                };
                let h = HTREEITEM(
                    SendMessageW(
                        tv,
                        TVM_INSERTITEMW,
                        None,
                        Some(LPARAM(&insert as *const _ as isize)),
                    )
                    .0,
                );
                if d < parents.len() {
                    parents[d] = h;
                }
                if is_wanted(l) {
                    chosen = Some((h, parents[..d].to_vec()));
                }
            }
            for (h, w) in tree_items(tv) {
                if open.iter().any(|o| o == branch_name(&w)) {
                    SendMessageW(
                        tv,
                        TVM_EXPAND,
                        Some(WPARAM(TVE_EXPAND.0 as usize)),
                        Some(LPARAM(h.0)),
                    );
                }
            }
            // Development only: the tree's lines, for the probe to read.
            if crate::dev_var("BLISSTUDIO_PROBE").is_ok() {
                let _ = std::fs::write(
                    crate::config::local_dir().join("tree.txt"),
                    lines
                        .iter()
                        .map(|l| format!("{}{}", "  ".repeat(l.depth as usize), l.words))
                        .collect::<Vec<_>>()
                        .join(
                            "
",
                        ),
                );
            }
            app.tree_lines = words;
        } else if here.is_none() {
            chosen = tree_items(tv)
                .into_iter()
                .find(|&(h, _)| item_view(tv, h) == Some(at))
                .map(|(h, _)| (h, Vec::new()));
        }
        if let Some((h, above)) = chosen {
            for parent in above {
                SendMessageW(
                    tv,
                    TVM_EXPAND,
                    Some(WPARAM(TVE_EXPAND.0 as usize)),
                    Some(LPARAM(parent.0)),
                );
            }
            if selected_item(tv) != h {
                SendMessageW(
                    tv,
                    TVM_SELECTITEM,
                    Some(WPARAM(TVGN_CARET as usize)),
                    Some(LPARAM(h.0)),
                );
            }
        }
    }
    app.offered = offered;
    app.tree_view = Some(app.view.clone());
    set_text(hwnd, IDC_LIST_LABEL, &list_label(&app.view));
}

/// A tree line's name without the count after it, such as "Playlists" for
/// "Playlists, 5": the count changes, and it is still the same line.
pub(super) fn branch_name(words: &str) -> &str {
    words.rsplit_once(", ").map_or(words, |(name, _)| name)
}

/// The same line of the tree, even if what it is called has changed.
pub(super) fn same_place(a: &View, b: &View) -> bool {
    match (a, b) {
        (View::Playlist(a, _), View::Playlist(b, _)) => a == b,
        (View::Workspace(a, _), View::Workspace(b, _)) => a == b,
        (View::Web(a, _), View::Web(b, _)) => a == b,
        _ => a == b,
    }
}

/// Every item in the tree, with its words, top to bottom, branches open
/// or not.
pub(super) fn tree_items(tv: HWND) -> Vec<(HTREEITEM, String)> {
    let mut out = Vec::new();
    unsafe {
        let next = |h: HTREEITEM, how: u32| {
            HTREEITEM(
                SendMessageW(
                    tv,
                    TVM_GETNEXTITEM,
                    Some(WPARAM(how as usize)),
                    Some(LPARAM(h.0)),
                )
                .0,
            )
        };
        // Depth first, as the tree reads top to bottom.
        let mut stack = vec![next(HTREEITEM::default(), TVGN_ROOT)];
        while let Some(h) = stack.pop() {
            if h.0 == 0 {
                continue;
            }
            out.push((h, item_words(tv, h)));
            stack.push(next(h, TVGN_NEXT));
            stack.push(next(h, TVGN_CHILD));
        }
    }
    out
}

pub(super) fn item_words(tv: HWND, h: HTREEITEM) -> String {
    let mut buf = [0u16; 512];
    let mut item = TVITEMW {
        mask: TVIF_TEXT,
        hItem: h,
        pszText: PWSTR(buf.as_mut_ptr()),
        cchTextMax: buf.len() as i32,
        ..Default::default()
    };
    unsafe {
        SendMessageW(
            tv,
            TVM_GETITEMW,
            None,
            Some(LPARAM(&mut item as *mut _ as isize)),
        );
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..n])
}

/// The list an item shows, as a place in `offered`; None for a branch.
pub(super) fn item_view(tv: HWND, h: HTREEITEM) -> Option<usize> {
    if h.0 == 0 {
        return None;
    }
    let mut item = TVITEMW {
        mask: TVIF_PARAM,
        hItem: h,
        ..Default::default()
    };
    unsafe {
        SendMessageW(
            tv,
            TVM_GETITEMW,
            None,
            Some(LPARAM(&mut item as *mut _ as isize)),
        );
    }
    usize::try_from(item.lParam.0).ok()
}

pub(super) fn selected_item(tv: HWND) -> HTREEITEM {
    unsafe {
        HTREEITEM(SendMessageW(tv, TVM_GETNEXTITEM, Some(WPARAM(TVGN_CARET as usize)), None).0)
    }
}

/// The Show tree has stayed on a list: fetch it, unless it is the one shown.
/// A branch shows nothing by itself.
pub(super) fn show_chosen(hwnd: HWND, app: &mut App) {
    let tv = tree(hwnd);
    let Some(view) = item_view(tv, selected_item(tv))
        .and_then(|i| app.offered.get(i))
        .cloned()
    else {
        return;
    };
    if view != app.view {
        // Chosen in the tree: a fresh start, with nothing to go back to. A
        // part of the list shown, such as a search's creators, is still
        // that list, so the way back stays (test-milestone-16, step 12).
        if !same_list(&view, &app.view) {
            app.back.clear();
        }
        show_view(hwnd, app, view, false);
    }
}

/// Backspace in the list, or Escape: back to the list this one was opened
/// from, on the row that was chosen there. With nothing to go back to,
/// Backspace goes up to the Show tree, on this list; Escape says nothing.
pub(super) fn go_back(hwnd: HWND, app: &mut App, escape: bool) {
    let Some(Left { view, row, songs }) = app.back.pop() else {
        if !escape {
            say(hwnd, &format!("{}, in the Show tree.", app.view.name()));
            focus(hwnd, IDC_SHOW);
        }
        return;
    };
    // What was opened on the way is closed, and leaves the tree, as a folder
    // window's search does; chosen in the tree instead, it stays there.
    let left = app.view.clone();
    if !app.back.iter().any(|b| same_list(&b.view, &left)) && !same_list(&view, &left) {
        app.discovered.retain(|v| !same_list(v, &left));
    }
    if let Some(songs) = songs {
        return show_again(hwnd, app, view, row, songs);
    }
    show_view(hwnd, app, view, false);
    if row.is_empty() {
        return;
    }
    match app.songs.iter().position(|s| s.id == row) {
        // Shown at once, from what was kept.
        Some(at) if !app.fetching => select_only(list(hwnd), at),
        // On its way: chosen when it comes.
        _ => app.keep = Some(row),
    }
}

/// A list gone back to, as it was, on the same song: at once, with nothing
/// fetched. F5 fetches it again.
pub(super) fn show_again(hwnd: HWND, app: &mut App, view: View, row: String, songs: Vec<Song>) {
    app.view = view;
    app.list += 1;
    app.fetching = false;
    app.songs = songs;
    app.keep = Some(row).filter(|r| !r.is_empty());
    app.keep_all.clear();
    fill_list(hwnd, app, true);
    app.keep = None;
    fill_show(hwnd, app);
    say(hwnd, &list_said(&app.view, app.songs.len()));
}

/// Lists to go back to that hold other songs now are fetched again then.
pub(super) fn left_changed(app: &mut App, which: impl Fn(&View) -> bool) {
    for b in app.back.iter_mut().filter(|b| which(&b.view)) {
        b.songs = None;
    }
}

/// A song has changed, wherever it is kept to go back to.
pub(super) fn change_left(app: &mut App, id: &str, change: impl Fn(&mut Song)) {
    for b in app.back.iter_mut() {
        for s in b.songs.iter_mut().flatten().filter(|s| s.id == id) {
            change(s);
        }
    }
}

/// The search, creator or playlist opened from Discover that is chosen in
/// the Show tree, or any part of it: these can be taken out of the tree.
pub(super) fn closable(hwnd: HWND, app: &App) -> Option<View> {
    let tv = tree(hwnd);
    let v = item_view(tv, selected_item(tv)).and_then(|i| app.offered.get(i))?;
    match v {
        View::Search(_) => Some(v.clone()),
        _ => app.discovered.iter().find(|d| same_list(d, v)).cloned(),
    }
}

/// Delete in the Show tree, on a list opened from Discover or a search:
/// out of the tree. Nothing on suno.com changes, so nothing is asked. If it
/// is the list shown, the one before it is shown instead.
pub(super) fn close_list(hwnd: HWND, app: &mut App, view: View) {
    let shown = same_list(&app.view, &view);
    app.discovered.retain(|v| !same_list(v, &view));
    app.back.retain(|b| !same_list(&b.view, &view));
    say(hwnd, &format!("{} is out of the tree.", view.name()));
    if shown {
        let Left {
            view: before,
            row,
            songs,
        } = app.back.pop().unwrap_or(Left {
            view: View::Mine,
            row: String::new(),
            songs: None,
        });
        if let Some(songs) = songs {
            return show_again(hwnd, app, before, row, songs);
        }
        if !app.signed_in && !matches!(before, View::Web(..)) {
            // Nothing can be fetched: My songs, empty, as before signing in.
            app.view = View::Mine;
            app.list += 1;
            app.fetching = false;
            app.songs.clear();
            fill_list(hwnd, app, true);
            fill_show(hwnd, app);
            return;
        }
        show_view(hwnd, app, before, false);
        if row.is_empty() {
            return;
        }
        match app.songs.iter().position(|s| s.id == row) {
            Some(at) if !app.fetching => select_only(list(hwnd), at),
            _ => app.keep = Some(row),
        }
    } else {
        fill_show(hwnd, app);
    }
}

/// Whether two views are of one list: a part of a Discover list, such as
/// its creators, belongs to it.
pub(super) fn same_list(a: &View, b: &View) -> bool {
    match (a, b) {
        (View::Web(a, _), View::Web(b, _)) => web_base(a) == web_base(b),
        _ => a == b,
    }
}

/// Fetch and show the songs in `view`.
pub(super) fn show_view(hwnd: HWND, app: &mut App, view: View, asked: bool) {
    // Discover is read in the internal browser, which has a sign-in of
    // its own, and says if it is not signed in.
    if !matches!(view, View::Web(..)) && needs_sign_in(hwnd, app) {
        return;
    }
    let changed = view != app.view;
    app.view = view.clone();
    app.list += 1;
    app.fetching = true;
    if changed {
        app.keep = None;
        app.keep_all.clear();
        app.songs.clear();
        fill_list(hwnd, app, true);
        fill_show(hwnd, app);
    }
    set_text(
        hwnd,
        IDC_STATUS,
        &format!("Fetching {} from Suno.", view.name().to_lowercase_first()),
    );
    // Discover: read from suno.com's own pages, as Suno gives apps no way
    // to list other people's music. A list already read is shown again at
    // once; F5 reads it afresh.
    if let View::Web(path, name) = &view {
        let base = web_base(path).to_string();
        let name = web_name(&app.offered, &base).unwrap_or_else(|| name.clone());
        if app.web_cache.contains_key(&base) {
            show_web(hwnd, app, &base, false);
            return;
        }
        let path = &base;
        let (path, following) = if path == "following" {
            match app.me.as_ref().filter(|m| !m.handle.is_empty()) {
                Some(me) => (format!("/@{}", me.handle), true),
                None => {
                    app.fetching = false;
                    return refused(
                        hwnd,
                        app,
                        "Suno has not said who you are yet, so your profile cannot be read. Try again in a moment.",
                    );
                }
            }
        } else {
            (path.clone(), false)
        };
        let g = Group {
            id: base.clone(),
            name: name.clone(),
            ..Group::default()
        };
        return act(
            hwnd,
            app,
            Task::Browse {
                more: app
                    .web_more
                    .get(&base)
                    .copied()
                    .unwrap_or(first_rounds(&base)),
                path,
                following,
            },
            &format!("Fetching {name} from suno.com."),
            g,
        );
    }
    // Suno gives apps no way to list the trash: it is read from suno.com.
    if view == View::Trash {
        let g = Group {
            name: "Trash".into(),
            ..Group::default()
        };
        return act(
            hwnd,
            app,
            Task::ListTrash,
            "Fetching the trash from suno.com.",
            g,
        );
    }
    send(
        app,
        Command::Show {
            view,
            list: app.list,
            asked,
        },
    );
}

pub(super) trait LowerFirst {
    fn to_lowercase_first(&self) -> String;
}

impl LowerFirst for String {
    /// "My songs" as "my songs", but a name is left as it is.
    fn to_lowercase_first(&self) -> String {
        match self.as_str() {
            "My songs" => "your songs".into(),
            "Liked songs" => "the songs you like".into(),
            "Downloaded songs" => "your downloaded songs".into(),
            other => other.to_string(),
        }
    }
}

/// Fill the list from `app.songs`. Afresh: everything again, choosing the
/// songs chosen before. Otherwise what is new is added where it belongs and
/// what has changed is replaced where it is, so focus stays on its song and
/// the songs chosen stay chosen (log entry 27, items 9 and 14).
pub(super) fn fill_list(hwnd: HWND, app: &mut App, afresh: bool) {
    let lb = list(hwnd);
    let empty = HashSet::new();
    let texts = suno::list_texts(&app.songs, app.downloaded.as_ref().unwrap_or(&empty));
    let ids: Vec<String> = app.songs.iter().map(|s| s.id.clone()).collect();
    unsafe {
        // How many new songs are above those shown.
        let above = (!afresh)
            .then(|| added_above(&app.shown_ids, &ids))
            .flatten();
        let Some(above) = above else {
            return refill(hwnd, app, texts, ids, afresh);
        };
        if above > 0 {
            let caret = chosen_index(hwnd);
            for (i, text) in texts.iter().enumerate().take(above) {
                insert_row(lb, Some(i), text);
            }
            app.shown.splice(0..0, texts[..above].iter().cloned());
            match caret {
                Some(at) => put_caret(lb, at + above),
                None => select_only(lb, 0),
            }
        }
        let shown = app.shown.len();
        for (i, text) in texts.iter().enumerate().take(shown) {
            if app.shown[i] != *text {
                let caret = chosen_index(hwnd);
                let on = SendMessageW(lb, LB_GETSEL, Some(WPARAM(i)), None).0 > 0;
                SendMessageW(lb, LB_DELETESTRING, Some(WPARAM(i)), None);
                insert_row(lb, Some(i), text);
                if on {
                    SendMessageW(lb, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(i as isize)));
                }
                if let Some(at) = caret {
                    put_caret(lb, at);
                }
            }
        }
        let caret = chosen_index(hwnd);
        let mut found = None;
        for (id, text) in ids.iter().zip(&texts).skip(shown) {
            insert_row(lb, None, text);
            let at = SendMessageW(lb, LB_GETCOUNT, None, None).0 - 1;
            // Songs chosen before the refresh that are on a later page.
            if app.keep_all.contains(id) {
                SendMessageW(lb, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(at)));
            }
            if app.keep.as_ref() == Some(id) {
                found = Some(at as usize);
            }
        }
        // Last, as choosing a row moves the focus to it.
        if let Some(at) = found {
            if app.keep_all.is_empty() {
                select_only(lb, at);
            } else {
                put_caret(lb, at);
            }
            app.keep = None;
        } else if let Some(at) = caret {
            put_caret(lb, at);
        }
        if shown == 0 && !ids.is_empty() && caret.is_none() && chosen_index(hwnd).is_none() {
            select_only(lb, 0);
        }
        app.shown = texts;
        app.shown_ids = ids;
    }
}

/// The whole list again, with the songs chosen before still chosen.
pub(super) fn refill(
    hwnd: HWND,
    app: &mut App,
    texts: Vec<String>,
    ids: Vec<String>,
    afresh: bool,
) {
    let lb = list(hwnd);
    // Not a list fetched again: what is chosen now is what to keep.
    let (all, caret) = if afresh {
        (app.keep_all.clone(), app.keep.clone())
    } else {
        let name = |i: usize| app.shown_ids.get(i).cloned();
        (
            selected_rows(lb).into_iter().filter_map(name).collect(),
            chosen_index(hwnd).and_then(name),
        )
    };
    unsafe {
        SendMessageW(lb, LB_RESETCONTENT, None, None);
        for text in &texts {
            insert_row(lb, None, text);
        }
        if !ids.is_empty() {
            let at = caret
                .and_then(|c| ids.iter().position(|id| *id == c))
                .unwrap_or(0);
            select_only(lb, at);
            for (i, _) in ids.iter().enumerate().filter(|(_, id)| all.contains(*id)) {
                SendMessageW(lb, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(i as isize)));
            }
            // Several chosen, and the one with the focus not among them.
            if all.len() > 1 && !all.contains(&ids[at]) {
                SendMessageW(lb, LB_SETSEL, Some(WPARAM(0)), Some(LPARAM(at as isize)));
            }
            put_caret(lb, at);
        }
    }
    app.shown = texts;
    app.shown_ids = ids;
}

/// How many of `now` come before all of `before`, which are otherwise still
/// there in the same order, with any more after them. None if not so.
pub(super) fn added_above(before: &[String], now: &[String]) -> Option<usize> {
    let Some(first) = before.first() else {
        return Some(0);
    };
    let at = now.iter().position(|id| id == first)?;
    now[at..].starts_with(before).then_some(at)
}

/// A line in the list box, before row `at`, or last.
pub(super) unsafe fn insert_row(lb: HWND, at: Option<usize>, text: &str) {
    let t = wide(text);
    let at = at.unwrap_or(usize::MAX);
    unsafe {
        SendMessageW(
            lb,
            LB_INSERTSTRING,
            Some(WPARAM(at)),
            Some(LPARAM(t.as_ptr() as isize)),
        );
    }
}

/// The focus on row `at`, whatever is chosen: nothing is sent if it is
/// there already, so nothing is read out again.
pub(super) unsafe fn put_caret(lb: HWND, at: usize) {
    unsafe {
        if SendMessageW(lb, LB_GETCARETINDEX, None, None).0 != at as isize {
            SendMessageW(lb, LB_SETCARETINDEX, Some(WPARAM(at)), Some(LPARAM(0)));
        }
    }
}

pub(super) fn list(hwnd: HWND) -> HWND {
    unsafe { GetDlgItem(Some(hwnd), IDC_LIST).unwrap_or_default() }
}

/// The song with the focus in the list. The list allows several songs to
/// be chosen (Shift with the arrows, Ctrl+Space, Ctrl+A); what acts on one
/// song acts on this one.
pub(super) fn chosen_index(hwnd: HWND) -> Option<usize> {
    let lb = list(hwnd);
    unsafe {
        if SendMessageW(lb, LB_GETCOUNT, None, None).0 <= 0 {
            return None;
        }
        usize::try_from(SendMessageW(lb, LB_GETCARETINDEX, None, None).0).ok()
    }
}

/// The rows chosen in the list box, in order.
pub(super) fn selected_rows(lb: HWND) -> Vec<usize> {
    let n = unsafe { SendMessageW(lb, LB_GETSELCOUNT, None, None).0 };
    if n <= 0 {
        return Vec::new();
    }
    let mut items = vec![0i32; n as usize];
    unsafe {
        SendMessageW(
            lb,
            LB_GETSELITEMS,
            Some(WPARAM(n as usize)),
            Some(LPARAM(items.as_mut_ptr() as isize)),
        );
    }
    items
        .into_iter()
        .filter_map(|i| usize::try_from(i).ok())
        .collect()
}

/// Every song chosen in the list, in order; the focused one if none is.
pub(super) fn chosen_all(hwnd: HWND, app: &App) -> Vec<usize> {
    let mut out = selected_rows(list(hwnd));
    out.retain(|&i| i < app.songs.len());
    if out.is_empty()
        && let Some(i) = chosen_index(hwnd).filter(|&i| i < app.songs.len())
    {
        out.push(i);
    }
    out
}

/// The songs chosen, copied from the list, so that a question or a window
/// can come between choosing them and acting on them.
pub(super) fn chosen_songs(hwnd: HWND, app: &App) -> Vec<Song> {
    chosen_all(hwnd, app)
        .into_iter()
        .map(|i| app.songs[i].clone())
        .collect()
}

/// `i` alone chosen, with the focus, as LB_SETCURSEL would on a list that
/// allows only one.
pub(super) fn select_only(lb: HWND, i: usize) {
    unsafe {
        SendMessageW(lb, LB_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        SendMessageW(lb, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(i as isize)));
        SendMessageW(lb, LB_SETANCHORINDEX, Some(WPARAM(i)), None);
        SendMessageW(lb, LB_SETCARETINDEX, Some(WPARAM(i)), Some(LPARAM(0)));
    }
}

/// How many songs are chosen, in words.
pub(super) fn chosen_words(hwnd: HWND, app: &App) -> String {
    match chosen_all(hwnd, app).len() {
        1 => "1 song chosen.".to_string(),
        n => format!("{n} songs chosen."),
    }
}

/// Ctrl+Space in the list: the focused song chosen or not, as well as the
/// others.
pub(super) fn toggle_chosen(hwnd: HWND, app: &App) {
    let lb = list(hwnd);
    let Some(i) = chosen_index(hwnd) else {
        return;
    };
    let on = unsafe { SendMessageW(lb, LB_GETSEL, Some(WPARAM(i)), None).0 } > 0;
    unsafe {
        SendMessageW(
            lb,
            LB_SETSEL,
            Some(WPARAM(usize::from(!on))),
            Some(LPARAM(i as isize)),
        );
        SendMessageW(lb, LB_SETCARETINDEX, Some(WPARAM(i)), Some(LPARAM(0)));
    }
    let what = if on { "Not chosen." } else { "Chosen." };
    say(hwnd, &format!("{what} {}", chosen_words(hwnd, app)));
}

/// The kind of a row: 0 a song, 1 a creator, 2 a playlist, 3 an album,
/// 4 a genre.
pub(super) fn kind_of(song: &Song) -> usize {
    match song.status.as_str() {
        "creator" => 1,
        "public-playlist" => 2,
        "album" => 3,
        "genre" => 4,
        _ => 0,
    }
}

/// A Discover list holding more than one kind, where Ctrl+Up and Ctrl+Down
/// jump between them (log entry 20, Q1).
pub(super) fn mixed(app: &App) -> bool {
    matches!(app.view, View::Web(..))
        && app.songs.first().is_some_and(|f| {
            let k = kind_of(f);
            app.songs.iter().any(|s| !more_row(s) && kind_of(s) != k)
        })
}

/// Ctrl+Down: to the first row of the next kind, such as from the songs to
/// the first creator; Ctrl+Up: to the first row of this kind, or of the
/// kind before. The kind and how many are said.
pub(super) fn jump_kind(hwnd: HWND, app: &App, down: bool) {
    const WORDS: [(&str, &str); 5] = [
        ("song", "Songs"),
        ("creator", "Creators"),
        ("playlist", "Playlists"),
        ("album", "Albums"),
        ("genre", "Genres"),
    ];
    let Some(mut i) = chosen_index(hwnd).filter(|&i| i < app.songs.len()) else {
        return;
    };
    // The last row, which fetches more, belongs to the kind before it.
    if more_row(&app.songs[i]) {
        let Some(j) = i.checked_sub(1) else {
            return;
        };
        i = j;
    }
    let k = kind_of(&app.songs[i]);
    let start = |mut j: usize| {
        let k = kind_of(&app.songs[j]);
        while j > 0 && kind_of(&app.songs[j - 1]) == k {
            j -= 1;
        }
        j
    };
    let to = if down {
        (i + 1..app.songs.len()).find(|&j| !more_row(&app.songs[j]) && kind_of(&app.songs[j]) != k)
    } else {
        let s = start(i);
        if s < i {
            Some(s)
        } else if s > 0 {
            Some(start(s - 1))
        } else {
            None
        }
    };
    let Some(to) = to else {
        let (one, _) = WORDS[k];
        return say(
            hwnd,
            &if down {
                format!("No more after these {one}s.")
            } else {
                format!("These {one}s come first.")
            },
        );
    };
    select_only(list(hwnd), to);
    let kind = kind_of(&app.songs[to]);
    let n = app.songs[to..]
        .iter()
        .take_while(|s| kind_of(s) == kind)
        .count();
    let (one, many) = WORDS[kind];
    say(
        hwnd,
        &if n == 1 {
            format!("{many}: 1 {one}.")
        } else {
            format!("{many}: {n} {one}s.")
        },
    );
}

/// Ctrl+Up or Ctrl+Down in the list: on to the next song without changing
/// what is chosen, saying it and whether it is chosen.
pub(super) fn move_caret(hwnd: HWND, app: &App, down: bool) {
    let lb = list(hwnd);
    let Some(i) = chosen_index(hwnd) else {
        return;
    };
    let n = app.shown.len();
    let to = if down {
        (i + 1).min(n.saturating_sub(1))
    } else {
        i.saturating_sub(1)
    };
    unsafe {
        SendMessageW(lb, LB_SETCARETINDEX, Some(WPARAM(to)), Some(LPARAM(0)));
    }
    let on = unsafe { SendMessageW(lb, LB_GETSEL, Some(WPARAM(to)), None).0 } > 0;
    let text = app.shown.get(to).cloned().unwrap_or_default();
    let state = if on { "chosen" } else { "not chosen" };
    say(hwnd, &format!("{text}, {state}."));
}

/// Ctrl+A in the list: every song chosen.
pub(super) fn choose_all(hwnd: HWND) {
    let lb = list(hwnd);
    unsafe {
        SendMessageW(lb, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(-1)));
        // Said after the screen reader has had its say about the list.
        SetTimer(Some(hwnd), CHOSEN_TIMER, CHOSEN_MS, None);
    }
}

pub(super) fn chosen(hwnd: HWND, app: &App) -> Option<&Song> {
    chosen_index(hwnd).and_then(|i| app.songs.get(i))
}

/// The song's page on suno.com: the address Suno gave, or one made from its ID.
pub(super) fn page_of(song: &Song) -> String {
    if song.song_url.starts_with("https://") {
        song.song_url.clone()
    } else {
        format!("https://suno.com/song/{}", song.id)
    }
}

/// Whether the song plays in BlisStudio: every song, when songs play
/// through Suno's website; otherwise those downloaded once.
pub(super) fn playable(app: &App, song: &Song) -> bool {
    !not_a_song(song) && (app.cfg.play_through_website || downloaded(app, song))
}

/// Whether the song was downloaded once, and so plays in BlisStudio's own
/// player. Before that is known, every song is tried, and the Play window
/// says if it cannot.
pub(super) fn downloaded(app: &App, song: &Song) -> bool {
    app.downloaded.as_ref().is_none_or(|d| d.contains(&song.id))
}
