//! Delete runs on a thread of its own, and the shell's windows for it (the confirmation, the progress, an error) have no
//! owner. Owned by the main window, they disable it, stay above it and minimize with it: nothing else could be done in
//! rexplorer until they were answered.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, MutexGuard};

use rexplorer_core::com::{ComInit, Pidl};
use rexplorer_core::folder::ShellFolder;
use rexplorer_core::item::ShellItem;
use rexplorer_core::menu::ContextMenu;
use rexplorer_core::undo::{self, Op};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::WM_APP;

use crate::App;

/// A delete has ended; its `Done` waits in `DELETED`.
pub(crate) const WM_DELETED: u32 = WM_APP + 34;
pub(crate) static DELETED: crate::mailbox::Mailbox<Box<Done>> = crate::mailbox::Mailbox::new();

pub(crate) enum What {
    /// File system paths, to the Recycle Bin through IFileOperation, which tells what Ctrl+Z restores.
    Paths(Vec<String>),
    /// The shell's own verb, for Shift+Delete, Home and virtual items: each folder's PIDL with its items' ones.
    Items { by_folder: Vec<(Pidl, Vec<Pidl>)>, shift: bool },
}

/// What the window does once the items are gone.
pub(crate) enum After {
    /// The rows of the tab with this `latest` counter; `picks` are its search results (`source::search_picks`).
    Rows { tab: Arc<AtomicU64>, picks: Vec<(usize, String)> },
    /// The Disk usage view `generation`.
    Map { generation: u64, path: PathBuf },
    /// The desktop's icons, which reload by themselves.
    Desktop,
}

pub(crate) struct Done {
    /// Held until the window has the undo entry: a Ctrl+Z handled before that is told a delete still runs.
    names: Claim,
    /// (original path, the Recycle Bin item) of each item Ctrl+Z can restore.
    pub(crate) recycled: Vec<(String, String)>,
    after: After,
}

/// The names (`ShellItem::parsing_name`) each delete still running works on.
static RUNNING: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());

fn running_names() -> MutexGuard<'static, Vec<Vec<String>>> {
    RUNNING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether a delete runs or waits for an answer.
pub(crate) fn running() -> bool {
    !running_names().is_empty()
}

/// A delete's entry in `RUNNING`, taken out when dropped.
struct Claim(Vec<String>);
impl Drop for Claim {
    fn drop(&mut self) {
        running_names().retain(|n| *n != self.0);
    }
}

/// Adds a delete of `names`; None when one of them is already being deleted (Delete held down, or pressed again while
/// the confirmation waits behind the window).
fn claim(names: Vec<String>) -> Option<Claim> {
    let mut all = running_names();
    let taken: HashSet<&String> = all.iter().flatten().collect();
    if names.iter().any(|n| taken.contains(n)) {
        return None;
    }
    all.push(names.clone());
    Some(Claim(names))
}

/// Deletes `what`, the items called `names`, and posts WM_DELETED to `hwnd` when it ended. False, and nothing done,
/// when one of them is already being deleted.
pub(crate) fn start(hwnd: HWND, names: Vec<String>, what: What, after: After) -> bool {
    let Some(names) = claim(names) else { return false };
    let hwnd = hwnd.0 as isize;
    // The process outlives its window until the delete has ended.
    let job = crate::source::job_started();
    std::thread::spawn(move || {
        let _job = job;
        let recycled = {
            let _com = ComInit::ole();
            match what {
                What::Paths(paths) => undo::recycle(HWND::default(), &paths, false),
                What::Items { by_folder, shift } => {
                    if let Some(menu) = menu_of(&by_folder) {
                        // Returns when the delete has ended (CMIC_MASK_NOASYNC).
                        let _ = menu.invoke_verb(HWND::default(), "delete", shift);
                    }
                    Vec::new()
                }
            }
        };
        let _ = DELETED.post(hwnd, WM_DELETED, Box::new(Done { names, recycled, after }));
    });
    true
}

/// The shell's menu over the items, all bound on this thread.
fn menu_of(by_folder: &[(Pidl, Vec<Pidl>)]) -> Option<ContextMenu> {
    let mut bound = Vec::new();
    for (folder, items) in by_folder {
        let f = ShellFolder::from_pidl(folder).ok()?;
        let items: Vec<ShellItem> = items.iter().map(|p| ShellItem { parent: f.folder.clone(), pidl: p.clone() }).collect();
        bound.push((f, items));
    }
    match bound.as_slice() {
        [(f, items)] => ContextMenu::for_items(f, &items.iter().collect::<Vec<_>>(), HWND::default()).ok(),
        many => {
            let items: Vec<(&Pidl, &ShellItem)> = many.iter().flat_map(|(f, items)| items.iter().map(move |i| (&f.pidl, i))).collect();
            ContextMenu::for_scattered(&items, HWND::default()).ok()
        }
    }
}

/// WM_DELETED: Ctrl+Z gets its entry, and the view the items were deleted in, which may not be the one shown any more,
/// drops them.
#[allow(clippy::boxed_local)] // the Box is the posted message payload
pub(crate) unsafe fn on_deleted(app: *mut App, done: Box<Done>) {
    let Done { names, recycled, after } = *done;
    (*app).undo.record(Op::Recycled(recycled));
    match after {
        After::Rows { tab, picks } => {
            crate::nav::delete_over(app, &tab, &names.0);
            crate::source::prune_search(app, &tab, &picks);
            crate::nav::refresh_home(app, &tab);
        }
        After::Map { generation, path } => crate::usage::forget_if_gone(app, generation, &path),
        After::Desktop => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_is_deleted_once_at_a_time() {
        let n = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let (ab, bc, c) = (n(&["claim-a", "claim-b"]), n(&["claim-b", "claim-c"]), n(&["claim-c"]));
        let first = claim(ab).expect("nothing else deletes a or b");
        assert!(claim(bc.clone()).is_none(), "b is being deleted");
        let other = claim(c).expect("the refused delete claimed nothing");
        // The delete has ended and its result waits for the window: Ctrl+Z has no entry to take yet.
        let waiting = Done { names: first, recycled: Vec::new(), after: After::Desktop };
        assert!(running());
        drop(other);
        assert!(claim(bc.clone()).is_none(), "still held by the waiting result");
        drop(waiting);
        assert!(claim(bc).is_some());
    }
}
