use std::collections::HashSet;
use std::ptr;

use windows::Win32::Foundation::{HWND, LPARAM, PROPERTYKEY, RPC_E_WRONG_THREAD};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_DWORD, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};
use windows::Win32::UI::Shell::Common::{ITEMIDLIST, SHCOLSTATE, SHCOLSTATE_HIDDEN, SHCOLSTATE_ONBYDEFAULT, SHCOLSTATE_SECONDARYUI, SHCOLSTATE_TYPEMASK, SHCOLSTATE_TYPE_DATE, SHCOLSTATE_TYPE_INT, SHELLDETAILS, STRRET};
use windows::Win32::UI::Shell::{
    BHID_SFObject, CSIDL_DESKTOP, IEnumIDList, SHGetDesktopFolder, SHGetFolderLocation, ILClone, ILCombine, ILFindLastID, ILRemoveLastID, IShellFolder,
    IShellFolder2, IShellItem, SHCONTF_FOLDERS, SHCONTF_INCLUDEHIDDEN, SHCONTF_NAVIGATION_ENUM, SHCONTF_NONFOLDERS,
    SHCreateItemFromIDList, SHCreateItemFromParsingName, SHGDN_INFOLDER, SHGDN_NORMAL, SHGDNF, SHGetIDListFromObject,
    SHParseDisplayName, SIGDN_DESKTOPABSOLUTEEDITING, SIGDN_DESKTOPABSOLUTEPARSING,
    SIGDN_NORMALDISPLAY,
};
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, Result, w};

const THIS_PC: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";

use crate::com::{Pidl, strret_to_string, take_cotaskmem_string};
use crate::item::ShellItem;

/// An opened shell folder (filesystem or virtual).
pub struct ShellFolder {
    pub folder: IShellFolder,
    /// Absolute PIDL from the desktop root.
    pub pidl: Pidl,
    pub name: String,
    /// What `explorer.exe` and `SHCreateItemFromParsingName` accept.
    pub parsing_name: String,
    /// What the address bar shows ("This PC", "C:\Users").
    pub editing_name: String,
}

/// One detail column the folder shows by default.
#[derive(Clone)]
pub struct Column {
    /// The shell's column index; gaps are normal because off-by-default columns are skipped.
    pub index: u32,
    pub title: String,
    pub width_chars: i32,
    pub right_align: bool,
    /// The shell's value type (`SHCOLSTATE_TYPE_*`), masked.
    pub kind: SHCOLSTATE,
}

impl Column {
    /// Sizes and dates start with the biggest/newest on the first sort, as Explorer does.
    pub fn descending_first(&self) -> bool {
        self.kind == SHCOLSTATE_TYPE_INT || self.kind == SHCOLSTATE_TYPE_DATE
    }
}

