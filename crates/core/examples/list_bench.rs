//! What listing a folder costs through the shell and below it (FindFirstFileExW, GetFileInformationByHandleEx,
//! NtQueryDirectoryFile), whether the ways agree, and what the shell charges for what only it knows.
//! Usage: cargo run --release -p rexplorer-core --example list_bench -- <mode>
//!   make <dir> <count>    fills the new folder <dir> with <count> small files
//!   odd <dir>             fills the new folder <dir> with hidden, renamed, sparse and other special items
//!   bench <rounds> <dir>  times every way, `rounds` measured rounds after a dropped one, in rotating order
//!   diff <dir>            compares the ways name by name; exits 1 when the direct ones disagree
//! Runs on a multi-threaded apartment, like the app's loader (`nav::load`).
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::path::Path;
use std::time::Instant;

use rexplorer_core::com::{ComInit, Pidl};
use rexplorer_core::folder::{ShellFolder, stable_sort_by};
use rexplorer_core::item::{ShellItem, shows};
use windows::Win32::Foundation::{CloseHandle, ERROR_NO_MORE_FILES, HANDLE, HWND, NTSTATUS, PROPERTYKEY, STATUS_NO_MORE_FILES};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_SYSTEM, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAGS_AND_ATTRIBUTES, FILE_FULL_DIR_INFO, FILE_LIST_DIRECTORY, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    FIND_FIRST_EX_LARGE_FETCH, FileFullDirectoryInfo, FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW,
    GetFileInformationByHandleEx, OPEN_EXISTING, SetFileAttributesW, WIN32_FIND_DATAW,
};
use windows::Win32::System::IO::{DeviceIoControl, IO_STATUS_BLOCK, PIO_APC_ROUTINE};
use windows::Win32::System::Ioctl::FSCTL_SET_SPARSE;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{IEnumIDList, SHCONTF_FOLDERS, SHCONTF_INCLUDEHIDDEN, SHCONTF_INCLUDESUPERHIDDEN, SHCONTF_NONFOLDERS, StrCmpLogicalW};
use windows::core::{GUID, HSTRING, Result};

// Declared here: the windows crate has it behind a Wdk feature nothing else needs.
windows_core::link!("ntdll.dll" "system" fn NtQueryDirectoryFile(file: HANDLE, event: HANDLE, apc: PIO_APC_ROUTINE, context: *const c_void, status: *mut IO_STATUS_BLOCK, info: *mut c_void, length: u32, class: i32, single: bool, name: *const c_void, restart: bool) -> NTSTATUS);
const FILE_FULL_DIRECTORY_INFORMATION: i32 = 2;

/// One call's buffer for the two handle ways.
const BUFFER: usize = 64 * 1024;
const VISIBLE: usize = 50;

const fn storage_key(pid: u32) -> PROPERTYKEY {
    PROPERTYKEY { fmtid: GUID::from_u128(0xB725F130_47EF_101A_A5F1_02608C9EEBAC), pid }
}
const TYPE_TEXT: PROPERTYKEY = storage_key(4);
const DATE_MODIFIED: PROPERTYKEY = storage_key(14);

/// What every way hands back for one item.
struct Row {
    name: String,
    size: u64,
    /// Last write, FILETIME ticks (100 ns).
    modified: u64,
    attributes: u32,
}

struct Listed {
    rows: Vec<Row>,
    first_ms: f64,
    full_ms: f64,
}

/// Rows as they arrive, and when the first one did.
struct Sink {
    start: Instant,
    rows: Vec<Row>,
    first_ms: f64,
}

impl Sink {
    fn new() -> Sink {
        Sink { start: Instant::now(), rows: Vec::new(), first_ms: 0.0 }
    }

    fn push(&mut self, name: &[u16], size: u64, modified: u64, attributes: u32) {
        // "." and ".."
        if matches!(name, [46] | [46, 46]) {
            return;
        }
        self.add(Row { name: String::from_utf16_lossy(name), size, modified, attributes });
    }

