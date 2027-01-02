//! The details pane's rows for what is kept inside the file (title, subject, tags, authors, comments, rating), and
//! their in-place edit. A part of `preview_pane`, which owns the window: workers read and write, the pane shows.
use super::*;
use rexplorer_core::i18n::trf;
use rexplorer_core::props::{self, Field, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::Accessibility::ROLE_SYSTEM_PUSHBUTTON;
use windows::Win32::UI::Controls::{EM_SETLIMITTEXT, EM_SETSEL};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus, VIRTUAL_KEY, VK_DOWN, VK_END, VK_ESCAPE, VK_F2, VK_HOME, VK_RETURN, VK_UP};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};

/// Posted to the pane by a worker that read a file's properties, or wrote one and read them again.
pub(super) const PV_PROPS: u32 = WM_APP + 0x53;
pub(super) static PROPS: crate::mailbox::Mailbox<Loaded> = crate::mailbox::Mailbox::new();
/// Posted by the in-place edit (lparam) when it is done: wparam 1 writes its text, 0 drops it.
const PV_END_EDIT: u32 = WM_APP + 0x54;
/// Answers the middle of value `wparam` (0-based) as MAKELPARAM(x, y) in client coordinates, -1 past the last.
const PV_VALUE_AT: u32 = WM_APP + 0x55;

pub(super) struct Loaded {
    path: PathBuf,
    values: Vec<Value>,
    /// The answer to a write.
    wrote: bool,
}

struct Edit {
    hwnd: HWND,
    field: Field,
    /// The file it was opened for: what Enter writes, whatever is selected by then.
    path: PathBuf,
}

#[derive(Default)]
pub(super) struct Props {
    pub(super) values: Vec<Value>,
    /// Where the keyboard is.
    focus: Option<Field>,
    edit: Option<Edit>,
    /// Being written; shown in place of what the file holds until the worker answers.
    writing: Option<(Field, String)>,
}

impl Props {
    fn editable(&self) -> Vec<Field> {
        self.values.iter().filter(|v| v.editable).map(|v| v.field).collect()
    }

    /// The field the keyboard is on; the first when it is on none that can be edited.
    fn focused(&self) -> Option<Field> {
        let all = self.editable();
        self.focus.filter(|f| all.contains(f)).or_else(|| all.first().copied())
    }

    fn text<'a>(&'a self, v: &'a Value) -> &'a str {
        self.writing.as_ref().filter(|w| w.0 == v.field).map_or(&v.text, |w| &w.1)
    }

    /// "Title: Holidays" for a screen reader.
    pub(super) fn spoken(&self) -> impl Iterator<Item = String> + '_ {
        self.values.iter().map(|v| {
            let text = match (v.field, self.text(v)) {
                (Field::Rating, n) => trf("preview.stars", &[("n", &if n.is_empty() { "0" } else { n })]),
                (_, "") => tr("preview.add_text").to_string(),
                (_, t) => one_line(t),
            };
            format!("{}: {text}", label(v.field))
        })
    }
}

pub(super) fn label(field: Field) -> &'static str {
    match field {
        Field::Title => tr("preview.title"),
        Field::Subject => tr("preview.subject"),
        Field::Tags => tr("preview.tags"),
        Field::Authors => tr("preview.authors"),
        Field::Comments => tr("preview.comments"),
        Field::Rating => tr("preview.rating"),
    }
}

/// The most characters of a value that are drawn and spoken; the edit has them all.
const SHOWN: usize = 1000;

