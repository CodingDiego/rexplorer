//! Applies a `rexplorer_core::settings::Theme` to the main window and the common controls.
#![allow(dead_code)]

use rexplorer_core::settings::{Contrast, Theme};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCSTR, PCWSTR, w};

pub struct Brushes {
    pub background: HBRUSH,
    pub surface: HBRUSH,
    pub selection: HBRUSH,
    pub accent: HBRUSH,
}

impl Brushes {
    pub fn new(t: &Theme) -> Brushes {
        unsafe {
            Brushes {
                background: CreateSolidBrush(COLORREF(t.background)),
                surface: CreateSolidBrush(COLORREF(t.surface)),
                selection: CreateSolidBrush(COLORREF(t.selection)),
                accent: CreateSolidBrush(COLORREF(t.accent)),
            }
        }
    }
}

impl Drop for Brushes {
    fn drop(&mut self) {
        unsafe {
            for b in [self.background, self.surface, self.selection, self.accent] {
                let _ = DeleteObject(b.into());
            }
        }
    }
}

static MENUS_DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Dark or light popup menus for the whole process, through uxtheme's unnamed SetPreferredAppMode (ordinal 135;
/// 2 forces dark, 3 forces light) and FlushMenuThemes (ordinal 136), as Explorer and Notepad do. Windows 11 also
/// rounds their corners. Builds without the ordinals keep the classic menus.
pub fn set_menu_theme(dark: bool) {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    MENUS_DARK.store(dark, std::sync::atomic::Ordering::Relaxed);
    unsafe {
        let Ok(ux) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        let (Some(set), Some(flush)) = (GetProcAddress(ux, PCSTR(135 as *const u8)), GetProcAddress(ux, PCSTR(136 as *const u8))) else { return };
        let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(set);
        let flush: unsafe extern "system" fn() = std::mem::transmute(flush);
        set(if dark { 2 } else { 3 });
        flush();
    }
}

/// How often a menu that just opened is looked at, and how many times: past the end of its fade-in (200 ms).
const REPAINT_MS: u32 = 20;
const REPAINTS: u8 = 15;

thread_local! {
    /// Menu windows still to be looked at, with the times left, and the timer that does it (0: none).
    static OPENED: std::cell::RefCell<Vec<(HWND, u8)>> = const { std::cell::RefCell::new(Vec::new()) };
    static REPAINT_TIMER: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Windows (seen on build 26300) at times never paints a menu it fades in: it stays white until the pointer passes
/// over each entry. TPM_NOANIMATION spares our own menus the fade but not their submenus, nor the menus Windows opens
/// itself (a text box's, the title bar's). So every menu this thread opens is looked at while it would fade, and painted
/// again when it is blank: painting a healthy one again shows as a blink.
pub fn keep_menus_painted() {
    use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
    use windows::Win32::UI::Accessibility::SetWinEventHook;
    // Never removed: it lives as long as the thread, which is the process's main one.
    let _ = unsafe { SetWinEventHook(EVENT_SYSTEM_MENUPOPUPSTART, EVENT_SYSTEM_MENUPOPUPSTART, None, Some(menu_opened), GetCurrentProcessId(), GetCurrentThreadId(), WINEVENT_OUTOFCONTEXT) };
}

unsafe extern "system" fn menu_opened(_: windows::Win32::UI::Accessibility::HWINEVENTHOOK, _: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32) {
    if hwnd.is_invalid() {
        return; // RedrawWindow without a window repaints the whole screen
    }
    // The popups menu_draw.rs draws lose Windows 11's own corners. Any other keeps what Windows gave it.
    if crate::menu_draw::draws(HMENU(unsafe { SendMessageW(hwnd, MN_GETHMENU, None, None) }.0 as *mut _)) {
        dwm_set(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND);
    }
    OPENED.with(|o| o.borrow_mut().push((hwnd, REPAINTS)));
    if REPAINT_TIMER.get() == 0 {
        REPAINT_TIMER.set(unsafe { SetTimer(None, 0, REPAINT_MS, Some(repaint_menus)) });
    }
}

unsafe extern "system" fn repaint_menus(_: HWND, _: u32, id: usize, _: u32) {
    // Taken out first: painting sends messages, and nothing may be borrowed while they run.
    let open = OPENED.take();
    for (hwnd, _) in open.iter().filter(|(h, _)| unsafe { unpainted(*h) }) {
        // A menu closed meanwhile is no window any more, and this does nothing. Not RDW_ERASE: the menu would show blank,
        // and a dark one white, between the erase and its rows, which cover it anyway.
        let _ = unsafe { RedrawWindow(Some(*hwnd), None, None, RDW_INVALIDATE | RDW_FRAME | RDW_UPDATENOW) };
    }
    OPENED.with(|o| o.borrow_mut().extend(open.into_iter().filter(|(_, left)| *left > 1).map(|(h, left)| (h, left - 1))));
    if OPENED.with(|o| o.borrow().is_empty()) {
        let _ = unsafe { KillTimer(None, id) };
        REPAINT_TIMER.set(0);
    }
}

/// Whether the menu window `hwnd` holds no rows. A fading (layered) menu's DC reads as one color whatever is on screen,
/// so it is painted again until the fade ends, unseen.
unsafe fn unpainted(hwnd: HWND) -> bool {
    unsafe {
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let Some((bmp, bits)) = crate::views::dib(rc.right, rc.bottom) else { return false };
        let dc = GetDC(Some(hwnd));
        let mem = CreateCompatibleDC(Some(dc));
        let old = SelectObject(mem, bmp.into());
        let _ = BitBlt(mem, 0, 0, rc.right, rc.bottom, Some(dc), 0, 0, SRCCOPY);
        let _ = GdiFlush();
        let blank = half_blank(std::slice::from_raw_parts(bits as *const u32, (rc.right * rc.bottom) as usize));
        SelectObject(mem, old);
        let _ = DeleteDC(mem);
        let _ = DeleteObject(bmp.into());
        ReleaseDC(Some(hwnd), dc);
        blank
    }
}

/// Whether the upper or the lower half of the pixels is one color. Not the whole: the row a key or the pointer lights is
/// painted even on a menu that is blank otherwise.
// shortcut: a lit row lying across the middle hides a blank menu; go by the items' own rectangles (MN_GETHMENU) if seen.
fn half_blank(px: &[u32]) -> bool {
    px.chunks(px.len().div_ceil(2)).any(|half| half.iter().all(|p| (p ^ half[0]) & 0xFF_FFFF == 0))
}

/// What `set_menu_theme` last chose: menu glyphs are drawn in the matching text color.
pub fn menus_dark() -> bool {
    MENUS_DARK.load(std::sync::atomic::Ordering::Relaxed)
}

fn dwm_set<T>(hwnd: HWND, attr: DWMWINDOWATTRIBUTE, v: &T) {
    // Older builds reject some attributes; ignored on purpose.
    let _ = unsafe { DwmSetWindowAttribute(hwnd, attr, v as *const T as *const _, size_of::<T>() as u32) };
}

pub fn apply_window(hwnd: HWND, t: &Theme) {
    if t.contrast.is_some() {
        // Plain system frame; also resets what a normal theme set before a live switch.
        dwm_set(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &BOOL::from(false));
        dwm_set(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &DWMSBT_AUTO);
        dwm_set(hwnd, DWMWA_CAPTION_COLOR, &COLORREF(DWMWA_COLOR_DEFAULT));
        dwm_set(hwnd, DWMWA_BORDER_COLOR, &COLORREF(DWMWA_COLOR_DEFAULT));
        let _ = unsafe { SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED) };
        return;
    }
    dwm_set(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &BOOL::from(t.dark));
    let backdrop = if t.mica { DWMSBT_MAINWINDOW } else { DWMSBT_AUTO };
    dwm_set(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &backdrop);
    // The system title bar and frame take the header's color, so they read as one bar.
    dwm_set(hwnd, DWMWA_CAPTION_COLOR, &COLORREF(t.background));
    dwm_set(hwnd, DWMWA_BORDER_COLOR, &COLORREF(t.background));
    let _ = unsafe {
        SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED)
    };
}

pub fn apply_control(hwnd: HWND, t: &Theme) {
    let name = if t.dark { w!("DarkMode_Explorer") } else { w!("Explorer") };
    let _ = unsafe { SetWindowTheme(hwnd, name, None) };
}

/// A dialog's list and its column header.
pub fn apply_dialog_list(list: HWND, t: &Theme) {
    apply_control(list, t);
    unsafe {
        let header = HWND(SendMessageW(list, LVM_GETHEADER, None, None).0 as *mut _);
        let _ = SetWindowTheme(header, if t.dark { w!("DarkMode_ItemsView") } else { w!("ItemsView") }, None);
        // The dark header theme names no text colour: the headings came out black on black.
        let _ = SetWindowSubclass(list, Some(header_text), 1, t.text as usize);
    }
}

/// Gives the list's column headings the text colour in `color`.
unsafe extern "system" fn header_text(list: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, id: usize, color: usize) -> LRESULT {
    if msg == WM_NOTIFY && (*(lparam.0 as *const NMHDR)).code == NM_CUSTOMDRAW && (*(lparam.0 as *const NMHDR)).hwndFrom.0 as isize == SendMessageW(list, LVM_GETHEADER, None, None).0 {
        let cd = &*(lparam.0 as *const NMCUSTOMDRAW);
        if cd.dwDrawStage == CDDS_ITEMPREPAINT {
            SetTextColor(cd.hdc, COLORREF(color as u32));
        }
        return LRESULT(if cd.dwDrawStage == CDDS_PREPAINT { CDRF_NOTIFYITEMDRAW } else { CDRF_DODEFAULT } as isize);
    }
    if msg == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(list, Some(header_text), id);
    }
    DefSubclassProc(list, msg, wparam, lparam)
}