    fn add(&mut self, row: Row) {
        self.rows.push(row);
        if self.rows.len() == 1 {
            self.first_ms = ms(self.start);
        }
    }

    fn done(self) -> Listed {
        Listed { full_ms: ms(self.start), rows: self.rows, first_ms: self.first_ms }
    }
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// `ShellFolder::enumerate`'s loop (same flags, same batch), handing items over as they come: that one returns only
/// the whole list.
fn enumerate(folder: &ShellFolder, mut each: impl FnMut(ShellItem)) -> Result<()> {
    let flags = (SHCONTF_FOLDERS.0 | SHCONTF_NONFOLDERS.0 | SHCONTF_INCLUDEHIDDEN.0 | SHCONTF_INCLUDESUPERHIDDEN.0) as u32;
    let mut e: Option<IEnumIDList> = None;
    unsafe { folder.folder.EnumObjects(HWND::default(), flags, &mut e).ok()? };
    let Some(e) = e else { return Ok(()) };
    let mut batch: [*mut ITEMIDLIST; 256] = [std::ptr::null_mut(); 256];
    loop {
        let mut fetched = 0u32;
        if unsafe { e.Next(&mut batch, Some(&mut fetched)) }.is_err() || fetched == 0 {
            return Ok(());
        }
        for &p in &batch[..fetched as usize] {
            each(ShellItem { parent: folder.folder.clone(), pidl: unsafe { Pidl::from_raw(p) } });
        }
    }
}

fn row_of(i: &ShellItem) -> Row {
    let modified = i.property_time(&DATE_MODIFIED).map_or(0, |t| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64);
    Row { name: i.file_name(), size: i.size().unwrap_or(0), modified, attributes: i.file_attributes().unwrap_or(0) }
}

/// Way a: the shell, asked for the fields of every row (the app asks for the visible ones only).
fn shell_rows(dir: &str) -> Result<Listed> {
    let mut sink = Sink::new();
    let folder = ShellFolder::parse(dir)?;
    enumerate(&folder, |i| sink.add(row_of(&i)))?;
    Ok(sink.done())
}

/// What the app does today before a list shows: the item IDs alone. Returns first and full times, folder and items.
fn shell_ids(dir: &str) -> Result<(f64, f64, ShellFolder, Vec<ShellItem>)> {
    let t = Instant::now();
    let folder = ShellFolder::parse(dir)?;
    let (mut items, mut first) = (Vec::new(), 0.0);
    enumerate(&folder, |i| {
        items.push(i);
        if items.len() == 1 {
            first = ms(t);
        }
    })?;
    Ok((first, ms(t), folder, items))
}

/// Way b.
fn find_first(dir: &str) -> Result<Listed> {
    let mut sink = Sink::new();
    let mut fd = WIN32_FIND_DATAW::default();
    let pattern = HSTRING::from(Path::new(dir).join("*").as_os_str());
    unsafe {
        let h = FindFirstFileExW(&pattern, FindExInfoBasic, &mut fd as *mut _ as *mut _, FindExSearchNameMatch, None, FIND_FIRST_EX_LARGE_FETCH)?;
        loop {
            let len = fd.cFileName.iter().position(|&c| c == 0).unwrap_or(fd.cFileName.len());
            let t = fd.ftLastWriteTime;
            sink.push(
                &fd.cFileName[..len],
                ((fd.nFileSizeHigh as u64) << 32) | fd.nFileSizeLow as u64,
                ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64,
                fd.dwFileAttributes,
            );
            if let Err(e) = FindNextFileW(h, &mut fd) {
                let _ = FindClose(h);
                return if e.code() == ERROR_NO_MORE_FILES.to_hresult() { Ok(sink.done()) } else { Err(e) };
            }
        }
    }
}

/// Ways c and d: `fill` puts the next records (FILE_FULL_DIR_INFO, the same layout in both APIs) in the buffer and
/// answers false when there are none left.
fn by_handle(dir: &str, buffer: usize, mut fill: impl FnMut(HANDLE, &mut [u64]) -> Result<bool>) -> Result<Listed> {
    let mut sink = Sink::new();
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    let h = unsafe { CreateFileW(&HSTRING::from(dir), FILE_LIST_DIRECTORY.0, share, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None)? };
    // u64: the records are 8-byte aligned.
    let mut buf = vec![0u64; buffer / 8];
    let ended = loop {
        match fill(h, &mut buf) {
            Ok(true) => {}
            Ok(false) => break Ok(()),
            Err(e) => break Err(e),
        }
        let mut at = buf.as_ptr() as *const u8;
        loop {
            unsafe {
                let r = at as *const FILE_FULL_DIR_INFO;
                let name = std::slice::from_raw_parts(&raw const (*r).FileName as *const u16, (*r).FileNameLength as usize / 2);
                sink.push(name, (*r).EndOfFile as u64, (*r).LastWriteTime as u64, (*r).FileAttributes);
                if (*r).NextEntryOffset == 0 {
                    break;
                }
                at = at.add((*r).NextEntryOffset as usize);
            }
        }
    };
    let _ = unsafe { CloseHandle(h) };
    ended.map(|()| sink.done())
}

/// Way c.
fn by_handle_ex(dir: &str, buffer: usize) -> Result<Listed> {
    by_handle(dir, buffer, |h, buf| match unsafe { GetFileInformationByHandleEx(h, FileFullDirectoryInfo, buf.as_mut_ptr().cast(), size_of_val(buf) as u32) } {
        Ok(()) => Ok(true),
        Err(e) if e.code() == ERROR_NO_MORE_FILES.to_hresult() => Ok(false),
        Err(e) => Err(e),
    })
}

/// Way d.
fn nt_query(dir: &str, buffer: usize) -> Result<Listed> {
    by_handle(dir, buffer, |h, buf| {
        let mut io = IO_STATUS_BLOCK::default();
        let s = unsafe {
            NtQueryDirectoryFile(h, HANDLE::default(), None, std::ptr::null(), &mut io, buf.as_mut_ptr().cast(), size_of_val(buf) as u32, FILE_FULL_DIRECTORY_INFORMATION, false, std::ptr::null(), false)
        };
        if s == STATUS_NO_MORE_FILES { Ok(false) } else { s.ok().map(|()| true) }
    })
}

type Way = (&'static str, fn(&str) -> Result<Listed>);
/// The app's own work today; timed apart, for it hands back item IDs and no fields.
const IDS: &str = "shell, item IDs only (the app)";
const WAYS: [Way; 6] = [
    ("a shell, every field", shell_rows),
    ("b FindFirstFileExW", find_first),
    ("c GetFileInformationByHandleEx", |d| by_handle_ex(d, BUFFER)),
    ("d NtQueryDirectoryFile", |d| nt_query(d, BUFFER)),
    // Whether BUFFER holds the handle ways back.
    ("c, 1 MB buffer", |d| by_handle_ex(d, 1 << 20)),
    ("d, 1 MB buffer", |d| nt_query(d, 1 << 20)),
];

/// Samples by what they measure.
#[derive(Default)]
struct Samples(BTreeMap<String, Vec<f64>>);

impl Samples {
    fn add(&mut self, what: &str, v: f64) {
        self.0.entry(what.to_string()).or_default().push(v);
    }

    /// "median (min-max)".
    fn show(&self, what: &str) -> String {
        let mut s = self.0[what].clone();
        s.sort_by(f64::total_cmp);
        format!("{:.2} ({:.2}-{:.2})", s[s.len() / 2], s[0], s[s.len() - 1])
    }
}

/// The rows the app shows by default, folders first, then by name as Explorer orders them: what a direct lister
/// would do before its list shows.
fn direct_sort(rows: &[Row]) -> Vec<&Row> {
    let hidden = |r: &Row| r.attributes & FILE_ATTRIBUTE_HIDDEN.0 != 0;
    let mut keyed: Vec<(bool, HSTRING, &Row)> =
        rows.iter().filter(|r| shows(hidden(r), false, false, false)).map(|r| (r.attributes & FILE_ATTRIBUTE_DIRECTORY.0 == 0, HSTRING::from(&r.name), r)).collect();
    stable_sort_by(&mut keyed, |a, b| a.0.cmp(&b.0).then_with(|| unsafe { StrCmpLogicalW(&a.1, &b.1) }.cmp(&0)));
    keyed.into_iter().map(|k| k.2).collect()
}

fn bench(rounds: usize, dir: &str) -> Result<()> {
    let mut s = Samples::default();
    let mut counts = BTreeMap::new();
    for round in 0..=rounds {
        let mut took = Vec::new();
        for turn in 0..=WAYS.len() {
            let i = (round + turn) % (WAYS.len() + 1);
            let Some((name, way)) = WAYS.get(i) else {
                let (first, full, folder, mut items) = shell_ids(dir)?;
                counts.insert(IDS, items.len());
                let t = Instant::now();
                items.retain(|i| i.is_shown(false, false));
                let filter = ms(t);
                let t = Instant::now();
                stable_sort_by(&mut items, |a, b| folder.compare(0, a, b));
                let sort = ms(t);
                took.extend([(format!("{IDS} first"), first), (format!("{IDS} full"), full)]);
                took.extend([("shell filter".into(), filter), ("shell sort".into(), sort), ("shell ready".into(), full + filter + sort)]);
                continue;
            };
            let l = way(dir)?;
            counts.insert(name, l.rows.len());
            took.extend([(format!("{name} first"), l.first_ms), (format!("{name} full"), l.full_ms)]);
            // Way b only: the direct ways hand back the same rows.
            if i == 1 {
                let t = Instant::now();
                std::hint::black_box(direct_sort(&l.rows));
                let sort = ms(t);
                took.extend([("direct filter and sort".into(), sort), ("direct ready".into(), l.full_ms + sort)]);
            }
        }
        if round > 0 {
            took.iter().for_each(|(what, v)| s.add(what, *v));
        }
    }
    assert_eq!(counts[IDS], ShellFolder::parse(dir)?.enumerate()?.len(), "this loop lists what ShellFolder::enumerate lists");
    println!("{dir}: ms, median (min-max) of {rounds} rounds\n\n| way | first row | full list | rows |\n|---|---|---|---|");
    for name in [IDS].into_iter().chain(WAYS.map(|w| w.0)) {
        println!("| {name} | {} | {} | {} |", s.show(&format!("{name} first")), s.show(&format!("{name} full")), counts[name]);
    }
    println!("\n| until a filtered, sorted list | ms |\n|---|---|");
    for what in ["shell filter", "shell sort", "shell ready", "direct filter and sort", "direct ready"] {
        println!("| {what} | {} |", s.show(what));
    }
    visible(rounds, dir)
}

/// What the shell charges for VISIBLE rows a direct lister knows by name only. Another stretch of the folder each
/// round, so that no row is asked about twice; the first is reported apart (nothing cached in this process).
fn visible(rounds: usize, dir: &str) -> Result<()> {
    let folder = ShellFolder::parse(dir)?;
    let rows = find_first(dir)?.rows;
    let sorted = direct_sort(&rows);
    let steps = ["item ID from the name (direct only)", "icon index and overlay", "type name", "display name"];
    let (mut s, mut cold) = (Samples::default(), Vec::new());
    let n = VISIBLE.min(sorted.len());
    for round in 0..=rounds {
        let at = (sorted.len() - n) * round / rounds;
        let mut took = Vec::new();
        let t = Instant::now();
        let mut items = Vec::new();
        for r in &sorted[at..at + n] {
            let mut child = std::ptr::null_mut();
            unsafe { folder.folder.ParseDisplayName(HWND::default(), None, &HSTRING::from(&r.name), None, &mut child, std::ptr::null_mut())? };
            items.push(ShellItem { parent: folder.folder.clone(), pidl: unsafe { Pidl::from_raw(child) } });
        }
        took.push(ms(t));
        let mut time = |ask: &dyn Fn(&ShellItem)| {
            let t = Instant::now();
            items.iter().for_each(ask);
            took.push(ms(t));
        };
        time(&|i| _ = std::hint::black_box(i.icon_index(&folder.pidl)));
        time(&|i| _ = std::hint::black_box(i.property_text(&TYPE_TEXT)));
        time(&|i| _ = std::hint::black_box(i.in_folder_name()));
        if round == 0 {
            cold = took;
        } else {
            steps.iter().zip(took).for_each(|(w, v)| s.add(w, v));
        }
    }
    println!("\n| shell, {n} rows | first page ms | later pages ms |\n|---|---|---|");
    for (w, c) in steps.iter().zip(cold) {
        println!("| {w} | {c:.2} | {} |", s.show(w));
    }
    println!();
    Ok(())
}

/// Prints every kind of difference with its first examples; the number of kinds.
fn compare(a: &(&str, Vec<Row>), b: &(&str, Vec<Row>)) -> usize {
    fn map(rows: &[Row]) -> BTreeMap<&str, &Row> {
        rows.iter().map(|r| (r.name.as_str(), r)).collect()
    }
    let (x, y) = (map(&a.1), map(&b.1));
    let mut found: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    if x.len() != a.1.len() || y.len() != b.1.len() {
        found.entry("a name listed twice").or_default().push(format!("{} names in {} rows, {} in {}", x.len(), a.1.len(), y.len(), b.1.len()));
    }
    for n in x.keys().filter(|n| !y.contains_key(*n)) {
        found.entry("only in the first").or_default().push(n.to_string());
    }
    for n in y.keys().filter(|n| !x.contains_key(*n)) {
        found.entry("only in the second").or_default().push(n.to_string());
    }
    for (n, p, q) in x.iter().filter_map(|(n, p)| y.get(n).map(|q| (n, p, q))) {
        if p.size != q.size {
            found.entry("size").or_default().push(format!("{n}: {} / {}", p.size, q.size));
        }
        if p.attributes != q.attributes {
            found.entry("attributes").or_default().push(format!("{n}: {:#x} / {:#x}", p.attributes, q.attributes));
        }
        let off = p.modified as i64 - q.modified as i64;
        if off != 0 {
            let kind = if p.modified == q.modified - q.modified % 10_000_000 { "last write, the first cut to the whole second" } else { "last write, otherwise" };
            found.entry(kind).or_default().push(format!("{n}: {off} ticks"));
        }
    }
    println!("{} / {}: {} / {} rows, {} differences", a.0, b.0, a.1.len(), b.1.len(), found.values().map(Vec::len).sum::<usize>());
    for (kind, l) in &found {
        println!("  {kind}: {}: {}", l.len(), l[..l.len().min(12)].join("; "));
    }
    found.len()
}

/// Exits 1 when b, c and d disagree among themselves, or a lists other names.
fn diff(dir: &str) -> Result<()> {
    println!("{dir}");
    let mut all = Vec::new();
    for (name, way) in &WAYS[..4] {
        all.push((*name, way(dir)?.rows));
    }
    let direct = compare(&all[1], &all[2]) + compare(&all[1], &all[3]);
    compare(&all[0], &all[1]);
    let names = |rows: &[Row]| {
        let mut n: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
        n.sort();
        n
    };
    let same_names = names(&all[0].1) == names(&all[1].1);

    let has = |bits: u32| all[1].1.iter().filter(|r| r.attributes & bits == bits).count();
    println!("  hidden: {}, of them system too: {}", has(FILE_ATTRIBUTE_HIDDEN.0), has(FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0));
    let (_, _, folder, mut items) = shell_ids(dir)?;
    let renamed: Vec<String> = items.iter().map(|i| (i.file_name(), i.in_folder_name())).filter(|(f, d)| f != d).map(|(f, d)| format!("{f} -> {d}")).collect();
    println!("  shown under another name: {}: {}", renamed.len(), renamed[..renamed.len().min(12)].join("; "));
    items.retain(|i| i.is_shown(false, false));
    stable_sort_by(&mut items, |a, b| folder.compare(0, a, b));
    let shell: Vec<String> = items.iter().map(|i| i.file_name()).collect();
    let ours: Vec<&str> = direct_sort(&all[1].1).iter().map(|r| r.name.as_str()).collect();
    let moved: Vec<String> = shell.iter().zip(&ours).filter(|(a, b)| a != *b).map(|(a, b)| format!("{a} / {b}")).collect();
    println!("  shown rows, shell / direct: {} / {}; at another place when sorted by name: {}: {}\n", shell.len(), ours.len(), moved.len(), moved[..moved.len().min(12)].join("; "));
    if direct != 0 || !same_names {
        std::process::exit(1);
    }
    Ok(())
}

/// `dir` must not exist: nothing is ever written into a folder that was there.
fn make(dir: &Path, count: usize) -> std::io::Result<()> {
    std::fs::create_dir(dir)?;
    let ext = ["txt", "jpg", "pdf", "rs", "docx", "log", "zip", "mp3"];
    (0..count).try_for_each(|i| std::fs::write(dir.join(format!("file {i:06}.{}", ext[i % ext.len()])), &b"0123456789abcdef"[..i % 17]))
}

fn odd(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir(dir)?;
    let names = [
        "plain.txt", "hidden.txt", "system.txt", "hidden system.txt", "read only.txt", "shortcut.lnk", "archive.zip", "renamed.txt", ".dotfile", "no extension",
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd}.txt", "\u{1f600}.txt", "file 2.txt", "file 10.txt",
    ];
    for name in names {
        std::fs::write(dir.join(name), name)?;
    }
    std::fs::write(dir.join(format!("{}.txt", "long".repeat(60))), "x")?;
    std::fs::create_dir(dir.join("folder"))?;
    std::fs::create_dir(dir.join("renamed folder"))?;
    std::fs::write(dir.join("renamed folder/desktop.ini"), "[.ShellClassInfo]\r\nLocalizedResourceName=Shown folder\r\n")?;
    std::fs::write(dir.join("desktop.ini"), "[LocalizedFileNames]\r\nrenamed.txt=Shown file\r\n")?;
    // Over 4 GB, for the high half of the size; sparse, so that it takes no space.
    let big = std::fs::File::create(dir.join("over 4 GB.bin"))?;
    let handle = HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(&big));
    unsafe { DeviceIoControl(handle, FSCTL_SET_SPARSE, None, 0, None, 0, None, None) }?;
    big.set_len(5 << 30)?;
    let mark = |name: &str, a: FILE_FLAGS_AND_ATTRIBUTES| unsafe { SetFileAttributesW(&HSTRING::from(dir.join(name).as_os_str()), a) };
    let (h, s, r) = (FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM, FILE_ATTRIBUTE_READONLY);
    // A folder's desktop.ini counts only when the folder is read-only or system.
    for (name, a) in [("hidden.txt", h), ("system.txt", s), ("hidden system.txt", h | s), ("desktop.ini", h | s), ("read only.txt", r), ("renamed folder", r), ("", s)] {
        mark(name, a)?;
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let _c = ComInit::mta();
    match args[..] {
        ["make", dir, n] => make(Path::new(dir), n.parse().expect("a count")).expect("make"),
        ["odd", dir] => odd(Path::new(dir)).expect("odd"),
        ["bench", n, dir] => bench(n.parse().ok().filter(|&n| n > 0).expect("a number of rounds"), dir).expect("bench"),
        ["diff", dir] => diff(dir).expect("diff"),
        _ => panic!("usage: list_bench make <dir> <count> | odd <dir> | bench <rounds> <dir> | diff <dir>"),
    }
}