/// A value as the pane draws it and a screen reader says it: on one line (comments can hold line breaks), cut at `SHOWN`,
/// and without the marks that reorder text, with which a file could make its title read as another.
fn one_line(s: &str) -> String {
    let text: String = s.chars().take(SHOWN).filter(|c| !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')).collect();
    let line = text.split(char::is_control).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ");
    if s.chars().nth(SHOWN).is_some() { line + "\u{2026}" } else { line }
}

/// Whether the pane has something to operate: it is a stop for F6 and Tab then.
pub fn has_editable(hwnd: HWND) -> bool {
    unsafe { state(hwnd).as_ref() }.is_some_and(|s| s.props.values.iter().any(|v| v.editable))
}

/// Reads the file at `path` for the pane: with `dims` an image's dimensions, then the properties. One worker, one after
/// the other. Not at background priority: a program that opens the file to write it waits until it is read.
pub(super) fn load(hwnd: HWND, path: PathBuf, dims: bool) {
    use std::os::windows::fs::MetadataExt;
    let notify = hwnd.0 as isize;
    std::thread::spawn(move || {
        // A real file (not one inside a .zip), and here (not only in the cloud).
        let here = std::fs::metadata(&path).is_ok_and(|m| m.is_file() && dims_allowed(m.file_attributes()));
        let _com = ComInit::sta();
        if let Some(text) = dims.then(|| image_dimensions(&path)).flatten() {
            let _ = DIMS.post(notify, PV_DIMS, (path.clone(), text));
        }
        let values = if here { props::read(&path) } else { Vec::new() };
        let _ = PROPS.post(notify, PV_PROPS, Loaded { path, values, wrote: false });
    });
}

/// When the write under way began (GetTickCount64), 0 for none.
static WRITING_SINCE: AtomicU64 = AtomicU64::new(0);

/// A value is being written into a file. The shell replaces the file for it: a reload in that moment does not find it
/// and drops its selection. Only for 3 s, so that a write that hangs (a share gone) does not stop every reload.
pub(crate) fn writing() -> bool {
    let since = WRITING_SINCE.load(Ordering::SeqCst);
    since != 0 && unsafe { GetTickCount64() }.saturating_sub(since) < 3000
}

unsafe fn on_loaded(hwnd: HWND, s: *mut State) {
    let Some(l) = PROPS.take(hwnd) else { return };
    // Asked by the details pane, answered after the preview pane took its place on the same file.
    if (*s).details.is_none() {
        return;
    }
    let p = &mut (*s).props;
    // One read while a write is under way is out of date: the write's own answer brings the new values.
    if (*s).subject.as_ref().and_then(|sub| sub.path.as_ref()) != Some(&l.path) || (p.writing.is_some() && !l.wrote) {
        return;
    }
    p.writing = None;
    p.values = l.values;
    place(hwnd, s);
    announce(hwnd, s);
    let _ = InvalidateRect(Some(hwnd), None, false);
}

/// The pane shows another file, or something else: an open edit is dropped, its text is not written.
pub(super) unsafe fn clear(hwnd: HWND, s: *mut State) {
    end_edit(hwnd, s, false);
    (*s).props = Props::default();
}

unsafe fn value_rect(hwnd: HWND, s: *const State, i: usize) -> RECT {
    let parts = details_parts(hwnd, s);
    let top = parts.props + i as i32 * parts.row;
    RECT { left: parts.split, top, right: parts.right, bottom: top + parts.row }
}

/// The editable value at (x, y), and the star (1 to 5) there in a rating.
unsafe fn value_at(hwnd: HWND, s: *const State, x: i32, y: i32) -> Option<(Field, Option<i32>)> {
    let values = &(*s).props.values;
    let (v, r) = values.iter().enumerate().map(|(i, v)| (v, value_rect(hwnd, s, i))).find(|(_, r)| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y))?;
    let star = (x - r.left) / (r.bottom - r.top).max(1) + 1;
    v.editable.then_some((v.field, (v.field == Field::Rating && star <= 5).then_some(star)))
}