pub fn apply_list(list: HWND, t: &Theme) {
    apply_control(list, t);
    unsafe {
        // No background of its own: the list's custom draw paints the card, and icons then draw transparently
        // (with a color, the icon views paint it behind each icon, over the selection pill).
        for (msg, c) in [(LVM_SETBKCOLOR, CLR_NONE as u32), (LVM_SETTEXTBKCOLOR, CLR_NONE as u32), (LVM_SETTEXTCOLOR, t.text)] {
            SendMessageW(list, msg, Some(WPARAM(0)), Some(LPARAM(c as isize)));
        }
        let header = HWND(SendMessageW(list, LVM_GETHEADER, None, None).0 as *mut _);
        if !header.is_invalid() {
            let name = if t.dark { w!("DarkMode_ItemsView") } else { w!("ItemsView") };
            let _ = SetWindowTheme(header, name, None);
        }
        let _ = InvalidateRect(Some(list), None, true);
    }
}

/// The main window's Edits (address, search) sit on surface-colored fields.
pub fn ctl_color(hdc: HDC, t: &Theme, b: &Brushes) -> HBRUSH {
    unsafe {
        SetTextColor(hdc, COLORREF(t.text));
        SetBkColor(hdc, COLORREF(t.surface));
    }
    b.surface
}

/// Fills `r` with `color`, corners rounded by `radius` pixels (no outline).
pub unsafe fn fill_round(dc: HDC, r: &RECT, color: u32, radius: i32) {
    unsafe {
        let brush = CreateSolidBrush(COLORREF(color));
        let (ob, op) = (SelectObject(dc, brush.into()), SelectObject(dc, GetStockObject(NULL_PEN)));
        // With a null pen RoundRect leaves the right and bottom edge out.
        let _ = RoundRect(dc, r.left, r.top, r.right + 1, r.bottom + 1, 2 * radius, 2 * radius);
        SelectObject(dc, ob);
        SelectObject(dc, op);
        let _ = DeleteObject(brush.into());
    }
}

/// What `shape` paints: the colour around the item (its corners blend into it), the item's fill, and a stroke (colour,
/// width) lying wholly inside its edge.
#[derive(Clone, Copy, PartialEq)]
pub struct Paint {
    pub parent: u32,
    pub fill: u32,
    pub stroke: Option<(u32, i32)>,
    /// Contrast themes: every pixel a system colour, none blended.
    pub solid: bool,
}

/// The four corners of a shape as one bitmap, `2 * radius` square, kept in a DC of its own: a page of selected rows
/// needs one, not a bitmap per row.
struct Corners {
    radius: i32,
    paint: Paint,
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
}

