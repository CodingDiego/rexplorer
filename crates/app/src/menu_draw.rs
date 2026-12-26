//! Draws the rows of our popup menus: one filled current row with a keyboard ring, one icon column, one label column.
//! Windows keeps the menu itself: tracking, placement, scrolling, dismissal, its keys and its accessibility tree.
//!
//! One owner-drawn row takes the visual style, dark mode included, off the whole popup it is in (seen on build 26300):
//! the rows left to Windows turn light, with black arrows and no icons. So each popup is drawn whole or left whole, and
//! a row of a shell extension that holds more than words and a bitmap leaves its popup to Windows. A contrast theme's
//! menus are always Windows' own.

use std::cell::RefCell;

use rexplorer_core::settings::Theme;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Accessibility::{MSAA_MENU_SIG, MSAAMENUINFO};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, GetSystemMetricsForDpi, MDT_EFFECTIVE_DPI, SystemParametersInfoForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, PWSTR};

use crate::theme;

/// The sizes of one popup, in physical px: every row of it shares the columns.
#[derive(Clone, Copy, Default)]
struct Level {
    row: i32,
    separator: i32,
    width: i32,
    /// Room at the row's end: the submenu arrows' column, or plain padding when the popup has none.
    end: i32,
}

/// One owner-drawn row; its address is the item's data. MSAA reads the name through the first field.
#[repr(C)]
struct Row {
    msaa: MSAAMENUINFO,
    /// What `msaa` points at.
    name: Vec<u16>,
    menu: HMENU,
    sub: HMENU,
    kind: MENU_ITEM_TYPE,
    label: String,
    shortcut: String,
    /// The item's own bitmaps, borrowed: for the icon, and in place of the check mark on and off.
    icon: Option<Art>,
    checked: Option<Art>,
    unchecked: Option<Art>,
    level: Level,
}

/// A bitmap of an item, which stays its owner's.
#[derive(Clone, Copy)]
struct Art {
    bitmap: HBITMAP,
    width: i32,
    height: i32,
    /// Its alpha channel is in use; without one Windows draws it opaque.
    alpha: bool,
}

struct Look {
    dpi: u32,
    font: HFONT,
    bold: HFONT,
    glyphs: HFONT,
    arrows: HFONT,
    back: HBRUSH,
    base: u32,
    ink: u32,
    quiet: u32,
    disabled: u32,
    line: u32,
    hover: u32,
    pressed: u32,
    text_on_fill: u32,
    selection: u32,
    ring: u32,
    /// The work area of the monitor the menu opens on.
    work: RECT,
}

/// A menu being shown.
struct Open {
    root: HMENU,
    look: Look,
    /// Boxed: Windows holds each row's address while the list grows.
    #[allow(clippy::vec_box)]
    rows: Vec<Box<Row>>,
    /// The popups drawn here, with the background brush each had.
    levels: Vec<(HMENU, HBRUSH)>,
    /// The submenus now open.
    shown: Vec<HMENU>,
    /// The pointer lit the current row, not a key.
    pointer: bool,
}

thread_local! {
    /// The menus being shown, the newest last: a command picked in one may pump messages and open another.
    static OPEN: RefCell<Vec<Open>> = const { RefCell::new(Vec::new()) };
}

/// `Drop` gives the items back as they were: keep it until the menu is closed, and drop it before the menu is destroyed.
pub(crate) struct Drawn(HMENU);

impl Drop for Drawn {
    fn drop(&mut self) {
        let open = OPEN.with(|o| {
            let mut o = o.borrow_mut();
            o.iter().rposition(|m| m.root == self.0).map(|i| o.remove(i))
        });
        let Some(open) = open else { return };
        for (menu, back) in &open.levels {
            unsafe { restore(*menu, *back, &open.rows) };
        }
        let l = &open.look;
        for h in [l.font.into(), l.bold.into(), l.glyphs.into(), l.arrows.into(), HGDIOBJ::from(l.back)] {
            let _ = unsafe { DeleteObject(h) };
        }
    }
}

/// Has the popups of `menu`, about to be shown at screen point `at` for `owner`, drawn here; each is looked at as it
/// opens. `owner` must send its menu messages through `on_message`. None in a contrast theme.
pub(crate) unsafe fn attach(owner: HWND, menu: HMENU, t: &Theme, at: POINT) -> Option<Drawn> {
    if t.contrast.is_some() || theme::high_contrast_on() {
        return None;
    }
    let look = unsafe { Look::new(owner, t, at) }?;
    OPEN.with(|o| o.borrow_mut().push(Open { root: menu, look, rows: Vec::new(), levels: Vec::new(), shown: Vec::new(), pointer: false }));
    Some(Drawn(menu))
}

