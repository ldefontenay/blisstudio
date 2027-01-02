//! Studio's project picker is independent of the selected library song.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use crate::web::{Projects, StudioRow};

const IDD_PROJECTS: u16 = 139;
const IDC_PROJECT_LIST: i32 = 1400;
const IDC_PROJECT_DELETE: i32 = 1401;
const IDC_PROJECT_REFRESH: i32 = 1402;

pub(super) fn refresh(hwnd: HWND, app: &mut App) {
    act(
        hwnd,
        app,
        Task::StudioProjects(Projects::List),
        "Reading My Projects from Suno Studio.",
        Group::default(),
    );
}

pub(super) fn finished(
    hwnd: HWND,
    app: &mut App,
    action: &Projects,
    ok: bool,
    why: &str,
    data: serde_json::Value,
) {
    if !ok {
        let msg = match why {
            "signed-out" => "Sign in to Suno in the File menu first.",
            "offline" => "Suno Studio is offline. Try again later.",
            "changed" => {
                "The list changed. Reopen Studio, My projects and select the project again."
            }
            "empty" => "Studio did not show any tracks for this project. It may be empty.",
            "delete-menu" => "Studio did not offer Delete for this project.",
            _ if matches!(action, Projects::Delete(_)) => {
                "Deletion could not be verified. Check My Projects before trying again."
            }
            _ => "Could not read the Studio projects. Check your Studio sign-in and try again.",
        };
        return refused(hwnd, app, msg);
    }
    let Ok(rows) = serde_json::from_value::<Vec<StudioRow>>(data) else {
        return refused(hwnd, app, "Studio did not return a project list.");
    };
    if rows.is_empty() {
        return say(
            hwnd,
            if matches!(action, Projects::Delete(_)) {
                "Project removed. No Studio projects left."
            } else {
                "No Studio projects found."
            },
        );
    }
    if rows
        .iter()
        .any(|r| r.title.trim().is_empty() || r.key.is_empty())
        || rows.iter().map(|r| &r.key).collect::<HashSet<_>>().len() != rows.len()
    {
        return refused(
            hwnd,
            app,
            "Could not distinguish the Studio projects. Please refresh.",
        );
    }
    let removed = matches!(action, Projects::Delete(_));
    let mut list = List {
        rows: &rows,
        index: 0,
        removed,
    };
    loop {
        match show(hwnd, &mut list) {
            Some(IDC_PROJECT_REFRESH) => return refresh(hwnd, app),
            Some(id) if id == IDOK.0 || id == IDC_PROJECT_DELETE => {
                let Some(row) = rows.get(list.index) else {
                    return;
                };
                let (selection, status) = if id == IDC_PROJECT_DELETE {
                    if !confirm_delete(hwnd, &rows, list.index) {
                        continue;
                    }
                    (
                        Projects::Delete(row.clone()),
                        "Removing the selected Studio project.",
                    )
                } else {
                    (
                        Projects::Open(row.clone()),
                        "Opening the selected Studio project.",
                    )
                };
                return act(
                    hwnd,
                    app,
                    Task::StudioProjects(selection),
                    status,
                    Group::default(),
                );
            }
            Some(-1) | None => return refused(hwnd, app, "Could not open the project list."),
            _ => return,
        }
    }
}

fn confirm_delete(hwnd: HWND, rows: &[StudioRow], index: usize) -> bool {
    let line = label(rows, index);
    let question =
        format!("Delete this Studio project?\r\n{line}\r\nThis removes it from My Projects.");
    message::ask(hwnd, &question, "&Delete", "&Cancel", false)
}

fn label(rows: &[StudioRow], index: usize) -> String {
    let row = &rows[index];
    let detail = if row.detail.is_empty() {
        String::new()
    } else {
        format!(", {}", row.detail)
    };
    format!(
        "{}{detail}, project {} of {}",
        row.title,
        index + 1,
        rows.len()
    )
}

struct List<'a> {
    rows: &'a [StudioRow],
    index: usize,
    removed: bool,
}