/// Mouse, keyboard and the messages of the edit; None for what the pane's own procedure handles.
pub(super) unsafe fn on_message(hwnd: HWND, s: *mut State, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    match msg {
        PV_PROPS => on_loaded(hwnd, s),
        PV_END_EDIT => {
            // One posted by an edit that is gone must not close the next.
            if (*s).props.edit.as_ref().is_some_and(|e| e.hwnd.0 as isize == lparam.0) {
                end_edit(hwnd, s, wparam.0 == 1);
            }
        }
        PV_VALUE_AT => {
            if wparam.0 >= (*s).props.values.len() {
                return Some(LRESULT(-1));
            }
            let r = value_rect(hwnd, s, wparam.0);
            return Some(LRESULT((((r.top + r.bottom) / 2) as isize) << 16 | ((r.left + r.right) / 2) as isize));
        }
        access::WM_ACC_INVOKE => {
            let values = &(*s).props.values;
            let first = spoken(&*s).len() - values.len();
            let field = wparam.0.checked_sub(first).and_then(|i| values.get(i)).map(|v| v.field)?;
            begin_edit(hwnd, s, field);
        }
        WM_LBUTTONDOWN => {
            let at = value_at(hwnd, s, lparam.0 as i16 as i32, (lparam.0 >> 16) as i16 as i32);
            if at.is_none() && (*s).props.edit.is_none() {
                return None;
            }
            // Takes the focus from an open edit, which drops it.
            let _ = SetFocus(Some(hwnd));
            let Some((field, star)) = at else { return Some(LRESULT(0)) };
            move_to(hwnd, s, field);
            match star {
                // A click on the star it has takes the rating off: the mouse's way to none.
                Some(n) => {
                    let had = (*s).props.values.iter().any(|v| v.field == field && v.text == n.to_string());
                    commit(hwnd, s, field, &if had { String::new() } else { n.to_string() });
                }
                None if field == Field::Rating => {}
                None => begin_edit(hwnd, s, field),
            }
        }
        WM_SETCURSOR if (lparam.0 & 0xFFFF) as u32 == HTCLIENT && wparam.0 == hwnd.0 as usize => {
            let mut p = windows::Win32::Foundation::POINT::default();
            let _ = GetCursorPos(&mut p);
            let _ = ScreenToClient(hwnd, &mut p);
            let (field, _) = value_at(hwnd, s, p.x, p.y)?;
            SetCursor(LoadCursorW(None, if field == Field::Rating { IDC_HAND } else { IDC_IBEAM }).ok());
            return Some(LRESULT(1));
        }
        WM_SETFOCUS | WM_KILLFOCUS => {
            if let (WM_SETFOCUS, Some(f)) = (msg, (*s).props.focused()) {
                move_to(hwnd, s, f);
            }
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        WM_KEYDOWN => {
            let key = VIRTUAL_KEY(wparam.0 as u16);
            let at = (*s).props.focused();
            match key {
                VK_ESCAPE => {
                    // The main window hands the focus on to the view.
                    if let Ok(parent) = GetParent(hwnd) {
                        let _ = SetFocus(Some(parent));
                    }
                }
                VK_RETURN | VK_F2 => begin_edit(hwnd, s, at?),
                VK_UP | VK_DOWN | VK_HOME | VK_END => {
                    let all = (*s).props.editable();
                    let i = all.iter().position(|f| Some(*f) == at)?;
                    let to = match key {
                        VK_UP => i.saturating_sub(1),
                        VK_DOWN => (i + 1).min(all.len() - 1),
                        VK_HOME => 0,
                        _ => all.len() - 1,
                    };
                    move_to(hwnd, s, all[to]);
                }
                _ => return None,
            }
        }
        WM_CHAR if (0x30..=0x35).contains(&wparam.0) && (*s).props.focused() == Some(Field::Rating) => {
            commit(hwnd, s, Field::Rating, &(wparam.0 - 0x30).to_string());
        }
        _ => return None,
    }
    Some(LRESULT(0))
}

unsafe fn move_to(hwnd: HWND, s: *mut State, field: Field) {
    (*s).props.focus = Some(field);
    let _ = InvalidateRect(Some(hwnd), None, false);
    if let Some(i) = focused_item(&*s) {
        access::event(EVENT_OBJECT_FOCUS, hwnd, Some(i));
    }
}

/// The focused value's place among the pane's items.
fn focused_item(s: &State) -> Option<usize> {
    let f = s.props.focused()?;
    let i = s.props.values.iter().position(|v| v.field == f)?;
    Some(spoken(s).len() - s.props.values.len() + i)
}

unsafe fn begin_edit(hwnd: HWND, s: *mut State, field: Field) {
    end_edit(hwnd, s, false);
    let Some(path) = (*s).subject.as_ref().and_then(|sub| sub.path.clone()) else { return };
    let p = &mut (*s).props;
    let Some(v) = p.values.iter().find(|v| v.field == field && v.editable) else { return };
    // One write at a time: a second would find the file open.
    if p.writing.is_some() {
        let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_OK);
        return;
    }
    let text = HSTRING::from(v.text.as_str());
    p.focus = Some(field);
    let kind = match field {
        Field::Rating => ES_NUMBER,
        // A single-line box would lose the line breaks a comment has.
        Field::Comments => ES_MULTILINE | ES_AUTOVSCROLL,
        _ => 0,
    };
    let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE((kind | ES_AUTOHSCROLL) as u32);
    let Ok(edit) = CreateWindowExW(crate::rtl::reading(), w!("EDIT"), &text, style, 0, 0, 0, 0, Some(hwnd), None, None, None) else { return };
    (*s).props.edit = Some(Edit { hwnd: edit, field, path });
    SendMessageW(edit, WM_SETFONT, Some(WPARAM((*s).ui_font.0 as usize)), Some(LPARAM(0)));
    if field == Field::Rating {
        SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(1)), None);
    }
    SendMessageW(edit, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
    let _ = access::set_name(edit, label(field));
    let _ = SetWindowSubclass(edit, Some(edit_subclass), 1, hwnd.0 as usize);
    crate::edit::attach(edit);
    place(hwnd, s);
    let _ = InvalidateRect(Some(hwnd), None, false);
    let _ = SetFocus(Some(edit));
}