/// The menu messages of a window that shows menus: ours, else the shell's (`shell`, when its menu is up), else Windows'.
pub(crate) unsafe fn on_message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, shell: impl FnOnce() -> Option<LRESULT>) -> LRESULT {
    let native = || shell().unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) });
    unsafe {
        match msg {
            WM_INITMENUPOPUP => {
                // The shell fills its submenus here, some again each time they open: it finds its own items as it left
                // them, and what it leaves is what gets drawn.
                let menu = HMENU(wparam.0 as *mut _);
                give_back(menu);
                let result = native();
                popup_opens(menu);
                result
            }
            WM_UNINITMENUPOPUP => {
                popup_closes(HMENU(wparam.0 as *mut _));
                native()
            }
            WM_MENUSELECT => {
                row_lit(HMENU(lparam.0 as *mut _), (wparam.0 >> 16) as u32);
                native()
            }
            WM_MEASUREITEM => {
                let m = &mut *(lparam.0 as *mut MEASUREITEMSTRUCT);
                match (m.CtlType == ODT_MENU).then(|| with_row(m.itemData, |o, r| (r.level, r.kind.contains(MFT_SEPARATOR), o.look.dpi))).flatten() {
                    Some((level, separator, dpi)) => {
                        // Windows adds room for its own check mark.
                        m.itemWidth = (level.width - GetSystemMetricsForDpi(SM_CXMENUCHECK, dpi)).max(0) as u32;
                        m.itemHeight = if separator { level.separator } else { level.row } as u32;
                        LRESULT(1)
                    }
                    None => native(),
                }
            }
            WM_DRAWITEM => {
                let d = &*(lparam.0 as *const DRAWITEMSTRUCT);
                match (d.CtlType == ODT_MENU).then(|| with_row(d.itemData, |o, r| draw(o, r, d))).flatten() {
                    Some(()) => LRESULT(1),
                    None => native(),
                }
            }
            _ => native(),
        }
    }
}

/// Runs `f` on the row whose address is `data`, compared before anything is read through it: other items' data is
/// their owner's.
fn with_row<T>(data: usize, f: impl FnOnce(&Open, &Row) -> T) -> Option<T> {
    OPEN.with(|o| {
        let o = o.try_borrow().ok()?;
        o.iter().rev().find_map(|m| m.rows.iter().find(|r| &***r as *const Row as usize == data).map(|r| (m, r))).map(|(m, r)| f(m, r))
    })
}

/// Whether the popup `menu` is drawn here now.
pub(crate) fn draws(menu: HMENU) -> bool {
    OPEN.with(|o| o.try_borrow().is_ok_and(|o| o.iter().any(|m| m.levels.iter().any(|l| l.0 == menu))))
}

/// Undoes `convert` on the popup `menu`, when it is drawn here.
unsafe fn give_back(menu: HMENU) {
    OPEN.with(|o| {
        let mut o = o.borrow_mut();
        let Some(open) = o.last_mut() else { return };
        if let Some(i) = open.levels.iter().position(|l| l.0 == menu) {
            let (_, back) = open.levels.remove(i);
            unsafe { restore(menu, back, &open.rows) };
        }
    });
}

unsafe fn popup_opens(menu: HMENU) {
    OPEN.with(|o| {
        let mut o = o.borrow_mut();
        // Only the popups of the menu shown now: a text box's or the title bar's own menu is left alone.
        let Some(open) = o.last_mut().filter(|m| m.root == menu || unsafe { holds(m.root, menu) }) else { return };
        if menu != open.root {
            open.shown.push(menu);
        }
        unsafe { convert(open, menu) };
    });
    // The row it opened from hands its ring over.
    unsafe { repaint_popups() };
}

unsafe fn popup_closes(menu: HMENU) {
    let was_open = OPEN.with(|o| o.borrow_mut().last_mut().is_some_and(|m| m.shown.iter().rposition(|s| *s == menu).map(|i| m.shown.remove(i)).is_some()));
    if was_open {
        unsafe { repaint_popups() };
    }
}

/// A row was lit, by the pointer or by a key: the ring shows for keys only. Windows says so after painting the row.
unsafe fn row_lit(menu: HMENU, flags: u32) {
    if menu.is_invalid() {
        return;
    }
    let pointer = flags & MF_MOUSESELECT.0 != 0;
    let changed = OPEN.with(|o| o.borrow_mut().last_mut().is_some_and(|m| std::mem::replace(&mut m.pointer, pointer) != pointer));
    if changed {
        unsafe { repaint_popups() };
    }
}

/// Whether `menu` is a submenu, at any depth, of `root`.
unsafe fn holds(root: HMENU, menu: HMENU) -> bool {
    (0..unsafe { GetMenuItemCount(Some(root)) }).map(|i| unsafe { GetSubMenu(root, i) }).any(|s| !s.is_invalid() && (s == menu || unsafe { holds(s, menu) }))
}