impl ShellFolder {
    /// Opens a folder by parsing name: a path, a `shell:` name, or a `::{CLSID}` string.
    pub fn parse(name: &str) -> Result<ShellFolder> {
        let wide = HSTRING::from(name);
        let item: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None)? };
        Self::from_item(item)
    }

    /// The namespace root: the desktop as Explorer shows it (the user's and the public desktop folders merged).
    pub fn desktop() -> Result<ShellFolder> {
        Self::from_pidl(&unsafe { Pidl::from_raw(SHGetFolderLocation(None, CSIDL_DESKTOP as i32, None, 0)?) })
    }

    pub fn from_pidl(pidl: &Pidl) -> Result<ShellFolder> {
        let item: IShellItem = unsafe { SHCreateItemFromIDList(pidl.as_ptr())? };
        Self::from_item(item)
    }

    fn from_item(item: IShellItem) -> Result<ShellFolder> {
        unsafe {
            let folder: IShellFolder = item.BindToHandler(None, &BHID_SFObject)?;
            let pidl = Pidl::from_raw(SHGetIDListFromObject(&item)?);
            let name = take_cotaskmem_string(item.GetDisplayName(SIGDN_NORMALDISPLAY)?);
            let parsing_name = take_cotaskmem_string(item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)?);
            let editing_name = take_cotaskmem_string(item.GetDisplayName(SIGDN_DESKTOPABSOLUTEEDITING)?);
            Ok(ShellFolder { folder, pidl, name, parsing_name, editing_name })
        }
    }

    /// Absolute PIDL of a child; cheap, no binding happens.
    pub fn child_pidl(&self, item: &ShellItem) -> Pidl {
        unsafe { Pidl::from_raw(ILCombine(Some(self.pidl.as_ptr()), Some(item.pidl.as_ptr()))) }
    }

    /// Absolute PIDL of the containing folder, or `None` at the desktop root.
    pub fn parent_pidl(&self) -> Option<Pidl> {
        if self.pidl.is_empty() {
            return None;
        }
        let mut p = self.pidl.clone();
        unsafe { ILRemoveLastID(Some(p.as_mut_ptr())) }.as_bool().then_some(p)
    }

    /// An absolute PIDL as its parent folder and the item in it; None at the desktop root or when the parent will not
    /// open.
    pub fn split_pidl(pidl: &Pidl) -> Option<(ShellFolder, ShellItem)> {
        let mut up = pidl.clone();
        if up.is_empty() || !unsafe { ILRemoveLastID(Some(up.as_mut_ptr())) }.as_bool() {
            return None;
        }
        let parent = ShellFolder::from_pidl(&up).ok()?;
        let last = unsafe { ILClone(ILFindLastID(pidl.as_ptr())) };
        if last.is_null() {
            return None;
        }
        let item = ShellItem { parent: parent.folder.clone(), pidl: unsafe { Pidl::from_raw(last) } };
        Some((parent, item))
    }

    /// Opens a child of this folder.
    pub fn child(&self, item: &ShellItem) -> Result<ShellFolder> {
        Self::from_pidl(&self.child_pidl(item))
    }

    /// The containing folder, or `None` at the desktop root.
    pub fn parent(&self) -> Option<ShellFolder> {
        Self::from_pidl(&self.parent_pidl()?).ok()
    }

    /// Lists folders and files, hidden ones included (the UI decides what to show).
    pub fn enumerate(&self) -> Result<Vec<ShellItem>> {
        self.enumerate_with(SHCONTF_FOLDERS.0 | SHCONTF_NONFOLDERS.0, usize::MAX)
    }

    /// Lists the folder as Explorer's navigation does (`SHCONTF_NAVIGATION_ENUM`: Network then yields its devices as they
    /// answer, the last one up to 30 s on) and hands each item to `each` the moment the shell returns it; `each`
    /// says whether to go on. Blocks until the shell is done, so not for a window thread.
    pub fn enumerate_navigation(&self, mut each: impl FnMut(ShellItem) -> bool) -> Result<()> {
        let flags = (SHCONTF_FOLDERS.0 | SHCONTF_NONFOLDERS.0 | SHCONTF_INCLUDEHIDDEN.0 | SHCONTF_NAVIGATION_ENUM.0) as u32;
        let mut e: Option<IEnumIDList> = None;
        unsafe { self.folder.EnumObjects(HWND::default(), flags, &mut e).ok()? };
        let Some(e) = e else { return Ok(()) };
        loop {
            let (mut one, mut fetched) = ([ptr::null_mut::<ITEMIDLIST>(); 1], 0u32);
            if unsafe { e.Next(&mut one, Some(&mut fetched)) }.is_err() || fetched == 0 {
                return Ok(());
            }
            if !each(ShellItem { parent: self.folder.clone(), pidl: unsafe { Pidl::from_raw(one[0]) } }) {
                return Ok(());
            }
        }
    }

    /// Makes this folder and its `items`, bound on another thread, callable from this one. An apartment-threaded
    /// namespace (Libraries, .zip folders) refuses calls from any thread but the one it was bound on
    /// (RPC_E_WRONG_THREAD: empty names, no open, no copy), so it is bound again here and its items, whose child IDs
    /// stay valid, point at the new binding. Anything else is left as it is.
    pub fn adopt(&mut self, items: &mut [ShellItem]) -> Result<()> {
        // No one call tells: the Libraries root enumerates from any thread but refuses its items' display names, a
        // library answers those and refuses to enumerate (and then gives no in-folder names).
        let refused = |r: Result<()>| r.is_err_and(|e| e.code() == RPC_E_WRONG_THREAD);
        let name = |flags: SHGDNF| {
            items.first().map_or(Ok(()), |i| unsafe {
                let mut ret = STRRET::default();
                let r = i.parent.GetDisplayNameOf(i.pidl.as_ptr(), flags, &mut ret);
                if r.is_ok() {
                    strret_to_string(&mut ret, i.pidl.as_ptr()); // frees it
                }
                r
            })
        };
        let listing = || unsafe {
            let mut e: Option<IEnumIDList> = None;
            self.folder.EnumObjects(HWND::default(), SHCONTF_FOLDERS.0 as u32, &mut e).ok()
        };
        if !refused(name(SHGDN_NORMAL)) && !refused(name(SHGDN_INFOLDER)) && !refused(listing()) {
            return Ok(());
        }
        self.rebind(items)
    }

    /// Binds this folder again on the calling thread and points its `items` at the new binding.
    pub fn rebind(&mut self, items: &mut [ShellItem]) -> Result<()> {
        let fresh = Self::from_pidl(&self.pidl)?;
        for i in items.iter_mut().filter(|i| i.parent.as_raw() == self.folder.as_raw()) {
            i.parent = fresh.folder.clone();
        }
        *self = fresh;
        Ok(())
    }

    /// Releases this folder's COM object, and its `items`' references to it, on the calling thread, leaving the
    /// desktop folder (one object for the process, callable and releasable from any thread) in their place. For a
    /// listing made on a single-threaded apartment that ends with its thread: nothing of that apartment may be
    /// called or released after it. The IDs and names stay, and `rebind` on the receiving thread makes the listing
    /// usable; until then no item may be asked anything.
    pub fn park(&mut self, items: &mut [ShellItem]) -> Result<()> {
        let desktop = unsafe { SHGetDesktopFolder()? };
        for i in items.iter_mut().filter(|i| i.parent.as_raw() == self.folder.as_raw()) {
            i.parent = desktop.clone();
        }
        self.folder = desktop;
        Ok(())
    }

    /// Subfolders only, and no more than `max` of them (UI-thread callers bound their work).
    pub fn subfolders_up_to(&self, max: usize) -> Result<Vec<ShellItem>> {
        self.enumerate_with(SHCONTF_FOLDERS.0, max)
    }

    fn enumerate_with(&self, what: i32, max: usize) -> Result<Vec<ShellItem>> {
        let mut e: Option<IEnumIDList> = None;
        let flags = (what | SHCONTF_INCLUDEHIDDEN.0) as u32;
        unsafe { self.folder.EnumObjects(HWND::default(), flags, &mut e).ok()? };
        // S_FALSE with no enumerator means an empty folder.
        let Some(e) = e else { return Ok(Vec::new()) };

        let mut out = Vec::new();
        let mut batch: [*mut ITEMIDLIST; 256] = [ptr::null_mut(); 256];
        loop {
            let mut fetched = 0u32;
            let hr = unsafe { e.Next(&mut batch, Some(&mut fetched)) };
            if hr.is_err() || fetched == 0 {
                break;
            }
            for p in &batch[..fetched as usize] {
                out.push(ShellItem { parent: self.folder.clone(), pidl: unsafe { Pidl::from_raw(*p) } });
            }
            if out.len() >= max {
                break;
            }
        }
        if self.parsing_name == THIS_PC {
            self.append_known_folders(&mut out);
        }
        Ok(out)
    }

    /// shortcut: EnumObjects on This PC returns drives only; Explorer adds the folders registered under
    /// MyComputer\NameSpace itself, except the ones Windows 11 marks `HiddenByDefault`. Drop this if a Windows build
    /// starts enumerating them.
    fn append_known_folders(&self, out: &mut Vec<ShellItem>) {
        let mut seen: HashSet<String> = out.iter().map(|i| i.parsing_name()).collect();
        let path = w!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace");
        for guid in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER].into_iter().flat_map(|root| visible_namespace_keys(root, path)) {
            let full = HSTRING::from(format!("{THIS_PC}\\::{guid}"));
            let mut abs = ptr::null_mut();
            if unsafe { SHParseDisplayName(PCWSTR(full.as_ptr()), None, &mut abs, 0, None) }.is_err() {
                continue;
            }
            let abs = unsafe { Pidl::from_raw(abs) };
            let child = unsafe { Pidl::from_raw(ILClone(ILFindLastID(abs.as_ptr()))) };
            let item = ShellItem { parent: self.folder.clone(), pidl: child };
            if !item.display_name().is_empty() && seen.insert(item.parsing_name()) {
                out.push(item);
            }
        }
    }

    /// The columns this folder shows by default (Name, Date modified, Type, Size for filesystem folders).
    pub fn columns(&self) -> Vec<Column> {
        self.columns_where(|state, index| index == 0 || state.is_some_and(|s| s.0 & SHCOLSTATE_ONBYDEFAULT.0 != 0))
    }

    /// The columns a header right-click offers: the defaults plus the other ones Explorer lists (not those it keeps
    /// for its "More..." dialog).
    pub fn menu_columns(&self) -> Vec<Column> {
        self.columns_where(in_menu)
    }

    fn columns_where(&self, keep: impl Fn(Option<SHCOLSTATE>, u32) -> bool) -> Vec<Column> {
        let mut cols = Vec::new();
        let Ok(f2) = self.folder.cast::<IShellFolder2>() else { return cols };
        for index in 0..64 {
            let mut sd = SHELLDETAILS::default();
            if unsafe { f2.GetDetailsOf(ptr::null(), index, &mut sd) }.is_err() {
                break;
            }
            let state = unsafe { f2.GetDefaultColumnState(index) }.ok();
            let kind = SHCOLSTATE(state.map_or(0, |s| s.0 & SHCOLSTATE_TYPEMASK.0));
            if !keep(state, index) {
                continue;
            }
            // SHELLDETAILS is packed: copy the STRRET out before taking a reference.
            let mut ret = { sd.str };
            let title = unsafe { strret_to_string(&mut ret, ptr::null()) };
            // fmt 1 is LVCFMT_RIGHT (sizes, counts).
            cols.push(Column { index, title, width_chars: sd.cxChar, right_align: sd.fmt == 1, kind });
        }
        cols
    }

    /// The property behind a shell column (what `ShellItem::property_time` reads for a date column).
    pub fn column_key(&self, column: u32) -> Option<PROPERTYKEY> {
        let mut key = PROPERTYKEY::default();
        unsafe { self.folder.cast::<IShellFolder2>().ok()?.MapColumnToSCID(column, &mut key) }.ok().map(|_| key)
    }

    /// Shell-correct ordering by a column (folders first, locale-aware names, real dates and sizes).
    pub fn compare(&self, column: u32, a: &ShellItem, b: &ShellItem) -> std::cmp::Ordering {
        let hr = unsafe { self.folder.CompareIDs(LPARAM(column as isize), a.pidl.as_ptr(), b.pidl.as_ptr()) };
        // A failure HRESULT is no ordering; decoding it would make sort_by's comparator inconsistent.
        if hr.is_err() {
            return std::cmp::Ordering::Equal;
        }
        // The low 16 bits of the HRESULT hold the signed comparison result.
        ((hr.0 & 0xFFFF) as i16).cmp(&0)
    }
}

