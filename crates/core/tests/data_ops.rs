//! rexplorer's data operations against temp folders: delete and undo, rename, New and a drop, run for real through the
//! shell. Where the shell picks a name, a direct IFileOperation run has to pick the same one.
//! These touch COM and the Recycle Bin: one at a time, never alongside other shell tests under load.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rexplorer_core::ShellFolder;
use rexplorer_core::com::ComInit;
use rexplorer_core::menu::ContextMenu;
use rexplorer_core::undo::{self, Op};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::TDM_CLICK_BUTTON;
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_DIRECTORY;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{
    FILEOPERATION_FLAGS, FOF_NO_UI, FOF_RENAMEONCOLLISION, FileOperation, IFileOperation, IShellItem, SHCreateItemFromParsingName,
};
use windows::core::{BOOL, HSTRING, PCWSTR, Result};

static SHELL: Mutex<()> = Mutex::new(());

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fixture(tag: &str) -> Fixture {
    // The long form: the shell records long names, and a runner's %TEMP% is a short one (RUNNER~1).
    let temp = std::fs::canonicalize(std::env::temp_dir()).unwrap();
    let dir = Path::new(temp.to_string_lossy().trim_start_matches(r"\\?\")).join(format!("rexplorer-dataops-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join("dst")).unwrap();
    Fixture(dir)
}

fn item(p: &Path) -> IShellItem {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(p.as_os_str()), None) }.unwrap()
}

/// Relative path (lowercase) to file content, "<dir>" for folders: the whole tree under `root`.
fn tree(root: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let rel = e.path().strip_prefix(root).unwrap().to_string_lossy().to_lowercase();
            if e.path().is_dir() {
                out.insert(rel, "<dir>".into());
                todo.push(e.path());
            } else {
                out.insert(rel, std::fs::read_to_string(e.path()).unwrap_or_default());
            }
        }
    }
    out
}

/// One run of the shell's engine, to compare the app's result with.
fn op(flags: FILEOPERATION_FLAGS, add: impl FnOnce(&IFileOperation) -> Result<()>) -> Result<()> {
    unsafe {
        let o: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
        o.SetOperationFlags(flags)?;
        add(&o)?;
        o.PerformOperations()
    }
}