/// Has this thread's popups painted again, soon.
unsafe fn repaint_popups() {
    unsafe extern "system" fn each(h: HWND, _: LPARAM) -> BOOL {
        let mut class = [0u16; 8];
        let n = unsafe { GetClassNameW(h, &mut class) } as usize;
        if class[..n] == "#32768".encode_utf16().collect::<Vec<_>>()[..] {
            let _ = unsafe { InvalidateRect(Some(h), None, false) };
        }
        true.into()
    }
    let _ = unsafe { EnumThreadWindows(windows::Win32::System::Threading::GetCurrentThreadId(), Some(each), LPARAM(0)) };
}

/// What the item at `pos` holds, text included.
unsafe fn item(menu: HMENU, pos: u32) -> Option<(MENUITEMINFOW, String)> {
    let mask = MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_SUBMENU | MIIM_CHECKMARKS | MIIM_DATA | MIIM_BITMAP | MIIM_STRING;
    let mut i = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: mask, ..Default::default() };
    unsafe {
        GetMenuItemInfoW(menu, pos, true, &mut i).ok()?;
        let mut text = vec![0u16; i.cch as usize + 1];
        (i.dwTypeData, i.cch) = (PWSTR(text.as_mut_ptr()), text.len() as u32);
        GetMenuItemInfoW(menu, pos, true, &mut i).ok()?;
        text.truncate(i.cch as usize);
        Some((i, String::from_utf16_lossy(&text)))
    }
}

/// The bitmap `b` of an item, None for none; Err when it cannot be drawn as Windows draws it: not 32 bits a pixel, or no
/// bitmap at all (the HBMMENU_* values).
unsafe fn art(b: HBITMAP) -> Result<Option<Art>, ()> {
    if b.0.is_null() {
        return Ok(None);
    }
    unsafe {
        let mut bm = BITMAP::default();
        let read = GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _));
        let (width, height) = (bm.bmWidth, bm.bmHeight.abs());
        if read == 0 || bm.bmBitsPixel != 32 || !(1..=512).contains(&width) || !(1..=512).contains(&height) {
            return Err(());
        }
        let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
        let mut px = vec![0u32; (width * height) as usize];
        let dc = GetDC(None);
        let lines = GetDIBits(dc, b, 0, height as u32, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if lines != height { Err(()) } else { Ok(Some(Art { bitmap: b, width, height, alpha: px.iter().any(|p| p >> 24 != 0) })) }
    }
}

/// Takes over every item of the popup `menu`, or none.
unsafe fn convert(open: &mut Open, menu: HMENU) {
    let known = MFT_SEPARATOR | MFT_RADIOCHECK | MFT_RIGHTORDER | MFT_RIGHTJUSTIFY;
    let count = unsafe { GetMenuItemCount(Some(menu)) }.max(0) as u32;
    let mut rows = Vec::with_capacity(count as usize);
    for pos in 0..count {
        let Some((i, text)) = (unsafe { item(menu, pos) }) else { return };
        let ordinary = i.fType.0 & !known.0 == 0
            && i.dwItemData == 0
            && (i.fType.contains(MFT_SEPARATOR) || !text.is_empty());
        let (true, Ok(icon), Ok(checked), Ok(unchecked)) = (unsafe { (ordinary, art(i.hbmpItem), art(i.hbmpChecked), art(i.hbmpUnchecked)) }) else { return };
        let (label, shortcut) = text.split_once('\t').unwrap_or((&text, ""));
        let mut name: Vec<u16> = text.encode_utf16().chain([0]).collect();
        rows.push(Box::new(Row {
            msaa: MSAAMENUINFO { dwMSAASignature: MSAA_MENU_SIG as u32, cchWText: name.len() as u32 - 1, pszWText: PWSTR(name.as_mut_ptr()) },
            name,
            menu,
            sub: i.hSubMenu,
            kind: i.fType,
            label: label.to_string(),
            shortcut: shortcut.to_string(),
            icon,
            checked,
            unchecked,
            level: Level::default(),
        }));
    }
    let Some(level) = (unsafe { open.look.measure(&rows) }) else { return };
    unsafe {
        let mut mi = MENUINFO { cbSize: size_of::<MENUINFO>() as u32, fMask: MIM_BACKGROUND, ..Default::default() };
        let _ = GetMenuInfo(menu, &mut mi);
        open.levels.push((menu, mi.hbrBack));
        mi.hbrBack = open.look.back;
        let _ = SetMenuInfo(menu, &mi);
        for (pos, mut row) in rows.into_iter().enumerate() {
            row.level = level;
            // The item keeps its text, which Windows' own keys and MSAA still read. Its icon is set aside meanwhile: Windows
            // makes an owner-drawn row as tall as the icon, whatever height it is told.
            let i = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_DATA | MIIM_BITMAP, fType: row.kind | MFT_OWNERDRAW, dwItemData: &*row as *const Row as usize, ..Default::default() };
            let _ = SetMenuItemInfoW(menu, pos as u32, true, &i);
            open.rows.push(row);
        }
    }
}