/// The `{GUID}` subkeys of `root\path` with whether each is `HiddenByDefault` (Windows 11 hides Documents, Music and
/// the like in This PC that way).
fn namespace_keys(root: HKEY, path: PCWSTR) -> Vec<(String, bool)> {
    let mut key = HKEY::default();
    if unsafe { RegOpenKeyExW(root, path, None, KEY_READ, &mut key) }.is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for index in 0.. {
        let mut name = [0u16; 128];
        let mut len = name.len() as u32;
        if unsafe { RegEnumKeyExW(key, index, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None) }.is_err() {
            break;
        }
        let guid = String::from_utf16_lossy(&name[..len as usize]);
        let (mut hidden, mut cb) = (0u32, 4u32);
        let read = unsafe { RegGetValueW(key, &HSTRING::from(guid.as_str()), w!("HiddenByDefault"), RRF_RT_REG_DWORD, None, Some((&mut hidden as *mut u32).cast()), Some(&mut cb)) };
        if guid.starts_with('{') {
            out.push((guid, read.is_ok() && hidden == 1));
        }
    }
    let _ = unsafe { RegCloseKey(key) };
    out
}

fn visible_namespace_keys(root: HKEY, path: PCWSTR) -> Vec<String> {
    namespace_keys(root, path).into_iter().filter(|k| !k.1).map(|k| k.0).collect()
}