/// Clicks button `id` (6 = Yes, 7 = No) of the first dialog this process shows within 10 s: the shell's own
/// confirmation, which would otherwise wait for a person. True when it found one.
fn answer_dialog(id: usize) -> std::thread::JoinHandle<bool> {
    unsafe extern "system" fn ours(h: HWND, found: LPARAM) -> BOOL {
        let mut pid = 0;
        let mut class = [0u16; 8];
        let n = unsafe {
            GetWindowThreadProcessId(h, Some(&mut pid));
            GetClassNameW(h, &mut class)
        } as usize;
        if pid == std::process::id() && String::from_utf16_lossy(&class[..n]) == "#32770" && unsafe { IsWindowVisible(h) }.as_bool() {
            unsafe { *(found.0 as *mut isize) = h.0 as isize };
            return BOOL(0);
        }
        BOOL(1)
    }
    std::thread::spawn(move || {
        for _ in 0..100 {
            let mut found = 0isize;
            let _ = unsafe { EnumWindows(Some(ours), LPARAM(&mut found as *mut isize as isize)) };
            if found != 0 {
                let h = HWND(found as *mut _);
                return unsafe { PostMessageW(Some(h), TDM_CLICK_BUTTON.0 as u32, WPARAM(id), LPARAM(0)) }.is_ok();
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        false
    })
}

/// src\x.txt "new" and dst\x.txt "old": the name conflict the dialog asks about.
fn conflict(fx: &Fixture) -> (PathBuf, PathBuf) {
    let (s, d) = (fx.0.join("src").join("x.txt"), fx.0.join("dst"));
    std::fs::write(&s, "new").unwrap();
    std::fs::write(d.join("x.txt"), "old").unwrap();
    (s, d)
}

#[test]
fn delete_to_the_bin_comes_back() {
    let _l = SHELL.lock();
    let _c = ComInit::sta();
    let fx = fixture("delete");
    let n = format!("rexplorer-dataops-{}.txt", std::process::id());
    let a = fx.0.join("src").join(&n);
    std::fs::write(&a, "a").unwrap();
    let a_str = a.to_string_lossy().into_owned();
    // The app's Delete key: undo::recycle, here without UI.
    if !undo::bin_takes(&a_str) {
        assert!(std::env::var_os("CI").is_none(), "a runner has a Recycle Bin: this must not be skipped there");
        println!("skipped: no Recycle Bin");
        return;
    }
    let done = undo::recycle(HWND::default(), std::slice::from_ref(&a_str), true);
    assert!(!a.exists());
    assert_eq!(done.len(), 1, "what went to the bin is recorded, or Ctrl+Z has nothing to restore");
    assert_eq!(done[0].0, a_str);
    // Ctrl+Z puts it back with the bin's own verb.
    let back = undo::reverse(HWND::default(), vec![Op::Recycled(done)]);
    for _ in 0..50 {
        if a.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(back, vec![Op::created(vec![a_str.clone()])]);
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "a");
}

#[test]
fn rename_onto_an_existing_name_loses_nothing() {
    let _l = SHELL.lock();
    let _c = ComInit::sta();
    let fx = fixture("rename");
    let d = fx.0.join("dst");
    std::fs::write(d.join("a.txt"), "a").unwrap();
    std::fs::write(d.join("b.txt"), "b").unwrap();
    // Renamed to a free name: b.txt keeps its content and a's content is still there.
    // F2 renames through ShellItem::rename (IShellFolder::SetNameOf), not IFileOperation: FOF_NO_UI would answer
    // the collision with "Yes to all" and overwrite b.txt, which the app never asks for. The shell asks, as Explorer
    // does, whether to rename to "b (2).txt"; the helper answers Yes.
    let (_, mut items) = rexplorer_core::folder::list(d.to_str().unwrap()).unwrap();
    let a_item = items.iter_mut().find(|i| i.parsing_name().to_lowercase().ends_with("a.txt")).unwrap();
    let answer = answer_dialog(6);
    let renamed = a_item.rename(HWND::default(), "b.txt", true);
    let asked = answer.join().unwrap_or(false);
    assert!(asked, "the shell asked nothing, so no collision was tried: {renamed:?}");
    let t = tree(&d);
    assert_eq!(t.get("b.txt").map(String::as_str), Some("b"));
    assert!(t.values().any(|v| v == "a"), "{t:?}");
    // Undo of a rename never lands on a taken name either.
    let a = d.join("a.txt").to_string_lossy().into_owned();
    assert!(!Path::new(&a).exists(), "Yes renames to a free name: {t:?}");
    let to = t.keys().find(|k| t[*k] == "a").map(|k| d.join(k).to_string_lossy().into_owned()).unwrap();
    std::fs::write(&a, "taken").unwrap();
    assert!(undo::reverse(HWND::default(), vec![Op::rename(a.clone(), to).unwrap()]).is_empty());
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "taken");
}

#[test]
fn new_folder_names_match_the_engine() {
    let _l = SHELL.lock();
    let _c = ComInit::sta();
    let fx = fixture("new");
    let (a, b) = (fx.0.join("src"), fx.0.join("dst"));
    // The app's New > Folder, twice: the second gets a free name.
    let f = ShellFolder::parse(a.to_str().unwrap()).unwrap();
    for _ in 0..2 {
        ContextMenu::for_background(&f, HWND::default()).unwrap().invoke_verb(HWND::default(), "NewFolder", false).unwrap();
    }
    let made = tree(&a);
    assert_eq!(made.len(), 2, "{made:?}");
    // The engine, asked for the first name twice, picks the same second name.
    let first = made.keys().min_by_key(|k| k.len()).unwrap().clone();
    for _ in 0..2 {
        op(FOF_NO_UI | FOF_RENAMEONCOLLISION, |o| unsafe { o.NewItem(&item(&b), FILE_ATTRIBUTE_DIRECTORY.0, &HSTRING::from(&first), PCWSTR::null(), None) }).unwrap();
    }
    assert_eq!(tree(&b), made);
}

#[path = "common/dialogs.rs"]
mod dialogs;
use dialogs::{SKIP, answer_conflict};

/// Waits up to 10 s for `done`.
fn eventually(done: impl Fn() -> bool) -> bool {
    (0..100).any(|_| {
        let ok = done();
        if !ok {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        ok
    })
}

/// src\x.txt "new" over dst\x.txt "old", and src\y.txt "y" whose name is free.
fn conflict_and_free(fx: &Fixture) -> (PathBuf, PathBuf, PathBuf) {
    let (s, d) = conflict(fx);
    let y = fx.0.join("src").join("y.txt");
    std::fs::write(&y, "y").unwrap();
    (s, y, d)
}

#[test]
fn a_drop_on_a_folder_does_what_a_paste_does() {
    use rexplorer_core::dragdrop::{data_object_of_paths, folder_drop_target};
    use windows::Win32::Foundation::POINTL;
    use windows::Win32::System::Ole::{DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_MOVE};
    use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
    let _l = SHELL.lock();
    let _c = ComInit::ole();
    // The folder's own drop target, as Explorer's view and rexplorer's list hand a drop to it; the effect it took.
    let drop = |paths: &[&Path], dest: &Path, effect: DROPEFFECT| -> Result<DROPEFFECT> {
        let data = data_object_of_paths(&paths.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>())?;
        let target = folder_drop_target(&ShellFolder::parse(&dest.to_string_lossy())?, HWND::default())?;
        let (keys, pt) = (MODIFIERKEYS_FLAGS(0), POINTL::default());
        let mut e = effect;
        unsafe {
            target.DragEnter(&data, keys, pt, &mut e)?;
            let took = e;
            target.Drop(&data, keys, pt, &mut e)?;
            Ok(took)
        }
    };
    let want = BTreeMap::from([("x.txt".into(), "old".into()), ("y.txt".into(), "y".into())]);
    for (effect, moving) in [(DROPEFFECT_COPY, false), (DROPEFFECT_MOVE, true)] {
        // No conflict: the file lands as a paste lands it.
        let fx = fixture(if moving { "drop-move" } else { "drop-copy" });
        let (x, y, d) = conflict_and_free(&fx);
        assert_eq!(drop(&[&y], &d, effect).unwrap(), effect, "the folder takes the offered effect");
        assert!(eventually(|| d.join("y.txt").exists() && (!moving || !y.exists())), "moving: {moving}");
        // A conflict asks the same dialog; Skip leaves both sides as they were.
        std::fs::write(&y, "y").unwrap();
        std::fs::remove_file(d.join("y.txt")).unwrap();
        let answer = answer_conflict(SKIP);
        let dropped = drop(&[&x, &y], &d, effect);
        let answered = answer.join().unwrap();
        assert_eq!(dropped.unwrap(), effect, "moving: {moving}");
        assert_eq!(answered, Ok(()), "moving: {moving}");
        assert!(eventually(|| tree(&d) == want && (!moving || !y.exists())), "moving: {moving}: {:?}", tree(&d));
        assert_eq!(std::fs::read_to_string(&x).unwrap(), "new", "the skipped source stays");
    }
}

#[test]
fn new_text_document_names_match_the_engine() {
    use windows::Win32::UI::Shell::{ASSOCF_NONE, ASSOCSTR_FRIENDLYDOCNAME, AssocQueryStringW};
    use windows::core::PWSTR;
    let _l = SHELL.lock();
    let _c = ComInit::sta();
    let fx = fixture("new-txt");
    let (a, b) = (fx.0.join("src"), fx.0.join("dst"));
    // The New submenu names the text entry after the .txt type, as the shell's New menu does.
    let mut buf = [0u16; 260];
    let mut n = buf.len() as u32;
    let _ = unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_FRIENDLYDOCNAME, &HSTRING::from(".txt"), PCWSTR::null(), Some(PWSTR(buf.as_mut_ptr())), &mut n) };
    let kind = String::from_utf16_lossy(&buf[..(n as usize).saturating_sub(1)]);
    let f = ShellFolder::parse(a.to_str().unwrap()).unwrap();
    let entries = ContextMenu::for_background(&f, HWND::default()).unwrap().new_items().unwrap();
    let Some((id, _)) = entries.iter().find(|(_, t)| t.replace('&', "").eq_ignore_ascii_case(&kind)).cloned() else {
        panic!("no New entry named {kind:?}: {entries:?}");
    };
    // The app's New > Text Document, twice, on a fresh menu each time as the app builds one per use.
    for _ in 0..2 {
        let m = ContextMenu::for_background(&f, HWND::default()).unwrap();
        let items = m.new_items().unwrap();
        let id = items.iter().find(|(_, t)| t.replace('&', "").eq_ignore_ascii_case(&kind)).map_or(id, |e| e.0);
        m.invoke_command(HWND::default(), id).unwrap();
    }
    assert!(eventually(|| tree(&a).len() == 2), "{:?}", tree(&a));
    let made = tree(&a);
    assert!(made.keys().all(|k| k.ends_with(".txt")) && made.values().all(String::is_empty), "{made:?}");
    // The engine, asked for the first name twice, picks the same second name and makes the same empty file.
    let first = made.keys().min_by_key(|k| k.len()).unwrap().clone();
    for _ in 0..2 {
        op(FOF_NO_UI | FOF_RENAMEONCOLLISION, |o| unsafe { o.NewItem(&item(&b), 0, &HSTRING::from(&first), PCWSTR::null(), None) }).unwrap();
    }
    assert_eq!(tree(&b), made);
}