/// Gives the items of `menu` that still carry one of `rows` their type and icon back, and the popup its background.
unsafe fn restore(menu: HMENU, back: HBRUSH, rows: &[Box<Row>]) {
    unsafe {
        if !IsMenu(menu).as_bool() {
            return;
        }
        for pos in 0..GetMenuItemCount(Some(menu)).max(0) as u32 {
            let mut i = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_FTYPE | MIIM_DATA, ..Default::default() };
            if GetMenuItemInfoW(menu, pos, true, &mut i).is_err() {
                continue;
            }
            if let Some(row) = rows.iter().find(|r| &***r as *const Row as usize == i.dwItemData) {
                (i.fType, i.dwItemData) = (row.kind, 0);
                (i.fMask, i.hbmpItem) = (i.fMask | MIIM_BITMAP, row.icon.map_or(HBITMAP::default(), |a| a.bitmap));
                let _ = SetMenuItemInfoW(menu, pos, true, &i);
            }
        }
        let _ = SetMenuInfo(menu, &MENUINFO { cbSize: size_of::<MENUINFO>() as u32, fMask: MIM_BACKGROUND, hbrBack: back, ..Default::default() });
    }
}

/// A COLORREF from #RRGGBB.
const fn rgb(v: u32) -> u32 {
    (v & 0xFF) << 16 | (v & 0xFF00) | (v >> 16) & 0xFF
}

/// A popup's background and the words on it, in a dark or a light menu.
const fn paper(dark: bool) -> (u32, u32) {
    if dark { (rgb(0x2C2C2C), rgb(0xF2F5FA)) } else { (rgb(0xF9F9F9), rgb(0x192332)) }
}

/// The color of the menus' own glyphs.
pub(crate) fn ink() -> u32 {
    paper(theme::menus_dark()).1
}

impl Look {
    unsafe fn new(owner: HWND, t: &Theme, at: POINT) -> Option<Look> {
        unsafe {
            let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
            let (mut dpi, mut y) = (0, 0);
            if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut y).is_err() || dpi == 0 {
                dpi = GetDpiForWindow(owner).max(96);
            }
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(monitor, &mut mi).ok().ok()?;
            let mut nc = NONCLIENTMETRICSW { cbSize: size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
            SystemParametersInfoForDpi(SPI_GETNONCLIENTMETRICS.0, nc.cbSize, Some(&mut nc as *mut _ as *mut _), 0, dpi).ok()?;
            let mut face = nc.lfMenuFont;
            // Windows' own font already has the Windows text size in it; a test's forced one (REXPLORER_TEXT_SCALE) has not.
            let real = rexplorer_core::import_explorer::dword("Software\\Microsoft\\Accessibility", "TextScaleFactor").unwrap_or(100).clamp(100, 225);
            face.lfHeight = face.lfHeight * theme::text_scale() as i32 / real as i32;
            let font = CreateFontIndirectW(&face);
            face.lfWeight = FW_SEMIBOLD.0 as i32;
            let dark = theme::menus_dark();
            let (base, ink) = paper(dark);
            let selection = t.selection;
            let readable = |c: u32, on: u32| theme::contrast_ratio(c, on) >= 4.5;
            Some(Look {
                dpi,
                font,
                bold: CreateFontIndirectW(&face),
                glyphs: smooth(theme::icon_font(dpi, 14)),
                arrows: smooth(theme::icon_font(dpi, 10)),
                back: CreateSolidBrush(COLORREF(base)),
                base,
                ink,
                quiet: if readable(t.secondary_text, base) { t.secondary_text } else { ink },
                disabled: theme::disabled_ink(t),
                line: if dark { rgb(0x3E3E3E) } else { rgb(0xD7D7D7) },
                hover: if dark { rgb(0x363B43) } else { rgb(0xE8EDF3) },
                pressed: if dark { rgb(0x404751) } else { rgb(0xDCE3EC) },
                text_on_fill: if readable(t.text, selection) { t.text } else { ink },
                selection,
                ring: theme::focus_color(t, selection),
                work: mi.rcWork,
            })
        }
    }

    fn px(&self, v: i32) -> i32 {
        (v * self.dpi as i32 + 48) / 96
    }