impl Drop for Corners {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// How many corner bitmaps are kept: the states of a view's items at one display scale, and those of the bars.
const CORNERS_MAX: usize = 16;

thread_local! {
    static CORNERS: std::cell::RefCell<Vec<Corners>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Shares of corner pixel (x, y), counted from the outermost, that lie inside a shape of radius `r` and inside its
/// `width` px stroke's inner edge.
fn corner_shares(x: i32, y: i32, r: i32, width: i32, solid: bool) -> (f32, f32) {
    let inner = (r - width).max(0);
    let (ix, iy) = (x - width, y - width);
    let b = if ix < 0 || iy < 0 { 0.0 } else if ix < inner && iy < inner { coverage(ix, iy, inner) } else { 1.0 };
    let a = coverage(x, y, r);
    if solid { (a.round(), b.round()) } else { (a, b) }
}

/// `corner_shares` of pixel (x, y) of a `g` px square box with corners of radius `r`: anywhere on it.
pub fn box_shares(x: i32, y: i32, g: i32, r: i32, width: i32, solid: bool) -> (f32, f32) {
    let (x, y) = (x.min(g - 1 - x), y.min(g - 1 - y));
    if x < r && y < r { corner_shares(x, y, r, width, solid) } else { (1.0, if x < width || y < width { 0.0 } else { 1.0 }) }
}

impl Corners {
    unsafe fn new(dc: HDC, radius: i32, paint: Paint) -> Option<Corners> {
        let n = 2 * radius;
        let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: n, biHeight: -n, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
        unsafe {
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(None, &BITMAPINFO { bmiHeader: header, ..Default::default() }, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
            let px = std::slice::from_raw_parts_mut(bits as *mut u32, (n * n) as usize);
            let (stroke, width) = paint.stroke.unwrap_or((paint.fill, 0));
            for y in 0..n {
                for x in 0..n {
                    let (a, b) = corner_shares(x.min(n - 1 - x), y.min(n - 1 - y), radius, width, paint.solid);
                    // parent * (1 - a) + stroke * (a - b) + fill * b, per channel.
                    let c = (0..3).fold(0, |acc, i| {
                        let ch = |c: u32| ((c >> (8 * i)) & 0xFF) as f32;
                        acc | ((ch(paint.parent) * (1.0 - a) + ch(stroke) * (a - b) + ch(paint.fill) * b).round() as u32) << (8 * i)
                    });
                    // DIB pixels are 0x00RRGGBB, a COLORREF 0x00BBGGRR.
                    px[(y * n + x) as usize] = (c & 0x00FF00) | (c & 0xFF) << 16 | (c >> 16) & 0xFF;
                }
            }
            let mem = CreateCompatibleDC(Some(dc));
            let old = SelectObject(mem, bmp.into());
            Some(Corners { radius, paint, dc: mem, bmp, old })
        }
    }
}

/// Fills `r` with `color`: a straight span of a shape (right and bottom excluded, no brush made).
unsafe fn span(dc: HDC, r: RECT, color: u32) {
    if r.right > r.left && r.bottom > r.top {
        unsafe {
            SetDCBrushColor(dc, COLORREF(color));
            FillRect(dc, &r, HBRUSH(GetStockObject(DC_BRUSH).0));
        }
    }
}

/// One item's silhouette: `r` (right and bottom excluded), corners rounded by `radius` and antialiased. With
/// `interior` it is painted whole, before the item's content; without, only its stroke and the pixels the stroke
/// blends into, so a focus ring goes over an icon or a name without erasing any of it. Painting it twice gives the
/// same pixels.
pub unsafe fn shape(dc: HDC, r: &RECT, radius: i32, paint: Paint, interior: bool) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return;
    }
    let k = radius.clamp(0, w.min(h) / 2);
    unsafe {
        if interior {
            span(dc, RECT { left: r.left + k, right: r.right - k, ..*r }, paint.fill);
            span(dc, RECT { top: r.top + k, bottom: r.bottom - k, right: r.left + k, ..*r }, paint.fill);
            span(dc, RECT { top: r.top + k, bottom: r.bottom - k, left: r.right - k, ..*r }, paint.fill);
        }
        if let Some((color, n)) = paint.stroke {
            span(dc, RECT { left: r.left + k, right: r.right - k, bottom: r.top + n, ..*r }, color);
            span(dc, RECT { left: r.left + k, right: r.right - k, top: r.bottom - n, ..*r }, color);
            span(dc, RECT { top: r.top + k, bottom: r.bottom - k, right: r.left + n, ..*r }, color);
            span(dc, RECT { top: r.top + k, bottom: r.bottom - k, left: r.right - n, ..*r }, color);
        }
        if k == 0 {
            return;
        }
        CORNERS.with(|cache| {
            let mut cache = cache.borrow_mut();
            if !cache.iter().any(|c| c.radius == k && c.paint == paint) {
                let Some(c) = Corners::new(dc, k, paint) else { return };
                if cache.len() == CORNERS_MAX {
                    cache.remove(0);
                }
                cache.push(c);
            }
            let Some(c) = cache.iter().find(|c| c.radius == k && c.paint == paint) else { return };
            for (right, bottom) in [(false, false), (true, false), (false, true), (true, true)] {
                let (x, y) = (if right { r.right - k } else { r.left }, if bottom { r.bottom - k } else { r.top });
                let (sx, sy) = (if right { k } else { 0 }, if bottom { k } else { 0 });
                if interior {
                    let _ = BitBlt(dc, x, y, k, k, Some(c.dc), sx, sy, SRCCOPY);
                    continue;
                }
                let Some((_, n)) = paint.stroke else { return };
                // Row by row, the pixels the stroke touches: neither outside the shape nor whole inside the stroke.
                for row in 0..k {
                    let touched = |i: &i32| {
                        let (a, b) = corner_shares(*i, row, k, n, paint.solid);
                        a > 0.0 && b < 1.0
                    };
                    let Some(from) = (0..k).find(touched) else { continue };
                    let to = (from..k).rev().find(touched).unwrap_or(from) + 1;
                    let (i, j) = (if right { k - to } else { from }, if bottom { k - 1 - row } else { row });
                    let _ = BitBlt(dc, x + i, y + j, to - from, 1, Some(c.dc), sx + i, sy + j, SRCCOPY);
                }
            }
        });
    }
}

/// An item's fill in its parent's colour, no stroke: `shape` for rows, tiles and buttons.
pub unsafe fn item_fill(dc: HDC, r: &RECT, t: &Theme, parent: u32, fill: u32, radius: i32) {
    unsafe { shape(dc, r, radius, Paint { parent, fill, stroke: None, solid: t.contrast.is_some() }, true) };
}

/// An item under the pointer: `item_fill` in the hover fill, which a contrast theme shows by its edge.
pub unsafe fn item_hover(dc: HDC, r: &RECT, t: &Theme, parent: u32, radius: i32, dpi: u32) {
    let stroke = t.contrast.map(|c| (c.hot, muldiv(1, dpi as i32, 96).max(1)));
    unsafe { shape(dc, r, radius, Paint { parent, fill: hover(t), stroke, solid: t.contrast.is_some() }, true) };
}

/// What is on (the active tab, a pressed toggle, a filter) beside its fill: a 16 x 2 px bar centred 2 px above the
/// bottom of `r`. Leave it out while that control has the focus ring, whose lower edge it would double.
pub unsafe fn checked_mark(dc: HDC, r: &RECT, color: u32, dpi: u32) {
    let s = |v: i32| muldiv(v, dpi as i32, 96).max(1);
    let (left, bottom) = (r.left + (r.right - r.left - s(16)) / 2, r.bottom - s(2));
    unsafe { fill_round(dc, &RECT { left, top: bottom - s(2), right: left + s(16), bottom }, color, s(1)) };
}

/// A text field of the window's own: the card fill with one edge, 1 px at rest, the metadata ink under the pointer,
/// 2 px in the focus colour while it is edited.
pub unsafe fn field(dc: HDC, r: &RECT, t: &Theme, hot: bool, focused: bool, dpi: u32) {
    let s = |v: i32| muldiv(v, dpi as i32, 96).max(1);
    let stroke = match (focused, hot) {
        (true, _) => (focus_color(t, t.surface), s(2)),
        (_, true) => (t.contrast.map_or(t.secondary_text, |c| c.hot), s(1)),
        _ => (field_edge(t), s(1)),
    };
    unsafe { shape(dc, r, s(6), Paint { parent: t.background, fill: t.surface, stroke: Some(stroke), solid: t.contrast.is_some() }, true) };
}

/// The keyboard focus of an item `item_fill` painted in `r`: a 2 px stroke along that same edge, nothing inside it
/// touched. Paint it after the content. `fill` is what the item shows (the parent's own colour when it has no fill).
/// On a contrast theme's selection it goes one pixel in: HIGHLIGHTTEXT may be the colour of the window around it, and
/// the ring would only make the selection look smaller.
pub unsafe fn item_ring(dc: HDC, r: &RECT, t: &Theme, parent: u32, fill: u32, radius: i32, dpi: u32) {
    let stroke = Some((focus_color(t, fill), muldiv(2, dpi as i32, 96).max(1)));
    if t.contrast.is_some() && fill == t.selection {
        let n = muldiv(1, dpi as i32, 96).max(1);
        let inner = RECT { left: r.left + n, top: r.top + n, right: r.right - n, bottom: r.bottom - n };
        return unsafe { shape(dc, &inner, radius - n, Paint { parent: fill, fill, stroke, solid: true }, false) };
    }
    unsafe { shape(dc, r, radius, Paint { parent, fill, stroke, solid: t.contrast.is_some() }, false) };
}

/// DrawTextW of `s`, skipped when it is empty: an empty Vec<u16> hands DrawTextW a dangling pointer, which it read
/// and faulted on (the preview pane crash, 2026-11-11). An empty text measures (DT_CALCRECT) zero wide.
pub unsafe fn draw_text(dc: HDC, s: &str, r: &mut RECT, flags: DRAW_TEXT_FORMAT) {
    if s.is_empty() {
        if flags.0 & DT_CALCRECT.0 != 0 {
            r.right = r.left;
        }
        return;
    }
    let mut v: Vec<u16> = s.encode_utf16().collect();
    let f = crate::rtl::text(dc, &v, flags);
    unsafe { DrawTextW(dc, &mut v, r, f) };
}

/// Share of pixel (x, y) of a corner square `r` px wide that lies inside the quarter circle of radius `r` centered
/// at (r, r), the square's inner corner: 1 inside the card, 0 in the frame. 4x4 samples per pixel.
pub fn coverage(x: i32, y: i32, r: i32) -> f32 {
    let r = r as f32;
    let mut inside = 0;
    for i in 0..4 {
        for j in 0..4 {
            let (sx, sy) = (x as f32 + (i as f32 + 0.5) / 4.0, y as f32 + (j as f32 + 0.5) / 4.0);
            if (r - sx).powi(2) + (r - sy).powi(2) <= r * r {
                inside += 1;
            }
        }
    }
    inside as f32 / 16.0
}

/// Rounds the corners of the card `rect` (in `dc`'s coordinates) by painting what lies outside a `radius` arc in
/// `outer`, the frame color, antialiased: an arc pixel blends `outer` with the color at its corner's innermost pixel
/// (r - 1, r - 1), which this never writes, so painting again gives the same result. A corner whose innermost pixel
/// is clipped out of `dc` (another window or DC owns that corner) is left alone.
/// `card`: the card's colour, where an item may lie over that innermost pixel; None reads it there.
pub unsafe fn paint_corners(dc: HDC, rect: &RECT, radius: i32, outer: u32, card: Option<u32>) {
    let r = radius.min((rect.right - rect.left) / 2).min((rect.bottom - rect.top) / 2);
    if r <= 0 {
        return;
    }
    // Each corner square goes through a 32-bit DIB (BitBlt out, blend, BitBlt back): GetPixel on a memory DC
    // returned other pixels' colors on the development machine.
    unsafe {
        let mem = CreateCompatibleDC(Some(dc));
        let header = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: r, biHeight: -r, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(Some(mem), &BITMAPINFO { bmiHeader: header, ..Default::default() }, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(mem);
            return;
        };
        let old = SelectObject(mem, bmp.into());
        let px = std::slice::from_raw_parts_mut(bits as *mut u32, (r * r) as usize);
        // DIB pixels are 0x00RRGGBB, a COLORREF 0x00BBGGRR; `blend` works on either as long as both match.
        let dib = |c: u32| (c & 0x00FF00) | (c & 0xFF) << 16 | (c >> 16) & 0xFF;
        let outer = dib(outer);
        for (right, bottom) in [(false, false), (true, false), (false, true), (true, true)] {
            let (left, top) = (if right { rect.right - r } else { rect.left }, if bottom { rect.bottom - r } else { rect.top });
            // Corner-local (x, y), (0, 0) the outermost pixel, to an index into the square.
            let at = |x: i32, y: i32| ((if bottom { r - 1 - y } else { y }) * r + if right { r - 1 - x } else { x }) as usize;
            let inner_at = (left + if right { 0 } else { r - 1 }, top + if bottom { 0 } else { r - 1 });
            if !PtVisible(dc, inner_at.0, inner_at.1).as_bool() {
                continue;
            }
            let _ = BitBlt(mem, 0, 0, r, r, Some(dc), left, top, SRCCOPY);
            let _ = GdiFlush();
            let inner = card.map_or(px[at(r - 1, r - 1)] & 0xFF_FFFF, dib);
            for y in 0..r {
                for x in 0..r {
                    let c = coverage(x, y, r);
                    if c < 1.0 {
                        px[at(x, y)] = blend(outer, inner, c);
                    }
                }
            }
            let _ = BitBlt(dc, left, top, r, r, Some(mem), 0, 0, SRCCOPY);
        }
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
    }
}

/// Corner radius of the content cards (the list, the Home page, the preview) at `dpi`.
pub fn card_radius(dpi: u32) -> i32 {
    10 * dpi as i32 / 96
}

/// Paints the corners of the card window `card` on `dc`, a DC of `owner` (the card itself, or a child of it such as
/// the list's header) in `owner`'s client coordinates. Call at the end of the owner's painting. `inner`: see `paint_corners`.
pub unsafe fn paint_card_corners(card: HWND, owner: HWND, dc: HDC, outer: u32, inner: Option<u32>) {
    unsafe {
        let mut wr = RECT::default();
        if GetWindowRect(card, &mut wr).is_err() {
            return;
        }
        let mut o = POINT::default();
        let _ = ClientToScreen(owner, &mut o);
        let rect = crate::rtl::screen_to_local(wr, o, crate::rtl::mirrored(owner));
        paint_corners(dc, &rect, card_radius(GetDpiForWindow(card)), outer, inner);
    }
}

/// After a card's own handling of `msg`: its scroll bars (non-client) may have been redrawn, square, so their
/// corners are painted again. A resize repaints the whole card, frame included, as the corners moved.
pub unsafe fn card_message(card: HWND, msg: u32, outer: u32) {
    unsafe {
        match msg {
            WM_SIZE => {
                let _ = RedrawWindow(Some(card), None, None, RDW_INVALIDATE | RDW_FRAME);
            }
            WM_NCPAINT | WM_VSCROLL | WM_HSCROLL | WM_MOUSEWHEEL | WM_MOUSEHWHEEL | WM_NCMOUSEMOVE | WM_NCMOUSELEAVE
            | WM_NCLBUTTONDOWN | WM_NCLBUTTONUP | WM_KEYDOWN => paint_frame_corners(card, card_radius(GetDpiForWindow(card)), outer),
            _ => {}
        }
    }
}

/// The corners of a card that fall in its non-client area (its scroll bars): call after the window's own
/// WM_NCPAINT, and after anything that redraws a scroll bar.
pub unsafe fn paint_frame_corners(hwnd: HWND, radius: i32, outer: u32) {
    unsafe {
        let (mut wr, mut cr) = (RECT::default(), RECT::default());
        if GetWindowRect(hwnd, &mut wr).is_err() || GetClientRect(hwnd, &mut cr).is_err() {
            return;
        }
        // The client area, in window coordinates, paints its own corners.
        let mut origin = POINT::default();
        let _ = ClientToScreen(hwnd, &mut origin);
        let dc = GetWindowDC(Some(hwnd));
        // A mirrored window DC's (0, 0) is the window's top-right corner.
        let rtl = crate::rtl::mirrored(hwnd);
        let corner = POINT { x: if rtl { wr.right } else { wr.left }, y: wr.top };
        let at = crate::rtl::screen_to_local(RECT { left: origin.x, top: origin.y, right: origin.x, bottom: origin.y }, corner, rtl);
        let (ox, oy) = (at.left, at.top);
        ExcludeClipRect(dc, ox, oy, ox + cr.right, oy + cr.bottom);
        paint_corners(dc, &RECT { left: 0, top: 0, right: wr.right - wr.left, bottom: wr.bottom - wr.top }, radius, outer, None);
        ReleaseDC(Some(hwnd), dc);
    }
}

/// Clips a child window to a rounded rectangle of its current size (a "card"); call again after each resize.
/// Jagged (a region has no partial pixels): only for windows that cannot paint their own corners (the embedded
/// Explorer view, the palette popup).
pub fn round_corners(hwnd: HWND, radius: i32) {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_ok() {
            // The region belongs to the window from here on.
            let rgn = CreateRoundRectRgn(0, 0, r.right - r.left + 1, r.bottom - r.top + 1, 2 * radius, 2 * radius);
            SetWindowRgn(hwnd, Some(rgn), true);
        }
    }
}