/// Puts the open edit, if any, where its value is.
pub(super) unsafe fn place(hwnd: HWND, s: *mut State) {
    let Some((edit, field)) = (*s).props.edit.as_ref().map(|e| (e.hwnd, e.field)) else { return };
    // Its value can be gone for a moment (another program has the file): the edit stays where it is.
    let Some(i) = (*s).props.values.iter().position(|v| v.field == field) else { return };
    let r = value_rect(hwnd, s, i);
    let one = scale(hwnd, 1).max(1);
    let _ = MoveWindow(edit, r.left + one, r.top + one, r.right - r.left - 2 * one, r.bottom - r.top - 2 * one, true);
}

unsafe extern "system" fn edit_subclass(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, data: usize) -> LRESULT {
    let end = |write: bool| {
        let _ = PostMessageW(Some(HWND(data as *mut c_void)), PV_END_EDIT, WPARAM(write as usize), LPARAM(hwnd.0 as isize));
    };
    match msg {
        WM_KEYDOWN if wparam.0 == VK_RETURN.0 as usize || wparam.0 == VK_ESCAPE.0 as usize => end(wparam.0 == VK_RETURN.0 as usize),
        // No beep, and no line break, for Enter and Escape.
        WM_CHAR if matches!(wparam.0, 0x0A | 0x0D | 0x1B) => {}
        WM_KILLFOCUS => {
            end(false);
            return DefSubclassProc(hwnd, msg, wparam, lparam);
        }
        _ => return DefSubclassProc(hwnd, msg, wparam, lparam),
    }
    LRESULT(0)
}