    /// The columns and heights a popup of `rows` needs. None when it is taller than the screen in a dark menu: Windows
    /// draws the scroll arrows of a popup drawn here in black.
    unsafe fn measure(&self, rows: &[Box<Row>]) -> Option<Level> {
        unsafe {
            let dc = GetDC(None);
            let old = SelectObject(dc, self.font.into());
            let wide = |s: &str| {
                let mut r = RECT::default();
                theme::draw_text(dc, s, &mut r, DT_CALCRECT | DT_SINGLELINE);
                r.right
            };
            let mut tm = TEXTMETRICW::default();
            let _ = GetTextMetricsW(dc, &mut tm);
            let shortcut = rows.iter().map(|r| wide(&r.shortcut)).max().unwrap_or(0);
            // The default entry is semibold: every label is given that much room.
            SelectObject(dc, self.bold.into());
            let label = rows.iter().map(|r| wide(&r.label)).max().unwrap_or(0);
            SelectObject(dc, old);
            ReleaseDC(None, dc);
            let end = self.px(if rows.iter().any(|r| !r.sub.is_invalid()) { 24 } else { END });
            let width = self.px(LABEL) + label + if shortcut > 0 { self.px(GAP) + shortcut } else { 0 } + end;
            let separators = rows.iter().filter(|r| r.kind.contains(MFT_SEPARATOR)).count() as i32;
            let separator = self.px(9);
            let (roomy, tight) = (self.px(24).max(tm.tmHeight + self.px(6)), self.px(22).max(tm.tmHeight + self.px(4)));
            let fits = |row: i32| (rows.len() as i32 - separators) * row + separators * separator + self.px(8) <= self.work.bottom - self.work.top;
            if !fits(tight) && self.base == paper(true).0 {
                return None;
            }
            Some(Level { row: if fits(roomy) { roomy } else { tight }, separator, width: width.min(self.work.right - self.work.left - self.px(16)), end })
        }
    }
}

/// Where the labels start, and the least room before a shortcut, in 96 DPI px; the icon column is centered at 16.
const LABEL: i32 = 32;
const GAP: i32 = 20;
/// Room at the end of a row in a popup without submenus: 10 inside the lit shape, which starts 4 in.
const END: i32 = 14;

/// How a row is lit.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Lit {
    No,
    /// By the pointer.
    Hover,
    /// By the pointer, its left button down.
    Pressed,
    /// By the keys: this row has the keyboard.
    Keyboard,
    /// It leads to the open submenu, which has the keyboard.
    Parent,
}

fn lit(selected: bool, disabled: bool, pointer: bool, down: bool, child_open: bool) -> Lit {
    match (selected, child_open, pointer) {
        (_, true, _) => Lit::Parent,
        (false, ..) => Lit::No,
        (true, _, true) if disabled => Lit::No,
        (true, _, true) if down => Lit::Pressed,
        (true, _, true) => Lit::Hover,
        (true, _, false) => Lit::Keyboard,
    }
}

/// Draws a row off-screen and copies it over in one piece: a menu that opens blank or fading is painted again (theme.rs),
/// and a row painted in steps is seen half drawn. A mirrored menu's rows are drawn straight to it.
unsafe fn draw(open: &Open, row: &Row, d: &DRAWITEMSTRUCT) {
    let (dc, rc) = (d.hDC, d.rcItem);
    let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
    unsafe {
        let bmp = if rexplorer_core::i18n::is_rtl() { HBITMAP::default() } else { CreateCompatibleBitmap(dc, w, h) };
        if bmp.is_invalid() {
            paint(open, row, d, dc);
        } else {
            let mem = CreateCompatibleDC(Some(dc));
            let old = SelectObject(mem, bmp.into());
            let _ = SetViewportOrgEx(mem, -rc.left, -rc.top, None);
            paint(open, row, d, mem);
            let _ = BitBlt(dc, rc.left, rc.top, w, h, Some(mem), rc.left, rc.top, SRCCOPY);
            SelectObject(mem, old);
            let _ = DeleteDC(mem);
            let _ = DeleteObject(bmp.into());
        }
        // Windows draws its own arrow, black, over an owner-drawn submenu's row after this: it finds nothing to draw on.
        if !row.sub.is_invalid() {
            ExcludeClipRect(dc, rc.left, rc.top, rc.right, rc.bottom);
        }
    }
}