/// Windows' Settings > Accessibility > Text size in percent; 0 until first read.
static TEXT_SCALE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The text size (100 to 225 percent), read on first use and again by `refresh_text_scale`.
pub fn text_scale() -> u32 {
    match TEXT_SCALE.load(std::sync::atomic::Ordering::Relaxed) {
        0 => {
            refresh_text_scale();
            TEXT_SCALE.load(std::sync::atomic::Ordering::Relaxed)
        }
        s => s,
    }
}

/// Re-reads the text size (on WM_SETTINGCHANGE); true when it changed. `REXPLORER_TEXT_SCALE` (a percentage) stands
/// in for the Windows setting, so a test can lay the app out at 225 % without changing the user's settings; as
/// `@<file>` it is read from that file, so a test can change it while the app runs.
pub fn refresh_text_scale() -> bool {
    let forced = std::env::var("REXPLORER_TEXT_SCALE").ok().map(|v| match v.strip_prefix('@') {
        Some(file) => std::fs::read_to_string(file).unwrap_or_default(),
        None => v,
    });
    let forced = forced.and_then(|v| v.trim().parse().ok());
    let s = clamp_text_scale(forced.or_else(|| rexplorer_core::import_explorer::dword("Software\\Microsoft\\Accessibility", "TextScaleFactor")));
    TEXT_SCALE.swap(s, std::sync::atomic::Ordering::Relaxed) != s
}

/// The registry value, absent meaning 100 %; out-of-range values are clamped to what Settings offers.
fn clamp_text_scale(raw: Option<u32>) -> u32 {
    raw.unwrap_or(100).clamp(100, 225)
}

/// `dpi` grown by `pct` percent of text size.
fn scaled_dpi(dpi: u32, pct: u32) -> u32 {
    (dpi * pct + 50) / 100
}

/// `dpi` grown by the text size: pass it for fonts and for metrics that hold text (rows, bars, tiles, dialogs),
/// never for glyph or icon sizes.
pub fn text_dpi(dpi: u32) -> u32 {
    scaled_dpi(dpi, text_scale())
}

/// LOGFONT height of a `pt`-point font at `dpi` and `pct` percent text size.
fn font_height(pt: i32, dpi: u32, pct: u32) -> i32 {
    -muldiv(pt, scaled_dpi(dpi, pct) as i32, 72)
}

/// Section headers: the theme's face, semibold.
pub fn header_font(t: &Theme, dpi: u32, pt: i32) -> HFONT {
    let f = HSTRING::from(t.font.as_str());
    unsafe {
        CreateFontW(
            font_height(pt, dpi, text_scale()), 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET,
            FONT_OUTPUT_PRECISION(0), FONT_CLIP_PRECISION(0), CLEARTYPE_QUALITY, 0, PCWSTR(f.as_ptr()),
        )
    }
}

/// Rounded `a * b / c` (what MulDiv does; its feature is not enabled here).
pub fn muldiv(a: i32, b: i32, c: i32) -> i32 {
    ((a as i64 * b as i64 + c as i64 / 2) / c as i64) as i32
}

fn create_font(height: i32, face: &str) -> HFONT {
    let f = HSTRING::from(face);
    unsafe {
        CreateFontW(
            height, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0, DEFAULT_CHARSET,
            FONT_OUTPUT_PRECISION(0), FONT_CLIP_PRECISION(0), CLEARTYPE_QUALITY, 0,
            PCWSTR(f.as_ptr()),
        )
    }
}

/// True when GDI realizes `face` itself rather than substituting another face.
fn face_exists(face: &str) -> bool {
    unsafe {
        let font = create_font(-12, face);
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, font.into());
        let mut buf = [0u16; 64];
        let n = (GetTextFaceW(dc, Some(&mut buf)).max(1) - 1) as usize;
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(font.into());
        String::from_utf16_lossy(&buf[..n]).eq_ignore_ascii_case(face)
    }
}

fn first_existing(height: i32, primary: &str, fallback: &str) -> HFONT {
    create_font(height, if face_exists(primary) { primary } else { fallback })
}

pub fn ui_font(t: &Theme, dpi: u32) -> HFONT {
    let h = font_height(t.font_size, dpi, text_scale());
    let f = create_font(h, &t.font);
    if f.is_invalid() { create_font(h, "Segoe UI") } else { f }
}

/// (face, points, dpi, text size): what one `line` measure depends on.
type LineKey = (String, i32, u32, u32, bool);