/// Closes the open edit, if any; `write` puts its text into the file.
unsafe fn end_edit(hwnd: HWND, s: *mut State, write: bool) {
    let Some(e) = (*s).props.edit.take() else { return };
    let mut buf = vec![0u16; GetWindowTextLengthW(e.hwnd).max(0) as usize + 1];
    let n = GetWindowTextW(e.hwnd, &mut buf).max(0) as usize;
    let focused = GetFocus() == e.hwnd;
    let _ = DestroyWindow(e.hwnd);
    if focused {
        let _ = SetFocus(Some(hwnd));
    }
    let _ = InvalidateRect(Some(hwnd), None, false);
    if write {
        write_to(hwnd, s, e.path, e.field, &String::from_utf16_lossy(&buf[..n]));
    }
}

unsafe fn commit(hwnd: HWND, s: *mut State, field: Field, text: &str) {
    if let Some(path) = (*s).subject.as_ref().and_then(|sub| sub.path.clone()) {
        write_to(hwnd, s, path, field, text);
    }
}

/// Writes `text` into the file on a worker, which answers with what the file holds then. Text that is already there is
/// not written: some handlers copy the whole file for it.
unsafe fn write_to(hwnd: HWND, s: *mut State, path: PathBuf, field: Field, text: &str) {
    let text = match (field, text.trim()) {
        (Field::Rating, n) => Some(n.parse::<u32>().unwrap_or(0).min(5)).filter(|&n| n > 0).map(|n| n.to_string()).unwrap_or_default(),
        (_, t) => t.to_string(),
    };
    let p = &mut (*s).props;
    if p.writing.is_some() || p.values.iter().any(|v| v.field == field && v.text.trim() == text) {
        return;
    }
    p.writing = Some((field, text.clone()));
    WRITING_SINCE.store(GetTickCount64(), Ordering::SeqCst);
    let (pane, main) = (hwnd.0 as isize, GetAncestor(hwnd, GA_ROOT).0 as isize);
    // The process outlives its window until the file is written.
    let job = crate::source::job_started();
    std::thread::spawn(move || {
        let _job = job;
        let (result, values) = {
            let _com = ComInit::sta();
            let written = props::write(&path, field, &text);
            WRITING_SINCE.store(0, Ordering::SeqCst);
            (written, props::read(&path))
        };
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let _ = PROPS.post(pane, PV_PROPS, Loaded { path, values, wrote: true });
        if let Err(e) = result {
            let text = trf("err.prop_write", &[("field", &label(field)), ("name", &name), ("error", &e)]);
            // The window can be gone by now: the error still shows, with no owner.
            if let Err(text) = crate::source::WORKER_ERROR.post(main, crate::source::WM_WORKER_ERROR, text) {
                unsafe { crate::message(HWND::default(), &text) };
            }
        }
    });
}

/// Draws the rows on `dc`, whose font and background mode are set: labels as the pane's other rows, a placeholder for
/// an empty value, five stars for a rating, a frame around the value the keyboard is on or that is being edited.
pub(super) unsafe fn paint(hwnd: HWND, s: *const State, dc: HDC, line: impl Fn(i32, i32, i32, i32, u32, &str)) {
    let p = &(*s).props;
    let left = content_rect(hwnd).left;
    let framed = p.edit.as_ref().map(|e| e.field).or_else(|| (GetFocus() == hwnd).then(|| p.focused()).flatten());
    for (i, v) in p.values.iter().enumerate() {
        let r = value_rect(hwnd, s, i);
        let h = r.bottom - r.top;
        line(r.top, left, r.left, h, (*s).secondary, label(v.field));
        match (v.field, p.text(v)) {
            (Field::Rating, n) => {
                let n = n.parse::<i32>().unwrap_or(0);
                for k in 0..5 {
                    let (star, color) = if k < n { ("\u{2605}", (*s).text) } else { ("\u{2606}", (*s).secondary) };
                    line(r.top, r.left + k * h, r.left + (k + 1) * h, h, color, star);
                }
            }
            (_, "") => line(r.top, r.left, r.right, h, (*s).secondary, tr("preview.add_text")),
            (_, t) => line(r.top, r.left, r.right, h, (*s).text, &one_line(t)),
        }
        if framed == Some(v.field) {
            let brush = CreateSolidBrush(COLORREF((*s).text));
            FrameRect(dc, &r, brush);
            let _ = DeleteObject(brush.into());
        }
    }
}