unsafe fn paint(open: &Open, row: &Row, d: &DRAWITEMSTRUCT, dc: HDC) {
    let (l, rc) = (&open.look, d.rcItem);
    let on = |f: ODS_FLAGS| d.itemState.0 & f.0 != 0;
    unsafe {
        let saved = SaveDC(dc);
        FillRect(dc, &rc, l.back);
        if row.kind.contains(MFT_SEPARATOR) {
            let y = (rc.top + rc.bottom) / 2;
            fill(dc, &RECT { left: rc.left + l.px(8), top: y, right: rc.right - l.px(8), bottom: y + l.px(1).max(1) }, l.line);
        } else {
            let disabled = on(ODS_GRAYED) || on(ODS_DISABLED);
            let lit = lit(on(ODS_SELECTED) || on(ODS_HOTLIGHT), disabled, open.pointer, GetKeyState(VK_LBUTTON.0 as i32) < 0, open.shown.contains(&row.sub));
            let shape = RECT { left: rc.left + l.px(4), top: rc.top + l.px(1), right: rc.right - l.px(4), bottom: rc.bottom - l.px(1) };
            let radius = l.px(6);
            match lit {
                Lit::No => {}
                Lit::Hover => rounded(dc, &shape, l.hover, radius, l.base),
                Lit::Pressed => rounded(dc, &shape, l.pressed, radius, l.base),
                Lit::Parent => rounded(dc, &shape, l.selection, radius, l.base),
                Lit::Keyboard => {
                    let w = l.px(2).max(1);
                    rounded(dc, &shape, l.ring, radius, l.base);
                    let inner = RECT { left: shape.left + w, top: shape.top + w, right: shape.right - w, bottom: shape.bottom - w };
                    rounded(dc, &inner, l.selection, radius - w, l.ring);
                }
            }
            let ink = match lit {
                _ if disabled => l.disabled,
                Lit::Keyboard | Lit::Parent => l.text_on_fill,
                Lit::No | Lit::Hover | Lit::Pressed => l.ink,
            };
            SetBkMode(dc, TRANSPARENT);
            let glyph = |font: HFONT, c: char, center: i32| {
                SetTextColor(dc, COLORREF(ink));
                SelectObject(dc, font.into());
                let half = l.px(10);
                theme::draw_text(dc, c.encode_utf8(&mut [0; 4]), &mut RECT { left: center - half, top: rc.top, right: center + half, bottom: rc.bottom }, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_NOCLIP);
            };
            let slot = rc.left + l.px(16);
            let checked = on(ODS_CHECKED);
            if let Some(art) = if checked { row.checked } else { row.icon.or(row.unchecked) } {
                picture(dc, art, (slot, (rc.top + rc.bottom) / 2), l.px(16), if disabled { 0x66 } else { 0xFF });
            } else if checked {
                glyph(l.glyphs, if row.kind.contains(MFT_RADIOCHECK) { '\u{E915}' } else { '\u{E73E}' }, slot);
            }
            if !row.sub.is_invalid() {
                glyph(l.arrows, crate::rtl::glyph('\u{E76C}'), rc.right - l.px(16));
            }
            let line = DT_VCENTER | DT_SINGLELINE | if on(ODS_NOACCEL) { DT_HIDEPREFIX } else { DRAW_TEXT_FORMAT(0) };
            let mut text = RECT { left: rc.left + l.px(LABEL), top: rc.top, right: rc.right - row.level.end, bottom: rc.bottom };
            if !row.shortcut.is_empty() {
                SelectObject(dc, l.font.into());
                SetTextColor(dc, COLORREF(if disabled || lit != Lit::No { ink } else { l.quiet }));
                let mut size = RECT::default();
                theme::draw_text(dc, &row.shortcut, &mut size, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
                let mut at = RECT { left: text.right - size.right, ..text };
                theme::draw_text(dc, &row.shortcut, &mut at, DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                text.right = at.left - l.px(GAP);
            }
            SetTextColor(dc, COLORREF(ink));
            SelectObject(dc, if on(ODS_DEFAULT) { l.bold } else { l.font }.into());
            theme::draw_text(dc, &row.label, &mut text, line | DT_END_ELLIPSIS);
        }
        let _ = RestoreDC(dc, saved);
    }
}

/// The glyph font `f` without ClearType, whose fringes color thin strokes.
unsafe fn smooth(f: HFONT) -> HFONT {
    let mut lf = LOGFONTW::default();
    unsafe {
        GetObjectW(f.into(), size_of::<LOGFONTW>() as i32, Some(&mut lf as *mut _ as *mut _));
        let _ = DeleteObject(f.into());
        lf.lfQuality = ANTIALIASED_QUALITY;
        CreateFontIndirectW(&lf)
    }
}

unsafe fn fill(dc: HDC, r: &RECT, color: u32) {
    unsafe {
        let b = CreateSolidBrush(COLORREF(color));
        FillRect(dc, r, b);
        let _ = DeleteObject(b.into());
    }
}

/// Fills `r`, its corners smoothed into `outer`, the color around it.
unsafe fn rounded(dc: HDC, r: &RECT, color: u32, radius: i32, outer: u32) {
    unsafe {
        fill(dc, r, color);
        let layout = GetLayout(dc);
        if layout == GDI_ERROR as u32 || layout & LAYOUT_RTL.0 == 0 {
            return theme::paint_corners(dc, r, radius, outer, None);
        }
        // `paint_corners` copies pixels by their place on the screen: in a mirrored menu it gets the same rectangle
        // counted from the left.
        let saved = SaveDC(dc);
        let mut p = [POINT { x: r.right, y: r.top }, POINT { x: r.left, y: r.bottom }];
        let _ = LPtoDP(dc, &mut p);
        SetLayout(dc, DC_LAYOUT(0));
        let _ = DPtoLP(dc, &mut p);
        theme::paint_corners(dc, &RECT { left: p[0].x + 1, top: p[0].y, right: p[1].x + 1, bottom: p[1].y }, radius, outer, None);
        let _ = RestoreDC(dc, saved);
    }
}

/// Draws a bitmap centered at `at`, shrunk to `most` px when larger, `alpha` strong. In a mirrored menu the
/// picture itself is not turned around.
unsafe fn picture(dc: HDC, Art { bitmap, width: w, height: h, alpha }: Art, at: (i32, i32), most: i32, strength: u8) {
    unsafe {
        let mem = CreateCompatibleDC(Some(dc));
        let old = SelectObject(mem, bitmap.into());
        crate::rtl::match_dc(mem, dc);
        let longest = w.max(h);
        let (tw, th) = if longest > most { ((w * most / longest).max(1), (h * most / longest).max(1)) } else { (w, h) };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: strength, AlphaFormat: if alpha { AC_SRC_ALPHA as u8 } else { 0 } };
        let _ = AlphaBlend(dc, at.0 - tw / 2, at.1 - th / 2, tw, th, mem, 0, 0, w, h, blend);
        SelectObject(mem, old);
        let _ = DeleteDC(mem);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rexplorer_core::menu::ContextMenu;
    use windows::core::w;

    /// (type, state, id, submenu, checked and unchecked bitmap, data, icon, text) of every item.
    type Item = (u32, u32, u32, isize, isize, isize, usize, isize, String);

    fn items(menu: HMENU) -> Vec<Item> {
        (0..unsafe { GetMenuItemCount(Some(menu)) } as u32)
            .map(|p| unsafe { item(menu, p) }.unwrap())
            .map(|(i, t)| (i.fType.0, i.fState.0, i.wID, i.hSubMenu.0 as isize, i.hbmpChecked.0 as isize, i.hbmpUnchecked.0 as isize, i.dwItemData, i.hbmpItem.0 as isize, t))
            .collect()
    }

    fn left_to_windows() -> bool {
        let contrast = theme::high_contrast_on();
        assert!(!contrast || unsafe { attach(HWND::default(), HMENU::default(), &Theme::dark(), POINT::default()) }.is_none(), "a contrast theme's menus are Windows' own");
        contrast
    }

    /// Opens popup `menu` of `root` as a shown menu would, then closes the menu: the items while drawn, and after.
    fn open_and_close(root: HMENU, menu: HMENU) -> (Vec<Item>, Vec<Item>) {
        let drawn = unsafe { attach(HWND::default(), root, &Theme::dark(), POINT::default()) };
        assert!(drawn.is_some());
        unsafe { popup_opens(menu) };
        let during = items(menu);
        assert_eq!(draws(menu), during.iter().any(|i| i.0 & MFT_OWNERDRAW.0 != 0));
        // Opened a second time: the shell finds its items as they were, and they are taken over again.
        unsafe { give_back(menu) };
        let between = items(menu);
        unsafe { popup_opens(menu) };
        assert_eq!(items(menu).iter().map(|i| i.0).collect::<Vec<_>>(), during.iter().map(|i| i.0).collect::<Vec<_>>());
        drop(drawn);
        assert!(OPEN.with(|o| o.borrow().is_empty()));
        let after = items(menu);
        assert_eq!(between, after);
        (during, after)
    }

    unsafe fn add(menu: HMENU, text: &str, i: MENUITEMINFOW) {
        let t = windows::core::HSTRING::from(text);
        let i = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: i.fMask | MIIM_STRING | MIIM_FTYPE, dwTypeData: PWSTR(t.as_ptr() as *mut _), ..i };
        unsafe { InsertMenuItemW(menu, u32::MAX, true, &i) }.unwrap();
    }

    #[test]
    fn a_popup_is_taken_over_whole_and_given_back() {
        if left_to_windows() {
            return;
        }
        unsafe {
            let (root, sub) = (CreatePopupMenu().unwrap(), CreatePopupMenu().unwrap());
            let (bmp, _) = crate::views::dib(20, 20).unwrap();
            add(root, "&Open\tEnter", MENUITEMINFOW { fMask: MIIM_BITMAP | MIIM_ID | MIIM_STATE, wID: 7, fState: MFS_DEFAULT, hbmpItem: bmp, ..Default::default() });
            add(root, "", MENUITEMINFOW { fType: MFT_SEPARATOR, ..Default::default() });
            add(root, "Radio", MENUITEMINFOW { fType: MFT_RADIOCHECK, fMask: MIIM_STATE, fState: MFS_CHECKED | MFS_DISABLED, ..Default::default() });
            add(root, "Marked", MENUITEMINFOW { fMask: MIIM_CHECKMARKS | MIIM_STATE, fState: MFS_CHECKED, hbmpChecked: bmp, hbmpUnchecked: bmp, ..Default::default() });
            add(root, "More", MENUITEMINFOW { fMask: MIIM_SUBMENU, hSubMenu: sub, ..Default::default() });
            add(sub, "Theirs", MENUITEMINFOW { fMask: MIIM_DATA, dwItemData: 0x1234, ..Default::default() });
            add(sub, "Plain", MENUITEMINFOW::default());
            let (before, sub_before) = (items(root), items(sub));
            let (during, after) = open_and_close(root, root);
            assert!(during.iter().all(|i| i.0 & MFT_OWNERDRAW.0 != 0 && i.6 != 0), "{during:?}");
            assert!(during.iter().zip(&before).all(|(d, b)| (d.1, d.2, d.3, &d.8) == (b.1, b.2, b.3, &b.8)), "state, id, submenu and text stay: {during:?}");
            assert_eq!(after, before);
            // One item with its owner's data: the whole popup stays Windows'.
            let (during, after) = open_and_close(root, sub);
            assert_eq!((&during, &after), (&sub_before, &sub_before));
            for foreign in [HBITMAP(-1isize as *mut _), HBITMAP(3 as *mut _)] {
                let menu = CreatePopupMenu().unwrap();
                add(menu, "Drawn by its owner, or by Windows", MENUITEMINFOW { fMask: MIIM_BITMAP, hbmpItem: foreign, ..Default::default() });
                let before = items(menu);
                assert_eq!(open_and_close(menu, menu), (before.clone(), before));
                let _ = DestroyMenu(menu);
            }
            let _ = DestroyMenu(root);
            let _ = DeleteObject(bmp.into());
        }
    }

    /// A menu that is not ours (a text box's) is never touched, even while ours is up.
    #[test]
    fn other_menus_are_left_alone() {
        if left_to_windows() {
            return;
        }
        unsafe {
            let (ours, other) = (CreatePopupMenu().unwrap(), CreatePopupMenu().unwrap());
            AppendMenuW(ours, MF_STRING, 1, w!("Ours")).unwrap();
            AppendMenuW(other, MF_STRING, 1, w!("Undo")).unwrap();
            let before = items(other);
            assert_eq!(open_and_close(ours, other), (before.clone(), before));
            let _ = (DestroyMenu(ours), DestroyMenu(other));
        }
    }

    /// The shell's own menu for a file, its top level: every item reads back as the shell left it.
    #[test]
    fn a_shell_menu_is_given_back_as_it_was() {
        if left_to_windows() {
            return;
        }
        let _c = rexplorer_core::com::ComInit::sta();
        let dir = std::env::temp_dir().join(format!("rexplorer-menu-draw-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "x").unwrap();
        let (folder, listed) = rexplorer_core::folder::list(&dir.to_string_lossy()).unwrap();
        let menu = ContextMenu::for_items(&folder, &[&listed[0]], HWND::default()).unwrap();
        unsafe {
            let root = CreatePopupMenu().unwrap();
            let prepared = menu.prepare(root, 0, false).unwrap();
            let before = items(root);
            let (_, after) = open_and_close(root, root);
            assert_eq!(after, before);
            drop(prepared);
            let _ = DestroyMenu(root);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn one_row_is_lit_and_a_parent_gives_its_ring_to_the_child() {
        assert_eq!(lit(true, false, false, false, false), Lit::Keyboard);
        assert_eq!(lit(true, false, true, false, false), Lit::Hover);
        assert_eq!(lit(true, false, true, true, false), Lit::Pressed);
        assert_eq!(lit(true, false, false, false, true), Lit::Parent);
        assert_eq!(lit(false, false, true, false, true), Lit::Parent, "the pointer has moved on into the child");
        assert_eq!(lit(true, true, true, true, false), Lit::No, "a disabled entry does not answer the pointer");
        assert_eq!(lit(true, true, false, false, false), Lit::Keyboard, "but the keys show where they are");
        assert_eq!(lit(false, false, false, false, false), Lit::No);
    }
}