fn show(owner: HWND, list: &mut List) -> Option<i32> {
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        Some(DialogBoxParamW(
            Some(instance.into()),
            PCWSTR(IDD_PROJECTS as usize as *const u16),
            Some(owner),
            Some(proc),
            LPARAM(list as *mut List as isize),
        ) as i32)
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    match msg {
        WM_INITDIALOG => {
            let _ = SetWindowLongPtrW(hwnd, GWLP_USERDATA, lp.0);
            let data = &*(lp.0 as *const List);
            let Ok(list) = GetDlgItem(Some(hwnd), IDC_PROJECT_LIST) else {
                let _ = EndDialog(hwnd, -1);
                return 1;
            };
            if data.removed {
                let _ = SetWindowTextW(
                    hwnd,
                    &HSTRING::from("Project removed - My projects - Suno Studio"),
                );
            }
            // Never let a failed insertion offset the mapping to Studio cards.
            for i in 0..data.rows.len() {
                let text = wide(&label(data.rows, i));
                if SendMessageW(
                    list,
                    LB_ADDSTRING,
                    None,
                    Some(LPARAM(text.as_ptr() as isize)),
                )
                .0 != i as isize
                {
                    let _ = EndDialog(hwnd, -1);
                    return 1;
                }
            }
            SendMessageW(list, LB_SETCURSEL, Some(WPARAM(data.index)), None);
            1
        }
        WM_VKEYTOITEM => {
            let cmd = match VIRTUAL_KEY((wp.0 & 0xffff) as u16) {
                VK_DELETE => IDC_PROJECT_DELETE,
                VK_F5 => IDC_PROJECT_REFRESH,
                _ => return -1,
            };
            let _ = PostMessageW(Some(hwnd), WM_COMMAND, WPARAM(cmd as usize), LPARAM(0));
            -2
        }
        WM_COMMAND => {
            let mut id = (wp.0 & 0xffff) as i32;
            if id == IDC_PROJECT_LIST && (wp.0 >> 16) as u32 == LBN_DBLCLK {
                id = IDOK.0;
            }
            if id == IDOK.0 || id == IDC_PROJECT_DELETE {
                let Some(index) = GetDlgItem(Some(hwnd), IDC_PROJECT_LIST).ok().and_then(|l| {
                    usize::try_from(SendMessageW(l, LB_GETCURSEL, None, None).0).ok()
                }) else {
                    return 1;
                };
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut List;
                let Some(data) = ptr.as_mut() else { return 1 };
                if index >= data.rows.len() {
                    return 1;
                }
                data.index = index;
            } else if id != IDCANCEL.0 && id != IDC_PROJECT_REFRESH {
                return 0;
            }
            let _ = EndDialog(hwnd, id as isize);
            1
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run by name with --ignored to exercise the native dialog with a screen
    /// reader. No browser, account or real projects are involved.
    #[test]
    #[ignore = "manual: select the second project, press Delete, Enter, then Escape"]
    fn studio_picker_keyboard() {
        let rows = ["one", "two"].map(|key| StudioRow {
            title: "Test project".into(),
            detail: "Dec 30".into(),
            key: key.into(),
        });
        let mut list = List {
            rows: &rows,
            index: 0,
            removed: false,
        };
        let owner = HWND::default();
        assert_eq!(show(owner, &mut list), Some(IDC_PROJECT_DELETE));
        assert_eq!(list.index, 1);
        assert!(!confirm_delete(owner, &rows, list.index));
        assert_eq!(show(owner, &mut list), Some(IDCANCEL.0));
    }

    #[test]
    fn distinguishes_identical_titles_and_dates() {
        let a = StudioRow {
            title: "Cover".into(),
            detail: "Dec 30".into(),
            key: "a".into(),
        };
        let b = StudioRow {
            key: "b".into(),
            ..a.clone()
        };
        let rows = [a, b];
        assert_eq!(label(&rows, 1), "Cover, Dec 30, project 2 of 2");
        assert_ne!(label(&rows, 0), label(&rows, 1));
    }
}