/// Whether the header menu offers a column: Name, the defaults, and any not hidden or kept for the "More..." dialog.
fn in_menu(state: Option<SHCOLSTATE>, index: u32) -> bool {
    index == 0 || state.is_some_and(|s| s.0 & SHCOLSTATE_ONBYDEFAULT.0 != 0 || s.0 & (SHCOLSTATE_HIDDEN.0 | SHCOLSTATE_SECONDARYUI.0) == 0)
}

/// Convenience for the UI: open then list.
pub fn list(name: &str) -> Result<(ShellFolder, Vec<ShellItem>)> {
    let f = ShellFolder::parse(name)?;
    let items = f.enumerate()?;
    Ok((f, items))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::com::ComInit;
    use windows::Win32::UI::Shell::Common::SHCOLSTATE_TYPE_STR;

    #[test]
    fn descending_first_by_type() {
        let c = |kind| Column { index: 0, title: String::new(), width_chars: 0, right_align: false, kind };
        assert!(c(SHCOLSTATE_TYPE_INT).descending_first() && c(SHCOLSTATE_TYPE_DATE).descending_first());
        assert!(!c(SHCOLSTATE_TYPE_STR).descending_first());
    }

    #[test]
    fn in_menu_rule() {
        let st = |s: SHCOLSTATE| Some(s);
        assert!(in_menu(st(SHCOLSTATE_ONBYDEFAULT), 3));
        assert!(in_menu(st(SHCOLSTATE(0)), 3));
        assert!(!in_menu(st(SHCOLSTATE_SECONDARYUI), 3));
        assert!(!in_menu(st(SHCOLSTATE_HIDDEN), 3));
        assert!(in_menu(st(SHCOLSTATE(SHCOLSTATE_ONBYDEFAULT.0 | SHCOLSTATE_SECONDARYUI.0)), 3));
        assert!(in_menu(None, 0));
        assert!(!in_menu(None, 5));
    }

    #[test]
    fn adopt_gives_libraries_their_names_here() {
        let _c = ComInit::sta();
        // The Libraries root and a library; none on a server image, and an empty one has nothing to look at.
        for lib in [r"::{031E4825-7B94-4DC3-B131-E946B44C8DD5}", r"::{031E4825-7B94-4DC3-B131-E946B44C8DD5}\Documents.library-ms"] {
            if !ShellFolder::parse(lib).and_then(|f| f.enumerate()).is_ok_and(|v| !v.is_empty()) {
                continue;
            }
            let (mut f, mut items) = bound_elsewhere(std::path::Path::new(lib));
            f.adopt(&mut items).unwrap();
            assert!(!items[0].display_name().is_empty() && !items[0].in_folder_name().is_empty(), "{lib}: rebound here, it answers");
            assert!(f.enumerate().is_ok(), "{lib}");
        }
    }

    /// Binds `name` and lists it on an MTA thread, as the app's loader does.
    fn bound_elsewhere(name: &std::path::Path) -> (ShellFolder, Vec<ShellItem>) {
        let name = name.to_str().unwrap().to_string();
        let addr = std::thread::spawn(move || {
            let _c = ComInit::mta();
            let f = ShellFolder::parse(&name).unwrap();
            let items = f.enumerate().unwrap();
            Box::into_raw(Box::new((f, items))) as usize
        })
        .join()
        .unwrap();
        // The MTA ended with its thread; the shell keeps the objects alive (the app's loader thread ends too).
        *unsafe { Box::from_raw(addr as *mut (ShellFolder, Vec<ShellItem>)) }
    }

    #[test]
    fn adopt_rebinds_only_a_folder_this_thread_cannot_call() {
        let _c = ComInit::sta();
        let dir = std::env::temp_dir().join(format!("rexplorer-test-adopt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), b"x").unwrap();
        // An empty .zip, as New > Compressed (zipped) Folder makes it: the end-of-central-directory record alone.
        let zip = dir.join("e.zip");
        std::fs::write(&zip, [b"PK\x05\x06".as_slice(), &[0u8; 18]].concat()).unwrap();

        let (mut f, mut items) = bound_elsewhere(&dir);
        let before = f.folder.as_raw();
        f.adopt(&mut items).unwrap();
        assert_eq!(f.folder.as_raw(), before, "a file system folder works from any thread");
        assert!(items.iter().any(|i| i.file_name() == "a.txt"));

        let (mut z, mut none) = bound_elsewhere(&zip);
        assert!(z.enumerate().is_err(), "zipfldr refuses another thread");
        z.adopt(&mut none).unwrap();
        assert!(z.enumerate().is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_parked_listing_keeps_nothing_of_its_thread_and_answers_after_rebind() {
        let _c = ComInit::sta();
        let dir = std::env::temp_dir().join(format!("rexplorer-test-park-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), b"x").unwrap();
        let path = dir.to_str().unwrap().to_string();
        // As the app's FTP loader does: bound and listed on a single-threaded apartment that ends with its thread.
        let addr = std::thread::spawn(move || {
            let _c = ComInit::sta();
            let mut f = ShellFolder::parse(&path).unwrap();
            let mut items = f.enumerate().unwrap();
            let bound = f.folder.as_raw();
            f.park(&mut items).unwrap();
            assert!(f.folder.as_raw() != bound && items.iter().all(|i| i.parent.as_raw() == f.folder.as_raw()), "no reference to the worker's object is left");
            Box::into_raw(Box::new((f, items))) as usize
        })
        .join()
        .unwrap();
        let (mut f, mut items) = *unsafe { Box::from_raw(addr as *mut (ShellFolder, Vec<ShellItem>)) };
        let parked = f.folder.as_raw();
        f.rebind(&mut items).unwrap();
        assert!(f.folder.as_raw() != parked && items.iter().all(|i| i.parent.as_raw() == f.folder.as_raw()), "bound again here");
        assert!(items.iter().any(|i| i.file_name() == "a.txt"));
        assert!(f.enumerate().is_ok_and(|v| v.len() == items.len()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn menu_columns_extend_the_defaults() {
        let _c = ComInit::sta();
        let dir = std::env::temp_dir().join(format!("rexplorer-test-menucols-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = ShellFolder::parse(dir.to_str().unwrap()).unwrap();
        let (defaults, menu) = (f.columns(), f.menu_columns());
        let _ = std::fs::remove_dir_all(&dir);
        assert!(defaults.iter().all(|d| menu.iter().any(|m| m.index == d.index)));
        assert!(menu.len() > defaults.len());
        assert_eq!(menu[0].index, 0);
    }

    #[test]
    fn parses_windows_dir() {
        let _c = ComInit::sta();
        let f = ShellFolder::parse(r"C:\Windows").unwrap();
        assert_eq!(f.name, "Windows");
        assert_eq!(f.parsing_name, r"C:\Windows");
        assert_eq!(f.editing_name, r"C:\Windows");
        assert_eq!(f.parent().unwrap().parsing_name, r"C:\");
    }

    #[test]
    fn enumerates_temp_dir_contents() {
        let _c = ComInit::sta();
        let dir = std::env::temp_dir().join(format!("rexplorer-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for n in ["a.txt", "b.txt", "c.txt"] {
            std::fs::write(dir.join(n), b"x").unwrap();
        }
        let (f, mut items) = list(dir.to_str().unwrap()).unwrap();
        // Display names follow the user's "hide extensions for known file types" setting.
        let bare = |s: String| s.trim_end_matches(".txt").to_string();
        items.sort_by(|a, b| f.compare(0, a, b));
        let names: Vec<(String, bool)> =
            items.iter().map(|i| (bare(i.display_name()), i.is_folder())).collect();
        // Column titles are localized; filesystem folders always expose Name, Size, Type, Date modified.
        let cols = f.columns();
        assert!(cols.len() >= 4, "{} columns", cols.len());
        let a = items.iter().find(|i| bare(i.display_name()) == "a").unwrap();
        let size_of_a = a.detail(cols[1].index);
        let sizes = (a.size(), items.iter().find(|i| i.is_folder()).unwrap().size());
        std::fs::remove_dir_all(&dir).unwrap();
        // Folders sort first.
        assert_eq!(
            names,
            vec![
                ("sub".into(), true),
                ("a".into(), false),
                ("b".into(), false),
                ("c".into(), false)
            ]
        );
        assert_eq!(cols[0].kind, SHCOLSTATE_TYPE_STR, "Name");
        assert!(cols.iter().any(|c| c.kind == SHCOLSTATE_TYPE_DATE), "a date column");
        assert!(size_of_a.starts_with("1 "), "size text: {size_of_a:?}");
        assert_eq!(sizes, (Some(1), Some(0)), "the shell reports 0 for folders");
    }

    #[test]
    fn file_time_matches_fs() {
        let _c = ComInit::sta();
        let dir = std::env::temp_dir().join(format!("rexplorer-time-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.txt");
        std::fs::write(&file, b"x").unwrap();
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(40 * 86_400);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(old).unwrap();
        let (f, items) = list(dir.to_str().unwrap()).unwrap();
        let date = f.columns().into_iter().find(|c| c.kind == SHCOLSTATE_TYPE_DATE).expect("a date column");
        let key = f.column_key(date.index).expect("its property");
        let ft = items[0].property_time(&key).expect("a date");
        let unix = ((ft.dwHighDateTime as u64) << 32 | ft.dwLowDateTime as u64) / 10_000_000 - 11_644_473_600;
        let fs = std::fs::metadata(&file).unwrap().modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(unix.abs_diff(fs) <= 2, "shell {unix} vs fs {fs}");
    }

    #[test]
    fn virtual_folders_open_and_enumerate() {
        let _c = ComInit::sta();
        for name in ["shell:MyComputerFolder", "shell:RecycleBinFolder"] {
            let (f, items) = list(name).unwrap();
            assert!(!f.columns().is_empty(), "{name} has columns");
            let _ = items.len();
        }
    }

    #[test]
    fn this_pc_lists_drives_and_no_hidden_by_default_folders() {
        let _c = ComInit::sta();
        let (_, items) = list("shell:MyComputerFolder").unwrap();
        let names: Vec<String> = items.iter().map(|i| i.display_name()).collect();
        assert!(items.iter().any(|i| i.parsing_name() == r"C:\"), "{names:?}");
        // The folders Windows 11 marks HiddenByDefault stay out; where the keys are absent there is nothing to check.
        let all = namespace_keys(HKEY_LOCAL_MACHINE, w!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\MyComputer\NameSpace"));
        for (guid, _) in all.iter().filter(|k| k.1) {
            assert!(items.iter().all(|i| !i.parsing_name().eq_ignore_ascii_case(&format!("::{guid}"))), "{guid} is hidden by default: {names:?}");
        }
        assert!(items.iter().all(|i| i.is_folder()), "{names:?}");
    }

    #[test]
    fn hidden_by_default_keys_are_skipped() {
        use windows::Win32::System::Registry::{REG_DWORD, REG_OPTION_VOLATILE, RegCreateKeyExW, RegDeleteKeyW, RegSetValueExW};
        // Not below Software\rexplorer-test: a volatile key there would refuse the keys the install checks make.
        let base = format!(r"Software\rexplorer-hidden-keys-{}", std::process::id());
        let make = |name: &str, hidden: Option<u32>| unsafe {
            let mut k = HKEY::default();
            let sub = HSTRING::from(format!(r"{base}\{name}"));
            RegCreateKeyExW(HKEY_CURRENT_USER, &sub, None, PCWSTR::null(), REG_OPTION_VOLATILE, KEY_READ | windows::Win32::System::Registry::KEY_WRITE, None, &mut k, None).ok().unwrap();
            if let Some(v) = hidden {
                RegSetValueExW(k, w!("HiddenByDefault"), None, REG_DWORD, Some(&v.to_le_bytes())).ok().unwrap();
            }
            let _ = RegCloseKey(k);
        };
        make("{A}", Some(1));
        make("{B}", Some(0));
        make("{C}", None);
        make("NotAGuid", None);
        let wbase = HSTRING::from(base.as_str());
        let mut seen = visible_namespace_keys(HKEY_CURRENT_USER, PCWSTR(wbase.as_ptr()));
        seen.sort();
        for sub in ["{A}", "{B}", "{C}", "NotAGuid", ""] {
            let _ = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(format!(r"{base}\{sub}").trim_end_matches('\\'))) };
        }
        assert_eq!(seen, ["{B}", "{C}"]);
    }

    #[test]
    fn this_pc_details_show_total_and_free_space_of_c_by_default() {
        use windows::Win32::Foundation::PROPERTYKEY;
        use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        use windows::core::GUID;
        let _c = ComInit::sta();
        let (pc, items) = list("shell:MyComputerFolder").unwrap();
        let c = items.iter().find(|i| i.parsing_name() == r"C:\").expect("C: listed");
        let fmtid = GUID::from_u128(0x9B174B35_40FF_11D2_A27E_00C04FC30871);
        let shown = pc.columns();
        // System.Capacity is pid 3, System.FreeSpace pid 2.
        let of = |pid| shown.iter().find(|col| pc.column_key(col.index).is_some_and(|k: PROPERTYKEY| k.fmtid == fmtid && k.pid == pid)).expect("on by default");
        let gb = |text: String| {
            let digits: String = text.chars().take_while(|ch| ch.is_ascii_digit() || *ch == '.' || *ch == ',').collect();
            let n: f64 = digits.replace(',', ".").parse().expect(&text);
            n * match text.trim_start_matches(|ch: char| ch.is_ascii_digit() || ch == '.' || ch == ',').trim() { "TB" => 1024.0, "GB" => 1.0, "MB" => 1.0 / 1024.0, u => panic!("{u}") }
        };
        let (total, free) = (gb(c.detail(of(3).index)), gb(c.detail(of(2).index)));
        let (mut t, mut f) = (0u64, 0u64);
        unsafe { GetDiskFreeSpaceExW(w!(r"C:\"), None, Some(&mut t), Some(&mut f)).unwrap() };
        let g = |b: u64| b as f64 / (1u64 << 30) as f64;
        assert!((total - g(t)).abs() < 1.0 && (free - g(f)).abs() < 1.0, "shell {total}/{free} GB, system {}/{}", g(t), g(f));
    }

    #[test]
    fn child_folder_opens_and_parent_returns() {
        let _c = ComInit::sta();
        let (pc, items) = list("shell:MyComputerFolder").unwrap();
        let c = items.iter().find(|i| i.parsing_name() == r"C:\").expect("C: drive listed");
        assert!(c.is_folder());
        let drive = pc.child(c).unwrap();
        assert_eq!(drive.parsing_name, r"C:\");
        assert!(!drive.enumerate().unwrap().is_empty());
        assert_eq!(drive.parent().unwrap().parsing_name, pc.parsing_name);
        // Root of the namespace: This PC's parent is the desktop, whose parent is None.
        assert!(pc.parent().unwrap().parent().is_none());
    }

    /// Read only: the shell's desktop root shows what is in the user's and in the public Desktop folder.
    #[test]
    fn desktop_root_merges_user_and_public_desktops() {
        use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_PublicDesktop};
        let _c = ComInit::sta();
        let shown: Vec<String> = ShellFolder::desktop().unwrap().enumerate().unwrap().iter().map(|i| i.parsing_name().to_lowercase()).collect();
        for id in [&FOLDERID_Desktop, &FOLDERID_PublicDesktop] {
            let dir = crate::install::known_folder(id).unwrap();
            for e in std::fs::read_dir(&dir).unwrap().flatten() {
                let attrs = std::os::windows::fs::MetadataExt::file_attributes(&e.metadata().unwrap());
                if attrs & (2 | 4) == 0 {
                    let p = e.path().display().to_string().to_lowercase();
                    assert!(shown.contains(&p), "{p} missing from the desktop root: {shown:?}");
                }
            }
        }
    }
}