/// What a screen reader gets of the rows, after the lines already in `t.items`.
pub(super) unsafe fn acc_items(hwnd: HWND, s: &State, t: &mut access::Tree) {
    for (i, (v, name)) in s.props.values.iter().zip(s.props.spoken()).enumerate() {
        let rect = value_rect(hwnd, s, i);
        t.items.push(if v.editable {
            access::Item { name, role: ROLE_SYSTEM_PUSHBUTTON, rect, action: tr("preview.action_edit"), ..Default::default() }
        } else {
            access::Item { name, role: ROLE_SYSTEM_STATICTEXT, state: STATE_SYSTEM_READONLY, rect, ..Default::default() }
        });
    }
    t.focusable = s.props.values.iter().any(|v| v.editable);
    t.focus = focused_item(s);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_shown_without_marks_that_reorder_it() {
        assert_eq!(one_line("safe\u{202E}gpj.exe"), "safegpj.exe");
        assert_eq!(one_line("\u{202A}\u{202B}a\u{202C}\u{202D}b\u{2066}\u{2067}c\u{2068}\u{2069}"), "abc");
        assert_eq!(one_line("one\r\ntwo \u{5d0}\u{200f}"), "one two \u{5d0}\u{200f}", "Hebrew and its own mark stay");
    }

    #[test]
    fn a_long_value_is_cut_where_it_is_shown() {
        assert_eq!(one_line(&"\u{f1}".repeat(SHOWN)), "\u{f1}".repeat(SHOWN));
        assert_eq!(one_line(&"\u{f1}".repeat(SHOWN + 1)), "\u{f1}".repeat(SHOWN) + "\u{2026}");
    }

    #[test]
    fn a_read_that_answers_in_the_preview_pane_is_dropped() {
        use crate::acc_test::*;
        let _com = ComInit::sta();
        unsafe {
            let parent = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), PCWSTR::null(), WS_OVERLAPPEDWINDOW, 0, 0, 800, 600, None, None, None, None).unwrap();
            let pane = create(parent, 7).unwrap();
            // The details pane read this file; before it answered, the preview pane took the place, on the same file.
            let path = std::env::temp_dir().join("rexplorer-no-such-file.jpg");
            let abs = Pidl::from_raw(windows::Win32::UI::Shell::ILCreateFromPathW(w!("C:\\")));
            show(pane, Some(Subject { path: Some(path.clone()), abs_pidl: abs, name: "a.jpg".into(), is_folder: false, size: None, type_text: String::new() }));
            let values = props::FIELDS.iter().map(|&field| Value { field, text: String::new(), editable: true }).collect();
            assert!(PROPS.post(pane.0 as isize, PV_PROPS, Loaded { path, values, wrote: false }).is_ok());
            pump();
            assert!(!has_editable(pane), "nothing to click or edit under the preview");
            assert_eq!(kids(&object(pane)).into_iter().map(|k| k.name).collect::<Vec<_>>(), ["a.jpg"]);
            let _ = DestroyWindow(parent);
        }
    }

    #[test]
    fn keys_move_between_the_values_that_can_be_edited_and_open_one() {
        use crate::acc_test::*;
        let _com = ComInit::sta();
        unsafe {
            let parent = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), PCWSTR::null(), WS_OVERLAPPEDWINDOW, 0, 0, 800, 600, None, None, None, None).unwrap();
            let pane = create(parent, 7).unwrap();
            set_rect(pane, RECT { left: 0, top: 0, right: 400, bottom: 500 });
            show_details(pane, None, DetailsText { heading: "a.jpg".into(), sub: String::new(), rows: vec![("Size", "5 KB".into())] }, false);
            assert!(!has_editable(pane));
            let s = state(pane);
            // No such file: whatever a mistake here would write goes nowhere.
            let path = std::env::temp_dir().join("rexplorer-no-such-file.jpg");
            let abs = Pidl::from_raw(windows::Win32::UI::Shell::ILCreateFromPathW(w!("C:\\")));
            (*s).subject = Some(Subject { path: Some(path), abs_pidl: abs, name: "a.jpg".into(), is_folder: false, size: None, type_text: String::new() });
            let value = |field, text: &str, editable| Value { field, text: text.into(), editable };
            (*s).props.values = vec![value(Field::Title, "", true), value(Field::Subject, "fixed", false), value(Field::Comments, "one\r\ntwo", true), value(Field::Rating, "3", true)];
            assert!(has_editable(pane));
            let acc = object(pane);
            let lines = ["a.jpg", "Size: 5 KB", "Title: Add text", "Subject: fixed", "Comments: one two", "Rating: 3 of 5 stars"];
            assert_eq!(kids(&acc).into_iter().map(|k| k.name).collect::<Vec<_>>(), lines);
            assert_eq!(uia_kids(pane).into_iter().map(|k| k.0).collect::<Vec<_>>(), lines, "the same rows through UI Automation");
            assert!(uia_act(pane, "Subject: fixed", UIA_InvokePatternId).is_err());
            uia_act(pane, "Title: Add text", UIA_InvokePatternId).unwrap();
            let edit = (*s).props.edit.as_ref().expect("Invoke opens the edit").hwnd;
            SendMessageW(pane, PV_END_EDIT, Some(WPARAM(0)), Some(LPARAM(edit.0 as isize)));

            let key = |k: VIRTUAL_KEY| SendMessageW(pane, WM_KEYDOWN, Some(WPARAM(k.0 as usize)), None);
            let on = || (*s).props.focused();
            assert_eq!(on(), Some(Field::Title));
            key(VK_DOWN);
            assert_eq!(on(), Some(Field::Comments), "past the one that cannot be edited");
            key(VK_DOWN);
            key(VK_DOWN);
            assert_eq!(on(), Some(Field::Rating));
            key(VK_HOME);
            key(VK_DOWN);
            key(VK_F2);
            let edit = (*s).props.edit.as_ref().expect("F2 opens the edit").hwnd;
            let mut buf = [0u16; 32];
            let n = GetWindowTextW(edit, &mut buf) as usize;
            assert_eq!(String::from_utf16_lossy(&buf[..n]), "one\r\ntwo", "the comment's line break is kept");
            // One posted by another edit does nothing; Enter on the same text writes nothing.
            SendMessageW(pane, PV_END_EDIT, Some(WPARAM(1)), Some(LPARAM(1)));
            assert!((*s).props.edit.is_some());
            SendMessageW(pane, PV_END_EDIT, Some(WPARAM(1)), Some(LPARAM(edit.0 as isize)));
            assert!((*s).props.edit.is_none() && (*s).props.writing.is_none() && !IsWindow(Some(edit)).as_bool());

            // A click finds the value under it, and in the rating the star.
            let r = value_rect(pane, s, 3);
            assert_eq!(value_at(pane, s, r.left + 1, r.top + 1), Some((Field::Rating, Some(1))));
            assert_eq!(value_at(pane, s, r.left + 4 * (r.bottom - r.top) + 1, r.top + 1), Some((Field::Rating, Some(5))));
            let fixed = value_rect(pane, s, 1);
            assert_eq!(value_at(pane, s, fixed.left + 1, fixed.top + 1), None);
            show(pane, None);
            assert!(!has_editable(pane));
            let _ = DestroyWindow(parent);
        }
    }
}