thread_local! {
    /// The main window's UI font (face, points), set with its theme; `line` measures it.
    static LINE_FONT: std::cell::RefCell<(String, i32)> = std::cell::RefCell::new((Theme::light().font, Theme::light().font_size));
    /// `line` results by (face, points, dpi, text size).
    static LINES: std::cell::RefCell<Vec<(LineKey, i32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The theme whose UI font sizes the bars and rows (`line`, `band`): call when the main window's theme changes.
pub fn set_line_font(t: &Theme) {
    LINE_FONT.with(|f| *f.borrow_mut() = (t.font.clone(), t.font_size));
}

/// One line of the UI font at display `dpi` and the Windows text size, in physical px: its measured tmHeight.
/// Measured once per font, DPI and text size.
pub fn line(dpi: u32) -> i32 {
    let (face, pt) = LINE_FONT.with(|f| f.borrow().clone());
    measured_line(face, pt, dpi, false)
}

pub fn heading_line(dpi: u32) -> i32 {
    let (face, pt) = LINE_FONT.with(|f| f.borrow().clone());
    measured_line(face, (pt - 1).clamp(6, 72), dpi, true)
}

fn measured_line(face: String, pt: i32, dpi: u32, heading: bool) -> i32 {
    let key = (face, pt, dpi, text_scale(), heading);
    if let Some(h) = LINES.with(|l| l.borrow().iter().find(|(k, _)| *k == key).map(|(_, h)| *h)) {
        return h;
    }
    let t = Theme { font: key.0.clone(), font_size: pt, ..Theme::light() };
    let h = unsafe {
        let font = if heading { header_font(&t, dpi, pt) } else { ui_font(&t, dpi) };
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, font.into());
        let mut tm = TEXTMETRICW::default();
        let ok = GetTextMetricsW(dc, &mut tm).as_bool();
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(font.into());
        // A failed measure: the font's nominal height.
        if ok { tm.tmHeight } else { muldiv(pt, scaled_dpi(dpi, text_scale()) as i32, 72) * 4 / 3 }
    };
    LINES.with(|l| l.borrow_mut().push((key, h)));
    h
}

/// A band or control that holds one line of text: `min` px at 96 DPI, or the measured line plus `pad`, whichever
/// is taller, in physical px at `dpi`. Text size grows the line, not the whitespace around it.
pub fn band(min: i32, pad: i32, dpi: u32) -> i32 {
    muldiv(min, dpi as i32, 96).max(line(dpi) + muldiv(pad, dpi as i32, 96))
}

/// The command glyph size G (96-DPI px) at `pct` percent text size: 16, growing to 20 at 225 %.
pub fn glyph_px_at(pct: u32) -> i32 {
    (16.0 + 4.0 * (pct as f32 / 100.0 - 1.0) / 1.25).round().clamp(16.0, 20.0) as i32
}

/// G at the current text size; drop-down chevrons are 0.6 G (at least 10).
pub fn glyph_px() -> i32 {
    glyph_px_at(text_scale())
}

/// The drop-down chevron for glyph size `g`.
pub fn chevron_px(g: i32) -> i32 {
    ((g * 6 + 5) / 10).max(10)
}

pub fn icon_font(dpi: u32, px: i32) -> HFONT {
    first_existing(-muldiv(px, dpi as i32, 96), "Segoe Fluent Icons", "Segoe MDL2 Assets")
}

pub fn mono_font(dpi: u32, pt: i32) -> HFONT {
    first_existing(font_height(pt, dpi, text_scale()), "Cascadia Mono", "Consolas")
}

pub fn blend(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    (0..3).fold(0, |acc, i| {
        let (x, y) = (((a >> (8 * i)) & 0xFF) as f32, ((b >> (8 * i)) & 0xFF) as f32);
        acc | (((x + (y - x) * t).round() as u32) << (8 * i))
    })
}

/// The fill of an unselected item under the pointer; in a contrast theme unchanged (`hot_outline` shows it).
pub fn hover(t: &Theme) -> u32 {
    match stock(t) {
        Some(true) => rgb(0x363B43),
        Some(false) => rgb(0xE8EDF3),
        None if t.contrast.is_some() => t.background,
        None => blend(t.background, t.text, 0.08),
    }
}

/// The row tint of a folder compare's mark, `kind` 0 only here, 1 newer or older, 2 different or clash: the card's
/// colour moved a little toward green, blue or amber. None in a contrast theme, where the Compare column's text alone
/// carries the state.
pub fn compare_tint(t: &Theme, kind: u8) -> Option<u32> {
    // 0x00BBGGRR.
    const HUES: [u32; 3] = [0x0040_A040, 0x00D0_8030, 0x0020_A0E0];
    if t.contrast.is_some() {
        return None;
    }
    Some(blend(t.surface, *HUES.get(kind as usize)?, if t.dark { 0.24 } else { 0.16 }))
}

/// The fill of an unselected item held down.
pub fn pressed(t: &Theme) -> u32 {
    match stock(t) {
        Some(true) => rgb(0x404751),
        Some(false) => rgb(0xDCE3EC),
        None if t.contrast.is_some() => t.selection,
        None => blend(t.background, t.text, 0.14),
    }
}

/// The fill of a selected item: at rest, under the pointer, held down. HIGHLIGHT for all three in a contrast theme.
pub fn selected(t: &Theme, hot: bool, down: bool) -> u32 {
    match (stock(t), down, hot) {
        (_, false, false) => t.selection,
        (Some(true), true, _) => rgb(0x315573),
        (Some(true), ..) => rgb(0x2A4B67),
        (Some(false), true, _) => rgb(0xBAD9FC),
        (Some(false), ..) => rgb(0xC9E2FF),
        (None, ..) if t.contrast.is_some() => t.selection,
        (None, down, _) => blend(t.selection, t.accent, if down { 0.20 } else { 0.10 }),
    }
}

/// The fill of a selected item while its window is not the active one.
pub fn selected_inactive(t: &Theme) -> u32 {
    match stock(t) {
        Some(true) => rgb(0x303D4B),
        Some(false) => rgb(0xDFE7F1),
        None if t.contrast.is_some() => t.selection,
        None => blend(t.selection, t.surface, 0.45),
    }
}

/// Which built-in palette `t` shows unchanged (Some(dark)), or None for a person's own colors.
fn stock(t: &Theme) -> Option<bool> {
    let same = |b: &Theme| {
        [t.background, t.surface, t.text, t.secondary_text, t.accent, t.selection] == [b.background, b.surface, b.text, b.secondary_text, b.accent, b.selection]
    };
    if t.contrast.is_some() {
        None
    } else if same(&Theme::light()) {
        Some(false)
    } else if same(&Theme::dark()) {
        Some(true)
    } else {
        None
    }
}

/// A COLORREF from the design table's #RRGGBB.
const fn rgb(v: u32) -> u32 {
    (v & 0xFF) << 16 | (v & 0xFF00) | (v >> 16) & 0xFF
}

/// WCAG relative luminance of a COLORREF.
fn luminance(c: u32) -> f32 {
    let ch = |i: u32| {
        let v = ((c >> (8 * i)) & 0xFF) as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * ch(0) + 0.7152 * ch(1) + 0.0722 * ch(2)
}

/// WCAG contrast ratio of two COLORREFs (1 to 21).
pub fn contrast_ratio(a: u32, b: u32) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Black or white, whichever reads better on `fill`.
fn black_or_white(fill: u32) -> u32 {
    if contrast_ratio(0xFF_FFFF, fill) >= contrast_ratio(0, fill) { 0xFF_FFFF } else { 0 }
}

/// Outline of text fields and secondary buttons: WINDOWTEXT in a contrast theme, the secondary text in a custom one.
pub fn field_edge(t: &Theme) -> u32 {
    match stock(t) {
        Some(false) => rgb(0x687789),
        Some(true) => rgb(0x8996A6),
        None => t.secondary_text,
    }
}

/// Ink of controls that cannot be used now (inactive toolbar commands and their labels); GRAYTEXT in a contrast
/// theme. Never for descriptive text.
pub fn disabled_ink(t: &Theme) -> u32 {
    match (t.contrast, stock(t)) {
        (Some(c), _) => c.gray,
        (None, Some(false)) => rgb(0x939EAC),
        (None, Some(true)) => rgb(0x777F89),
        (None, None) => blend(t.background, t.secondary_text, 0.70),
    }
}

/// Label and check mark on an accent fill (primary buttons, ticked boxes); HIGHLIGHTTEXT in a contrast theme.
pub fn on_accent(t: &Theme) -> u32 {
    match (t.contrast, stock(t)) {
        (Some(c), _) => c.highlight_text,
        (None, Some(false)) => 0xFF_FFFF,
        (None, Some(true)) => rgb(0x0F2338),
        (None, None) => black_or_white(t.accent),
    }
}

/// The primary (accent) fill, under the pointer or held down: 8 % then 16 % away from its label.
pub fn primary_fill(t: &Theme, hot: bool, pressed: bool) -> u32 {
    if t.contrast.is_some() {
        return if pressed { t.selection } else { t.accent };
    }
    match (stock(t), hot || pressed, pressed) {
        (_, false, _) => t.accent,
        (Some(false), _, true) => rgb(0x004889),
        (Some(false), _, false) => rgb(0x00539F),
        (Some(true), _, true) => rgb(0x48A6EB),
        (Some(true), _, false) => rgb(0x7EC7FF),
        (None, _, p) => blend(t.accent, 0xFF_FFFF - on_accent(t), if p { 0.16 } else { 0.08 }),
    }
}

/// The keyboard focus stroke on `fill`: the accent where it shows (3:1), else the text, else black or white. In a
/// contrast theme WINDOWTEXT, or HIGHLIGHTTEXT on a selection.
pub fn focus_color(t: &Theme, fill: u32) -> u32 {
    if let Some(c) = t.contrast {
        return if fill == t.selection { c.highlight_text } else { t.text };
    }
    [t.accent, t.text].into_iter().find(|&c| contrast_ratio(c, fill) >= 3.0).unwrap_or_else(|| black_or_white(fill))
}

/// The shared keyboard focus ring: a 2 px stroke inside `r`, 2 px in from its edge, corners `radius` - 2, in
/// `focus_color` on `fill`. Paint it last.
pub unsafe fn focus_ring(dc: HDC, r: &RECT, t: &Theme, fill: u32, radius: i32, dpi: u32) {
    let (w, inset) = ((2 * dpi as i32 / 96).max(1), 2 * dpi as i32 / 96);
    let inner = RECT { left: r.left + inset, top: r.top + inset, right: r.right - inset, bottom: r.bottom - inset };
    unsafe { outline_round(dc, &inner, focus_color(t, fill), (radius - inset).max(0), w) };
}

/// The selected-row marker: an accent stripe 3 px wide from `left`, centred between `top` and `bottom`, at least 12
/// px tall and 10 px shorter than the row; HIGHLIGHTTEXT on the selection in a contrast theme.
pub unsafe fn selection_mark(dc: HDC, left: i32, top: i32, bottom: i32, t: &Theme, dpi: u32) {
    let s = |v: i32| muldiv(v, dpi as i32, 96);
    let h = s(12).max(bottom - top - s(10)).min(bottom - top);
    let y = top + (bottom - top - h) / 2;
    unsafe { fill_round(dc, &RECT { left, top: y, right: left + s(3).max(2), bottom: y + h }, on_selection(t, t.accent), s(3) / 2) };
}

/// A dialog's text field: a 1 px field edge around `field`, 2 px in the focus colour while the keyboard focus is in a
/// window inside it (its Edit). `fill` is the field's own colour.
pub unsafe fn field_outline(dc: HDC, owner: HWND, field: &RECT, t: &Theme, fill: u32, radius: i32, dpi: u32) {
    let edge = RECT { right: field.right - 1, bottom: field.bottom - 1, ..*field };
    let focused = unsafe {
        let mut r = RECT::default();
        let f = windows::Win32::UI::Input::KeyboardAndMouse::GetFocus();
        !f.is_invalid() && IsChild(owner, f).as_bool() && GetWindowRect(f, &mut r).is_ok() && {
            let _ = MapWindowPoints(None, Some(owner), std::slice::from_raw_parts_mut(&mut r as *mut RECT as *mut POINT, 2));
            let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
            cx > field.left.min(field.right) && cx < field.right.max(field.left) && cy > field.top && cy < field.bottom
        }
    };
    unsafe {
        if focused {
            outline_round(dc, &edge, focus_color(t, fill), radius, (2 * dpi as i32 / 96).max(1));
        } else {
            outline_round(dc, &edge, field_edge(t), radius, 1);
        }
    }
}

/// `base` as the user sees it: while a Windows contrast theme is on, the system colors replace the palette.
/// `sys` is the color lookup (`sys_color`, or a fake in tests); it is never called when `high_contrast` is false.
pub fn effective_theme(base: &Theme, high_contrast: bool, sys: impl Fn(SYS_COLOR_INDEX) -> u32) -> Theme {
    let mut t = base.clone();
    if !high_contrast {
        return t;
    }
    // secondary_text is WINDOWTEXT on purpose: GRAYTEXT is for disabled text only.
    (t.background, t.surface) = (sys(COLOR_WINDOW), sys(COLOR_WINDOW));
    (t.text, t.secondary_text, t.border) = (sys(COLOR_WINDOWTEXT), sys(COLOR_WINDOWTEXT), sys(COLOR_WINDOWTEXT));
    (t.accent, t.selection) = (sys(COLOR_HIGHLIGHT), sys(COLOR_HIGHLIGHT));
    (t.dark, t.mica) = (false, false);
    t.contrast = Some(Contrast {
        highlight_text: sys(COLOR_HIGHLIGHTTEXT),
        hot: sys(COLOR_HOTLIGHT),
        gray: sys(COLOR_GRAYTEXT),
        button_face: sys(COLOR_BTNFACE),
        button_text: sys(COLOR_BTNTEXT),
    });
    t
}

/// True while Windows has a contrast theme on (or `REXPLORER_HIGH_CONTRAST=1`, which the smoke checks use, as no test
/// may change the Windows setting).
pub fn high_contrast_on() -> bool {
    if std::env::var_os("REXPLORER_HIGH_CONTRAST").is_some_and(|v| v == "1") {
        return true;
    }
    let mut hc = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, Some(&mut hc as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) }
        .is_ok()
        && hc.dwFlags.0 & HCF_HIGHCONTRASTON.0 != 0
}

/// The real system color lookup.
pub fn sys_color(i: SYS_COLOR_INDEX) -> u32 {
    unsafe { GetSysColor(i) }
}

/// Messages that mean the system colors or the contrast theme may have changed.
pub fn is_color_change(msg: u32, wparam: usize, setting: Option<&str>) -> bool {
    match msg {
        WM_SYSCOLORCHANGE | WM_THEMECHANGED => true,
        WM_SETTINGCHANGE => wparam == SPI_SETHIGHCONTRAST.0 as usize || setting == Some("ImmersiveColorSet"),
        _ => false,
    }
}

/// Text or glyph color on a `t.selection` / `t.accent` fill: HIGHLIGHTTEXT in a contrast theme, else `color`.
pub fn on_selection(t: &Theme, color: u32) -> u32 {
    t.contrast.map_or(color, |c| c.highlight_text)
}

/// Outlines `r` (same right/bottom +1 convention as `fill_round`) with a `width`-px pen drawn inside `r`, corners rounded by `radius`.
pub unsafe fn outline_round(dc: HDC, r: &RECT, color: u32, radius: i32, width: i32) {
    unsafe {
        let pen = CreatePen(PS_INSIDEFRAME, width, COLORREF(color));
        let (ob, op) = (SelectObject(dc, GetStockObject(NULL_BRUSH)), SelectObject(dc, pen.into()));
        let _ = RoundRect(dc, r.left, r.top, r.right + 1, r.bottom + 1, 2 * radius, 2 * radius);
        SelectObject(dc, ob);
        SelectObject(dc, op);
        let _ = DeleteObject(pen.into());
    }
}

/// Hover by shape in a contrast theme: call right after a hover `fill_round`. Nothing in normal themes.
pub unsafe fn hot_outline(dc: HDC, r: &RECT, t: &Theme, radius: i32, dpi: u32) {
    if let Some(c) = t.contrast {
        unsafe { outline_round(dc, r, c.hot, radius, (dpi as i32 / 96).max(1)) };
    }
}

/// A push button in system colors: face (selection when pressed), 1 px outline, focus rectangle. Returns the label
/// color, or None (nothing drawn) outside a contrast theme.
pub unsafe fn contrast_button(dc: HDC, r: &RECT, t: &Theme, pressed: bool, focused: bool, disabled: bool, radius: i32) -> Option<u32> {
    let c = t.contrast?;
    let edge = if disabled { c.gray } else { c.button_text };
    unsafe {
        fill_round(dc, r, if pressed { t.selection } else { c.button_face }, radius);
        outline_round(dc, r, edge, radius, 1);
        if focused {
            let _ = DrawFocusRect(dc, &RECT { left: r.left + 3, top: r.top + 3, right: r.right - 3, bottom: r.bottom - 3 });
        }
    }
    Some(if disabled { c.gray } else if pressed { c.highlight_text } else { c.button_text })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pump() {
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }

    #[test]
    fn a_menu_with_a_blank_half_is_unpainted() {
        assert!(half_blank(&[7; 6]) && half_blank(&[7, 7, 7, 1, 2, 3]) && half_blank(&[1, 2, 3, 0xFF00_0007, 7, 7]));
        assert!(!half_blank(&[7, 7, 1, 7, 2, 7]));
    }

    fn face_of(f: HFONT) -> String {
        unsafe {
            let mut lf = LOGFONTW::default();
            let n = GetObjectW(f.into(), size_of::<LOGFONTW>() as i32, Some(&mut lf as *mut _ as *mut _));
            assert!(n > 0, "GetObjectW failed");
            let len = lf.lfFaceName.iter().position(|&c| c == 0).unwrap_or(32);
            String::from_utf16_lossy(&lf.lfFaceName[..len])
        }
    }

    /// 0x0010_0000 + index: every system color distinct and recognizable.
    fn fake(i: SYS_COLOR_INDEX) -> u32 {
        0x0010_0000 + i.0 as u32
    }

    /// A contrast theme from a white-on-black style lookup; BTNFACE, BTNTEXT and GRAYTEXT distinct. Colors are
    /// R == B so the DIB (0x00RRGGBB) and COLORREF (0x00BBGGRR) orders agree.
    pub(crate) fn contrast_theme(base: Theme) -> Theme {
        effective_theme(&base, true, |i| match i {
            COLOR_WINDOW | COLOR_HIGHLIGHTTEXT => 0xFFFFFF,
            COLOR_WINDOWTEXT => 0x000000,
            COLOR_HIGHLIGHT => 0xA000A0,
            COLOR_BTNFACE => 0xC0C0C0,
            COLOR_BTNTEXT => 0x101010,
            COLOR_GRAYTEXT => 0x808080,
            _ => 0x0000FF,
        })
    }

    /// Runs `f` on a 40x40 32-bit DIB filled 0x2060A0, then hands it the pixel reader.
    fn on_dib(f: impl FnOnce(HDC, &dyn Fn(usize, usize) -> u32)) {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: 40, biHeight: -40, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            let old = SelectObject(dc, bmp.into());
            let brush = CreateSolidBrush(COLORREF(0x2060A0));
            FillRect(dc, &RECT { left: 0, top: 0, right: 40, bottom: 40 }, brush);
            let px = std::slice::from_raw_parts(bits as *const u32, 1600);
            f(dc, &|x, y| { let _ = GdiFlush(); px[y * 40 + x] & 0xFF_FFFF });
            SelectObject(dc, old);
            let _ = DeleteObject(brush.into());
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(dc);
        }
    }

    #[test]
    fn empty_text_draws_nothing_and_measures_zero_wide() {
        // The breadcrumb and group headers draw names that can be empty, with DT_END_ELLIPSIS (a Home start crashed).
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut r = RECT { left: 10, top: 0, right: 200, bottom: 20 };
            draw_text(dc, "", &mut r, DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
            assert_eq!(r, RECT { left: 10, top: 0, right: 200, bottom: 20 }, "nothing drawn, rect untouched");
            draw_text(dc, "", &mut r, DT_SINGLELINE | DT_CALCRECT);
            assert_eq!(r.right, r.left, "an empty text measures zero wide");
            let mut m = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            draw_text(dc, "abc", &mut m, DT_SINGLELINE | DT_CALCRECT);
            assert!(m.right > 0, "a real text still measures");
            let _ = DeleteDC(dc);
        }
    }

    #[test]
    fn effective_theme_off_returns_base() {
        assert_eq!(effective_theme(&Theme::dark(), false, |_| panic!("read")), Theme::dark());
    }

    #[test]
    fn effective_theme_maps_system_colors() {
        let base = Theme { icon_theme: Some("x".into()), font: "F".into(), font_size: 13, ..Theme::dark() };
        let t = effective_theme(&base, true, fake);
        assert_eq!((t.background, t.surface), (fake(COLOR_WINDOW), fake(COLOR_WINDOW)));
        assert_eq!((t.text, t.secondary_text, t.border), (fake(COLOR_WINDOWTEXT), fake(COLOR_WINDOWTEXT), fake(COLOR_WINDOWTEXT)));
        assert_eq!((t.accent, t.selection), (fake(COLOR_HIGHLIGHT), fake(COLOR_HIGHLIGHT)));
        assert_eq!(
            t.contrast,
            Some(Contrast { highlight_text: fake(COLOR_HIGHLIGHTTEXT), hot: fake(COLOR_HOTLIGHT), gray: fake(COLOR_GRAYTEXT), button_face: fake(COLOR_BTNFACE), button_text: fake(COLOR_BTNTEXT) })
        );
        assert!(!t.dark && !t.mica);
        assert_eq!((&t.name, &t.icon_theme, &t.font, t.font_size), (&base.name, &base.icon_theme, &base.font, base.font_size));
    }

    #[test]
    fn effective_theme_ignores_base_palette() {
        let lookups: [fn(SYS_COLOR_INDEX) -> u32; 2] = [
            |i| if i == COLOR_WINDOW { 0xFFFFFF } else if i == COLOR_WINDOWTEXT { 0 } else { 0x0000FF },
            |i| if i == COLOR_WINDOW { 0 } else if i == COLOR_WINDOWTEXT { 0xFFFFFF } else { 0x0000FF },
        ];
        for sys in lookups {
            let (a, b) = (effective_theme(&Theme::light(), true, sys), effective_theme(&Theme::dark(), true, sys));
            assert_eq!(
                [a.background, a.surface, a.text, a.secondary_text, a.accent, a.selection, a.border],
                [b.background, b.surface, b.text, b.secondary_text, b.accent, b.selection, b.border]
            );
            assert_eq!(a.contrast, b.contrast);
            assert!(!a.dark && !b.dark);
        }
    }

    #[test]
    fn hover_pressed_in_contrast() {
        let c = contrast_theme(Theme::dark());
        assert_eq!((hover(&c), pressed(&c)), (c.background, c.selection));
        assert_eq!([selected(&c, false, false), selected(&c, true, false), selected(&c, true, true), selected_inactive(&c)], [c.selection; 4]);
        // A person's own colors keep the blends.
        let own = Theme { accent: rgb(0x8A2BE2), ..Theme::light() };
        assert_eq!((hover(&own), pressed(&own)), (blend(own.background, own.text, 0.08), blend(own.background, own.text, 0.14)));
        assert_eq!((selected(&own, true, false), selected(&own, true, true)), (blend(own.selection, own.accent, 0.10), blend(own.selection, own.accent, 0.20)));
        assert_eq!(selected_inactive(&own), blend(own.selection, own.surface, 0.45));
    }

    #[test]
    fn roles_follow_the_design_table() {
        let own = Theme { selection: 0x20_60_20, ..Theme::dark() };
        assert_eq!(selected_inactive(&own), blend(own.selection, own.surface, 0.45), "a person's own selection never turns the stock blue");
        let (l, d) = (Theme::light(), Theme::dark());
        assert_eq!([field_edge(&l), disabled_ink(&l), on_accent(&l)], [rgb(0x687789), rgb(0x939EAC), 0xFF_FFFF]);
        assert_eq!([field_edge(&d), disabled_ink(&d), on_accent(&d)], [rgb(0x8996A6), rgb(0x777F89), rgb(0x0F2338)]);
        assert_eq!([primary_fill(&l, false, false), primary_fill(&l, true, false), primary_fill(&l, true, true)], [l.accent, rgb(0x00539F), rgb(0x004889)]);
        assert_eq!([primary_fill(&d, false, false), primary_fill(&d, true, false), primary_fill(&d, false, true)], [d.accent, rgb(0x7EC7FF), rgb(0x48A6EB)]);
        assert_eq!((hover(&l), pressed(&l), hover(&d), pressed(&d)), (rgb(0xE8EDF3), rgb(0xDCE3EC), rgb(0x363B43), rgb(0x404751)));
        assert_eq!([selected(&l, false, false), selected(&l, true, false), selected(&l, true, true), selected_inactive(&l)], [0xD9EAFF, 0xC9E2FF, 0xBAD9FC, 0xDFE7F1].map(rgb));
        assert_eq!([selected(&d, false, false), selected(&d, true, false), selected(&d, true, true), selected_inactive(&d)], [0x233E57, 0x2A4B67, 0x315573, 0x303D4B].map(rgb));
        // The spec's checked pairs, rounded down to two places.
        let at_least = |a: u32, b: u32, min: f32| assert!(contrast_ratio(a, b) >= min, "{a:06X} on {b:06X}: {}", contrast_ratio(a, b));
        for t in [&l, &d] {
            at_least(t.secondary_text, t.surface, 6.1);
            at_least(t.secondary_text, t.selection, 5.0);
            at_least(focus_color(t, t.selection), t.selection, 5.1);
            at_least(focus_color(t, selected(t, true, true)), selected(t, true, true), 3.0);
            at_least(field_edge(t), t.surface, 4.5);
            at_least(on_accent(t), t.accent, 6.0);
            at_least(on_accent(t), primary_fill(t, true, true), 6.0);
            assert_eq!(focus_color(t, t.surface), t.accent);
        }
    }

    #[test]
    fn roles_of_a_persons_own_colors() {
        // A yellow accent: black labels, primary fills step toward white; the accent fails 3:1 on white, so focus
        // takes the text.
        let t = Theme { accent: rgb(0xFFD700), background: rgb(0xFAFAFA), secondary_text: rgb(0x707070), ..Theme::light() };
        assert_eq!(on_accent(&t), 0);
        assert_eq!(primary_fill(&t, true, false), blend(t.accent, 0xFF_FFFF, 0.08));
        assert_eq!(primary_fill(&t, false, true), blend(t.accent, 0xFF_FFFF, 0.16));
        assert_eq!(field_edge(&t), t.secondary_text);
        assert_eq!(disabled_ink(&t), blend(t.background, t.secondary_text, 0.70));
        assert_eq!(focus_color(&t, 0xFF_FFFF), t.text);
        // Accent and text both unreadable on the fill: black or white.
        let flat = Theme { accent: rgb(0x808080), text: rgb(0x808080), ..Theme::light() };
        assert_eq!(focus_color(&flat, rgb(0x808080)), 0);
        // A navy accent takes white labels that step toward black.
        let navy = Theme { accent: rgb(0x102060), ..Theme::light() };
        assert_eq!((on_accent(&navy), primary_fill(&navy, true, false)), (0xFF_FFFF, blend(navy.accent, 0, 0.08)));
    }

    #[test]
    fn roles_in_contrast_are_system_colors() {
        let t = contrast_theme(Theme::dark());
        let c = t.contrast.unwrap();
        assert_eq!([field_edge(&t), disabled_ink(&t), on_accent(&t)], [t.secondary_text, c.gray, c.highlight_text]);
        assert_eq!([primary_fill(&t, true, false), primary_fill(&t, false, true)], [t.accent, t.selection]);
        assert_eq!([focus_color(&t, t.surface), focus_color(&t, t.selection)], [t.text, c.highlight_text]);
    }

    #[test]
    fn focus_ring_is_two_pixels_two_in() {
        on_dib(|dc, at| unsafe {
            focus_ring(dc, &RECT { left: 4, top: 4, right: 36, bottom: 36 }, &Theme::light(), 0xFF_FFFF, 6, 96);
            let a = Theme::light().accent;
            let dib = (a & 0xFF) << 16 | (a & 0xFF00) | (a >> 16) & 0xFF;
            assert_eq!((at(20, 6), at(20, 7)), (dib, dib), "2 px stroke from 2 px in");
            assert_eq!((at(20, 5), at(20, 8), at(20, 20)), (0xA06020, 0xA06020, 0xA06020), "nothing else");
        });
    }

    /// Every pixel of a 40x40 DIB after `f`.
    fn pixels(f: impl FnOnce(HDC)) -> Vec<u32> {
        let mut out = Vec::new();
        on_dib(|dc, at| {
            f(dc);
            out = (0..1600).map(|i| at(i % 40, i / 40)).collect();
        });
        out
    }

    #[test]
    fn an_item_ring_lies_on_the_edge_of_its_fill() {
        let (t, parent) = (Theme::light(), 0x2060A0);
        let dib = |c: u32| (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16) & 0xFF;
        let (bg, fill, accent) = (dib(parent), dib(t.selection), dib(t.accent));
        let r = RECT { left: 3, top: 5, right: 37, bottom: 35 };
        for dpi in [96, 120, 144, 192] {
            let (k, w) = (muldiv(6, dpi, 96), muldiv(2, dpi, 96) as usize);
            let filled = pixels(|dc| unsafe { item_fill(dc, &r, &t, parent, t.selection, k) });
            let at = |px: &[u32], x: usize, y: usize| px[y * 40 + x];
            assert_eq!([at(&filled, 3, 20), at(&filled, 36, 20), at(&filled, 20, 5), at(&filled, 20, 34)], [fill; 4], "the fill reaches its bounds");
            assert_eq!([at(&filled, 2, 20), at(&filled, 37, 20), at(&filled, 20, 4), at(&filled, 20, 35)], [bg; 4], "and stops there");
            let ringed = pixels(|dc| unsafe {
                item_fill(dc, &r, &t, parent, t.selection, k);
                item_ring(dc, &r, &t, parent, t.selection, k, dpi as u32);
            });
            for i in 0..w {
                assert_eq!([at(&ringed, 3 + i, 20), at(&ringed, 36 - i, 20), at(&ringed, 20, 5 + i), at(&ringed, 20, 34 - i)], [accent; 4], "stroke px {i} at {dpi} DPI");
            }
            assert_eq!([at(&ringed, 3 + w, 20), at(&ringed, 36 - w, 20), at(&ringed, 20, 5 + w), at(&ringed, 20, 34 - w)], [fill; 4], "no halo, no second stroke");
            for y in 0..40 {
                for x in 0..40 {
                    // Mirrored about the rectangle's center: x 3..=36, y 5..=34.
                    let (mx, my) = (39usize.wrapping_sub(x), 39usize.wrapping_sub(y));
                    assert_eq!(at(&ringed, x, y), at(&ringed, mx, my), "the corners match at ({x}, {y})");
                    if at(&filled, x, y) == bg {
                        assert_eq!(at(&ringed, x, y), bg, "the ring adds nothing outside the fill, ({x}, {y})");
                    }
                }
            }
            let twice = pixels(|dc| unsafe {
                for _ in 0..2 {
                    item_fill(dc, &r, &t, parent, t.selection, k);
                    item_ring(dc, &r, &t, parent, t.selection, k, dpi as u32);
                }
            });
            assert!(ringed == twice, "painting again changes nothing");
        }
    }

    #[test]
    fn an_item_ring_leaves_the_content_alone() {
        // The item's inside holds something else by the time the ring goes on: a picture, a name.
        let t = Theme::dark();
        let r = RECT { left: 4, top: 4, right: 36, bottom: 36 };
        let content = |dc: HDC| unsafe { span(dc, RECT { left: 4, top: 4, right: 36, bottom: 36 }, 0x00FF00) };
        let px = pixels(|dc| unsafe {
            content(dc);
            item_ring(dc, &r, &t, t.surface, t.selection, 8, 96);
        });
        assert_eq!([px[20 * 40 + 20], px[7 * 40 + 20], px[8 * 40 + 8]], [0x00FF00; 3], "inside the ring");
        assert_eq!(px[4 * 40 + 4], 0x00FF00, "the pixel outside the arc is the parent's, painted before");
    }

    #[test]
    fn shapes_in_contrast_blend_nothing() {
        let t = contrast_theme(Theme::dark());
        let r = RECT { left: 4, top: 4, right: 36, bottom: 36 };
        let px = pixels(|dc| unsafe {
            item_fill(dc, &r, &t, 0x2060A0, t.selection, 8);
            item_ring(dc, &r, &t, 0x2060A0, t.selection, 8, 96);
        });
        let allowed = [0xA06020, t.selection, t.contrast.unwrap().highlight_text];
        assert!(px.iter().all(|c| allowed.contains(c)), "only the parent, HIGHLIGHT and HIGHLIGHTTEXT");
        assert_eq!([px[4 * 40 + 20], px[5 * 40 + 20], px[7 * 40 + 20]], [t.selection, allowed[2], t.selection], "the ring has the selection on both sides");
    }

    #[test]
    fn a_mirrored_dc_gets_the_same_shape() {
        let t = Theme::light();
        let draw = |dc: HDC| unsafe {
            let r = RECT { left: 3, top: 5, right: 30, bottom: 35 };
            item_fill(dc, &r, &t, 0x2060A0, t.selection, 7);
            item_ring(dc, &r, &t, 0x2060A0, t.selection, 7, 96);
        };
        let plain = pixels(draw);
        let mirrored = pixels(|dc| unsafe {
            SetLayout(dc, LAYOUT_RTL);
            draw(dc);
            SetLayout(dc, DC_LAYOUT(0));
        });
        let flipped: Vec<u32> = (0..1600).map(|i| mirrored[i / 40 * 40 + 39 - i % 40]).collect();
        assert!(plain == flipped, "the same pixels, counted from the right");
    }

    #[test]
    fn on_selection_only_in_contrast() {
        assert_eq!(on_selection(&Theme::light(), 0x123456), 0x123456);
        let c = contrast_theme(Theme::light());
        assert_eq!(on_selection(&c, 0x123456), c.contrast.unwrap().highlight_text);
    }

    #[test]
    fn color_change_messages() {
        let hc = SPI_SETHIGHCONTRAST.0 as usize;
        assert!(is_color_change(WM_SYSCOLORCHANGE, 0, None));
        assert!(is_color_change(WM_THEMECHANGED, 0, None));
        assert!(is_color_change(WM_SETTINGCHANGE, hc, None));
        assert!(is_color_change(WM_SETTINGCHANGE, 0, Some("ImmersiveColorSet")));
        assert!(!is_color_change(WM_SETTINGCHANGE, 0, Some("intl")));
        assert!(!is_color_change(WM_SETTINGCHANGE, SPI_SETWORKAREA.0 as usize, None));
        assert!(!is_color_change(WM_SIZE, 0, None));
    }

    #[test]
    fn outline_round_draws_the_edge_only() {
        on_dib(|dc, at| unsafe {
            outline_round(dc, &RECT { left: 4, top: 4, right: 36, bottom: 36 }, 0, 6, 1);
            assert_eq!(at(20, 4), 0, "the edge");
            assert_eq!((at(20, 20), at(1, 1)), (0xA06020, 0xA06020), "inside and outside untouched");
            hot_outline(dc, &RECT { left: 8, top: 8, right: 32, bottom: 32 }, &Theme::light(), 4, 96);
            assert_eq!(at(20, 8), 0xA06020, "no hot outline in a normal theme");
        });
    }

    #[test]
    fn contrast_button_draws_system_colors() {
        let t = contrast_theme(Theme::light());
        let c = t.contrast.unwrap();
        let rc = RECT { left: 4, top: 4, right: 36, bottom: 36 };
        on_dib(|dc, at| unsafe {
            assert_eq!(contrast_button(dc, &rc, &t, false, false, false, 4), Some(c.button_text));
            assert_eq!((at(20, 20), at(20, 4)), (c.button_face, c.button_text));
        });
        on_dib(|dc, at| unsafe {
            assert_eq!(contrast_button(dc, &rc, &t, true, false, false, 4), Some(c.highlight_text));
            assert_eq!(at(20, 20), t.selection);
        });
        on_dib(|dc, at| unsafe {
            assert_eq!(contrast_button(dc, &rc, &t, false, false, true, 4), Some(c.gray));
            assert_eq!(at(20, 4), c.gray);
        });
        on_dib(|dc, at| unsafe {
            assert_eq!(contrast_button(dc, &rc, &Theme::light(), false, true, false, 4), None);
            assert_eq!((at(20, 20), at(20, 4)), (0xA06020, 0xA06020));
        });
    }

    #[test]
    fn text_scale_reads_and_clamps() {
        assert_eq!(clamp_text_scale(None), 100, "no value: 100 %");
        assert_eq!([50, 100, 150, 200, 225, 300].map(|v| clamp_text_scale(Some(v))), [100, 100, 150, 200, 225, 225]);
    }

    #[test]
    fn text_scale_grows_fonts_and_metrics() {
        // A 9 pt font at 96 DPI and text size 100 / 150 / 200 / 225 %.
        assert_eq!([100, 150, 200, 225].map(|p| font_height(9, 96, p)), [-12, -18, -24, -27]);
        // A 44 px bar, scaled the way ui::layout does with text_dpi.
        assert_eq!([100, 150, 200, 225].map(|p| 44 * scaled_dpi(96, p) as i32 / 96), [44, 66, 88, 99]);
        // Text size on top of display scaling multiplies.
        assert_eq!(scaled_dpi(144, 150), 216);
        assert_eq!(font_height(9, 240, 225), -68);
    }

    #[test]
    fn display_scaling_100_to_250() {
        let dpis = [96, 120, 144, 168, 192, 240];
        assert_eq!(dpis.map(|d| scaled_dpi(d, 100)), dpis, "100 % text size leaves the DPI alone");
        assert_eq!(dpis.map(|d| font_height(9, d, 100)), [-12, -15, -18, -21, -24, -30]);
        assert_eq!(dpis.map(card_radius), [10, 12, 15, 17, 20, 25]);
    }

    #[test]
    fn compare_tints_differ_and_none_in_contrast() {
        let light = Theme::light();
        let tints: Vec<u32> = (0..3).filter_map(|k| compare_tint(&light, k)).collect();
        assert_eq!(tints.len(), 3);
        assert!(tints.iter().all(|&c| c != light.surface) && tints[0] != tints[1] && tints[1] != tints[2]);
        assert_eq!(compare_tint(&light, 3), None);
        let contrast = effective_theme(&light, true, |_| 0x00FF_FFFF);
        assert!((0..3).all(|k| compare_tint(&contrast, k).is_none()));
    }

    #[test]
    fn blend_endpoints_and_mid() {
        assert_eq!(blend(0x102030, 0xF0E0D0, 0.0), 0x102030);
        assert_eq!(blend(0x102030, 0xF0E0D0, 1.0), 0xF0E0D0);
        assert_eq!(blend(0x000000, 0xFEFEFE, 0.5), 0x7F7F7F);
        assert_eq!(blend(0x000000, 0xFFFFFF, 2.0), 0xFFFFFF);
    }

    #[test]
    fn corner_coverage() {
        let r = 10;
        assert_eq!(coverage(r - 1, r - 1, r), 1.0, "next to the center: all card");
        assert_eq!(coverage(0, 0, r), 0.0, "the far corner: all frame");
        let arc = coverage(3, 2, r);
        assert!(arc > 0.0 && arc < 1.0, "the arc crosses pixel (3, 2): {arc}");
        assert_eq!(coverage(0, r - 1, r), coverage(r - 1, 0, r), "symmetric");
    }

    #[test]
    fn painted_corners_blend_and_repaint_the_same() {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: 40, biHeight: -40, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            let old = SelectObject(dc, bmp.into());
            let rc = RECT { left: 0, top: 0, right: 40, bottom: 40 };
            let surface = CreateSolidBrush(COLORREF(0x2060A0));
            FillRect(dc, &rc, surface);
            // Read the bitmap's memory (0x00RRGGBB), not GetPixel.
            let px = std::slice::from_raw_parts(bits as *const u32, 1600);
            let at = |x: usize, y: usize| { let _ = GdiFlush(); px[y * 40 + x] & 0xFF_FFFF };
            paint_corners(dc, &rc, 10, 0x000000, None);
            let first: Vec<u32> = (0..40).flat_map(|y| (0..40).map(move |x| (x, y))).map(|(x, y)| at(x, y)).collect();
            assert_eq!((at(0, 0), at(39, 0), at(0, 39), at(39, 39)), (0, 0, 0, 0), "every corner is the frame");
            assert_eq!((at(20, 20), at(9, 9), at(30, 30)), (0xA06020, 0xA06020, 0xA06020), "the card untouched");
            let mid = at(3, 2);
            assert!(mid & 0xFF > 0 && mid & 0xFF < 0x20, "the arc pixel is a blend: {mid:#08x}");
            assert_eq!(at(36, 2), mid, "mirrored");
            paint_corners(dc, &rc, 10, 0x000000, None);
            let second: Vec<u32> = (0..40).flat_map(|y| (0..40).map(move |x| (x, y))).map(|(x, y)| at(x, y)).collect();
            assert_eq!(first, second, "idempotent");
            SelectObject(dc, old);
            let _ = DeleteObject(surface.into());
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(dc);
        }
    }

    #[test]
    fn fonts_valid() {
        let t = Theme::light();
        let ui = ui_font(&t, 96);
        assert!(!ui.is_invalid());
        println!("ui face: {} (requested {})", face_of(ui), t.font);
        let ic = icon_font(96, 16);
        assert!(!ic.is_invalid());
        let icf = face_of(ic);
        println!("icon face: {icf}");
        assert!(icf == "Segoe Fluent Icons" || icf == "Segoe MDL2 Assets");
        let m = mono_font(96, 10);
        assert!(!m.is_invalid());
        let mf = face_of(m);
        println!("mono face: {mf}");
        assert!(mf == "Cascadia Mono" || mf == "Consolas");
    }

    #[test]
    fn apply_does_not_panic() {
        unsafe {
            let icc = INITCOMMONCONTROLSEX {
                dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_LISTVIEW_CLASSES,
            };
            let _ = InitCommonControlsEx(&icc);
            let parent = CreateWindowExW(
                WINDOW_EX_STYLE(0), w!("STATIC"), PCWSTR::null(), WS_OVERLAPPEDWINDOW,
                0, 0, 800, 600, None, None, None, None,
            )
            .unwrap();
            let list = CreateWindowExW(
                WINDOW_EX_STYLE(0), w!("SysListView32"), PCWSTR::null(), WS_CHILD,
                0, 0, 300, 200, Some(parent), None, None, None,
            )
            .unwrap();
            for t in [contrast_theme(Theme::light()), Theme::light(), Theme::dark()] {
                apply_window(parent, &t);
                apply_list(list, &t);
                apply_control(list, &t);
                let b = Brushes::new(&t);
                let dc = GetDC(Some(parent));
                assert_eq!(ctl_color(dc, &t, &b), b.surface);
                ReleaseDC(Some(parent), dc);
                pump();
            }
            assert_eq!(SendMessageW(list, LVM_GETTEXTCOLOR, None, None).0 as u32, Theme::dark().text);
            // A dialog's list: its headings are drawn in the theme's text colour, not the header theme's black.
            apply_dialog_list(list, &Theme::dark());
            let dc = GetDC(Some(parent));
            let hdr = NMHDR { hwndFrom: HWND(SendMessageW(list, LVM_GETHEADER, None, None).0 as *mut _), code: NM_CUSTOMDRAW, ..Default::default() };
            let mut cd = NMCUSTOMDRAW { hdr, dwDrawStage: CDDS_PREPAINT, hdc: dc, ..Default::default() };
            let send = |cd: &NMCUSTOMDRAW| SendMessageW(list, WM_NOTIFY, None, Some(LPARAM(cd as *const _ as isize))).0 as u32;
            assert_eq!(send(&cd), CDRF_NOTIFYITEMDRAW);
            cd.dwDrawStage = CDDS_ITEMPREPAINT;
            assert_eq!(send(&cd), CDRF_DODEFAULT);
            assert_eq!(GetTextColor(dc).0, Theme::dark().text);
            ReleaseDC(Some(parent), dc);
            DestroyWindow(parent).unwrap();
        }
    }
}
