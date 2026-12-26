//! Updates: the daily check, "Check for updates...", "Update now", and the Updates window that shows the last two.
//!
//! What is known of a release is one value (`found`): the status bar's notice, the settings menu and the window all show
//! it, so they never disagree and only one install runs, whichever of them started it. The network and the installer
//! are core's (`rexplorer_core::update`), always on a worker; its answer goes to the main window, which may have no
//! Updates window left to show it in. Nothing here asks GitHub unless someone chose "Check for updates..." or has the
//! daily check on.
//!
//! The window is made like sync_dialog.rs, but not modal: the main window's loop gives it its keys (`pre_translate`), and
//! it grows and shrinks with its text.

use std::ffi::c_void;
use std::mem::size_of;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, Once};
use std::thread::JoinHandle;

use rexplorer_core::i18n::{tr, trf};
use rexplorer_core::settings::{self, Theme};
use rexplorer_core::update::{self, Checked, Failure, Fetched};
use rexplorer_core::{access, elevation, install};
use windows::Win32::Foundation::{COLORREF, FILETIME, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetActiveWindow, GetFocus, SetActiveWindow, SetFocus};
use windows::Win32::UI::Shell::{FDTF_SHORTDATE, FDTF_SHORTTIME, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

use crate::mailbox::Mailbox;
use crate::{App, theme, ui};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A check ended: its answer waits in ANSWER.
pub(crate) const WM_UPDATE_FOUND: u32 = WM_APP + 11;
pub(crate) static ANSWER: Mailbox<Answer> = Mailbox::new();
/// "Update now" ended: its result waits in DONE.
pub(crate) const WM_UPDATE_DONE: u32 = WM_APP + 20;
pub(crate) static DONE: Mailbox<Result<(), Failure>> = Mailbox::new();
/// A button of the Updates window: wparam is the `Act`.
pub(crate) const WM_UPDATE_ACT: u32 = WM_APP + 35;

pub(crate) struct Answer {
    checked: Checked,
    /// What this copy can do about a newer release, looked up on the worker (it reads the disk).
    offer: Notice,
    /// "Check for updates...", which shows every answer; the daily check shows a newer release only.
    asked: bool,
}

/// What the notice of a newer release says and what a click on it does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Notice {
    /// "Update now": this is the installed copy.
    Install,
    Installing,
    Installed,
    /// Only the release page, from the window: a copy run from elsewhere, an elevated window, or an installed version that
    /// is not on record or cannot be read.
    Page,
    /// "Update now" failed; a click shows it in the window.
    Failed(Failure),
}

/// The newer release known of and what its notice says.
static FOUND: Mutex<Option<(String, Notice)>> = Mutex::new(None);
/// A "Check for updates..." is on its way: another one waits for the same answer.
static CHECKING: AtomicBool = AtomicBool::new(false);
/// "Update now" is asking its question, whose message loop lets the other way in be clicked.
static ASKING: AtomicBool = AtomicBool::new(false);
/// The open Updates window.
static OPEN: AtomicIsize = AtomicIsize::new(0);

pub(crate) fn found() -> Option<(String, Notice)> {
    FOUND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn set_found(v: Option<(String, Notice)>) {
    *FOUND.lock().unwrap_or_else(|e| e.into_inner()) = v;
}

// ---- what follows from what --------------------------------------------------------------------

/// What this copy can do about release `version`. `have` is the installed copy's version, which may be newer than the one
/// running (updated another way while this window is open). Elevated, the installer would run elevated from a folder this
/// user can write unelevated, so only the page is offered.
fn offer(version: &str, runs_installed: bool, elevated: bool, have: Option<&str>) -> Notice {
    if !runs_installed {
        return Notice::Page;
    }
    match have.map(|h| update::is_newer(version, h)) {
        // No installed version on record, or one that cannot be read: nothing says this release is newer than what is here.
        None | Some(None) => Notice::Page,
        Some(Some(false)) => Notice::Installed,
        _ if elevated => Notice::Page,
        _ => Notice::Install,
    }
}

/// `offer` for this process.
fn offer_here(version: &str) -> Notice {
    let have = install::installed_version(&install::reg_base());
    offer(version, runs_installed(), elevation::is_elevated(), have.as_deref())
}

/// What is known of a release after a check: the last answer from GitHub counts, a check that got none changes nothing,
/// and nothing replaces the release being installed. The daily answer (not `asked`) was asked before all that is known by
/// now, so it replaces none of it: a failed verification stays failed until a check is asked for.
fn after_check(now: Option<(String, Notice)>, checked: &Checked, offer: Notice, asked: bool) -> Option<(String, Notice)> {
    match checked {
        _ if matches!(now, Some((_, Notice::Installing))) || !asked && now.is_some() => now,
        Checked::Newer(v) => Some((v.clone(), offer)),
        Checked::Current | Checked::Ahead(_) => None,
        Checked::Offline | Checked::RateLimited(_) | Checked::Malformed => now,
    }
}

/// What "Update now" starts with once its question is answered: nothing unless the answer was yes, no check is on its way
/// (its answer was asked before this install and would replace what the install finds out) and `version` is still the
/// release found; then what this copy may do, looked up `again`.
fn after_question(go: bool, checking: bool, version: &str, now: &Option<(String, Notice)>, offer: Notice, again: impl FnOnce() -> Notice) -> Option<Notice> {
    let same = now.as_ref().is_some_and(|(v, n)| v == version && can_start(*n));
    (go && !checking && same).then(|| if offer == Notice::Install { again() } else { offer })
}

fn after_install(result: Result<(), Failure>) -> Notice {
    match result {
        // Not newer: installed another way since the check.
        Ok(()) | Err(Failure::NotNewer) => Notice::Installed,
        Err(why) => Notice::Failed(why),
    }
}

/// Whether "Update now" may start (again) from `notice`. After a failed verification only a new check offers it again.
fn can_start(notice: Notice) -> bool {
    matches!(notice, Notice::Install | Notice::Failed(Failure::Download | Failure::Install))
}

/// What the Updates window shows.
#[derive(Clone, PartialEq, Debug)]
enum Step {
    Checking,
    /// Up to date, and when that was checked.
    Current(String),
    Ahead(String),
    Offline,
    RateLimited(Option<u64>),
    Malformed,
    /// A newer release, as `found` has it.
    Release(String, Notice),
}

fn after_answer(checked: Checked, found: Option<(String, Notice)>, now: String) -> Step {
    match (checked, found) {
        (_, Some((v, Notice::Installing))) => Step::Release(v, Notice::Installing),
        (Checked::Newer(_), Some((v, notice))) => Step::Release(v, notice),
        (Checked::Newer(_) | Checked::Current, _) => Step::Current(now),
        (Checked::Ahead(v), _) => Step::Ahead(v),
        (Checked::Offline, _) => Step::Offline,
        (Checked::RateLimited(until), _) => Step::RateLimited(until),
        (Checked::Malformed, _) => Step::Malformed,
    }
}

/// What a button of the window asks the main window to do.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(usize)]
enum Act {
    Check,
    Install,
    Page,
}

struct View {
    title: String,
    text: String,
    error: bool,
    busy: bool,
    /// The main button, left of the one that closes.
    ok: Option<(&'static str, Act)>,
    close: &'static str,
}

fn view(step: &Step) -> View {
    const RETRY: &str = "upd.retry";
    let mut v = View { title: String::new(), text: String::new(), error: false, busy: false, ok: None, close: "upd.close" };
    match step {
        Step::Checking => (v.title, v.busy) = (tr("upd.checking").into(), true),
        Step::Current(when) => (v.title, v.text) = (trf("upd.current", &[("version", &VERSION)]), trf("upd.checked_at", &[("when", when)])),
        Step::Ahead(latest) => v.title = trf("upd.ahead", &[("version", &VERSION), ("latest", latest)]),
        Step::Offline => (v.title, v.ok) = (tr("upd.offline").into(), Some((RETRY, Act::Check))),
        Step::RateLimited(until) => {
            v.title = match until.and_then(|s| local_time(s, FDTF_SHORTTIME)) {
                Some(time) => trf("upd.limited", &[("time", &time)]),
                None => tr("upd.limited_later").into(),
            };
            v.ok = Some((RETRY, Act::Check));
        }
        Step::Malformed => (v.title, v.ok) = (tr("upd.malformed").into(), Some((RETRY, Act::Check))),
        Step::Release(latest, notice) => {
            let named = |key| trf(key, &[("version", latest)]);
            match notice {
                Notice::Install | Notice::Page => {
                    (v.title, v.text) = (named("upd.available"), trf("upd.running", &[("version", &VERSION)]));
                    v.ok = Some(if *notice == Notice::Install { ("upd.install", Act::Install) } else { ("upd.page", Act::Page) });
                    v.close = "upd.later";
                }
                // shortcut: one state for the download, the check and the install, until core reports which one runs.
                Notice::Installing => (v.title, v.busy) = (named("status.update.running"), true),
                Notice::Installed | Notice::Failed(Failure::NotNewer) => v.title = named("upd.installed"),
                // No way on from here: neither the release page nor a retry that skips the check. A file missing from the
                // release is no better: whoever can change a release can delete the one that would not verify.
                Notice::Failed(Failure::Verify | Failure::Provenance(_) | Failure::NotPublished) => {
                    (v.title, v.text, v.error) = (tr("upd.unverified").into(), named("upd.unverified_text"), true);
                }
                Notice::Failed(Failure::Download) => (v.title, v.ok) = (named("upd.not_downloaded"), Some((RETRY, Act::Install))),
                Notice::Failed(Failure::Install) => {
                    (v.title, v.text) = (named("upd.not_installed"), tr("upd.not_installed_text").into());
                    v.ok = Some((RETRY, Act::Install));
                }
            }
        }
    }
    v
}

/// Why "Update now" failed, for the status bar.
pub(crate) fn reason(why: Failure) -> &'static str {
    tr(match why {
        Failure::Verify | Failure::Provenance(_) | Failure::NotPublished => "status.update.fail_verify",
        Failure::Install => "status.update.fail_install",
        Failure::Download | Failure::NotNewer => "status.update.fail_download",
    })
}

/// `secs` (Unix time) as local text; None out of a FILETIME's range.
fn local_time(secs: u64, flags: u32) -> Option<String> {
    let t = secs.checked_add(11_644_473_600)?.checked_mul(10_000_000)?;
    crate::panes::format_time(&FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, flags)
}

// ---- the workers -------------------------------------------------------------------------------

/// Debug builds answer from the environment, so every state can be shown without GitHub and without an installer:
/// REXPLORER_CANNED_CHECK is `<ms to wait> <offline | limited | limited=<unix time> | the body>`,
/// REXPLORER_CANNED_INSTALL `<ms to wait> <ok | download | verify | install | missing>` (and this copy counts as the
/// installed one; an install is offered only with an installed version on record under the registry base).
#[cfg(debug_assertions)]
mod canned {
    use super::{Failure, Fetched};

    fn read(var: &str) -> Option<String> {
        let v = std::env::var(var).ok()?;
        let (ms, what) = v.split_once(' ')?;
        std::thread::sleep(std::time::Duration::from_millis(ms.parse().ok()?));
        Some(what.to_string())
    }

    pub fn check() -> Option<Fetched> {
        Some(match read("REXPLORER_CANNED_CHECK")?.as_str() {
            "offline" => Fetched::Failed,
            "limited" => Fetched::Limited(None),
            s => match s.strip_prefix("limited=") {
                Some(until) => Fetched::Limited(until.parse().ok()),
                None => Fetched::Body(s.as_bytes().to_vec()),
            },
        })
    }

    pub fn install() -> Option<Result<(), Failure>> {
        Some(match read("REXPLORER_CANNED_INSTALL")?.as_str() {
            "ok" => Ok(()),
            "download" => Err(Failure::Download),
            "install" => Err(Failure::Install),
            "missing" => Err(Failure::NotPublished),
            "provenance" => Err(Failure::Provenance(rexplorer_core::attest::Reject::Identity)),
            _ => Err(Failure::Verify),
        })
    }

    pub fn installed() -> bool {
        std::env::var_os("REXPLORER_CANNED_INSTALL").is_some()
    }
}

fn fetch() -> Fetched {
    #[cfg(debug_assertions)]
    if let Some(f) = canned::check() {
        return f;
    }
    update::fetch_latest()
}

/// Downloads, checks and installs `version`, on the worker, and logs how it ended: the texts say "verification failed"
/// only, and the window may be gone by then.
fn install_release(version: &str) -> Result<(), Failure> {
    #[cfg(debug_assertions)]
    let canned = canned::install();
    #[cfg(not(debug_assertions))]
    let canned = None;
    let result = canned.unwrap_or_else(|| update::install_release(version, update::download));
    rexplorer_core::crash::log(&update::log_line(version, &result));
    result
}

fn runs_installed() -> bool {
    #[cfg(debug_assertions)]
    if canned::installed() {
        return true;
    }
    install::runs_installed(&install::default_dir())
}

/// The daily check, silent unless a newer release is out: `enabled` is the profile's `check_updates`, without which core
/// asks nothing and writes nothing.
pub(crate) fn check_daily(hwnd: HWND, enabled: bool) {
    let _ = daily(hwnd, enabled, settings::dir(), fetch);
}

fn daily(hwnd: HWND, enabled: bool, dir: PathBuf, fetch: impl FnOnce() -> Fetched + Send + 'static) -> JoinHandle<()> {
    let hwnd = hwnd.0 as isize;
    std::thread::spawn(move || {
        ui::background_priority();
        if let Some(v) = update::auto_check(enabled, &dir, VERSION, fetch) {
            let answer = Answer { offer: offer_here(&v), checked: Checked::Newer(v), asked: false };
            let _ = ANSWER.post(hwnd, WM_UPDATE_FOUND, answer);
        }
    })
}

/// "Check for updates...": shows the window (the open one, if any) and asks GitHub once, unless an answer is already on
/// its way or an install runs.
pub(crate) unsafe fn check(app: *mut App) {
    if let Some((v, Notice::Installing)) = found() {
        return show(app, Step::Release(v, Notice::Installing));
    }
    show(app, Step::Checking);
    if CHECKING.swap(true, Ordering::SeqCst) {
        return;
    }
    let hwnd = (*app).hwnd.0 as isize;
    std::thread::spawn(move || {
        let checked = update::check_now(&settings::dir(), VERSION, fetch);
        let offer = if let Checked::Newer(v) = &checked { offer_here(v) } else { Notice::Page };
        // No window left to take the answer: nothing waits for it either.
        if ANSWER.post(hwnd, WM_UPDATE_FOUND, Answer { checked, offer, asked: true }).is_err() {
            CHECKING.store(false, Ordering::SeqCst);
        }
    });
}

/// WM_UPDATE_FOUND.
pub(crate) unsafe fn on_answer(app: *mut App, a: Answer) {
    set_found(after_check(found(), &a.checked, a.offer, a.asked));
    ui::update_status(app);
    if a.asked {
        CHECKING.store(false, Ordering::SeqCst);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let now = local_time(now, FDTF_SHORTDATE | FDTF_SHORTTIME).unwrap_or_default();
        set_step(after_answer(a.checked, found(), now));
    }
}

/// A click on the notice, or its entry in the settings menu.
pub(crate) unsafe fn on_notice(app: *mut App) {
    match found() {
        Some((_, Notice::Install)) => update_now(app),
        Some((v, n @ (Notice::Page | Notice::Failed(_)))) => show(app, Step::Release(v, n)),
        Some((_, Notice::Installing | Notice::Installed)) | None => {}
    }
}

/// "Update now", from the notice or the window: asks, then downloads, checks and installs the release found on a worker;
/// WM_UPDATE_DONE brings the result. What this copy may do is looked up again: the check may be days old.
unsafe fn update_now(app: *mut App) {
    // The answer on its way decides what is offered: the window shows that it is awaited.
    if CHECKING.load(Ordering::SeqCst) {
        return show(app, Step::Checking);
    }
    let Some((v, _)) = found().filter(|(_, n)| can_start(*n)) else { return };
    if ASKING.swap(true, Ordering::SeqCst) {
        return;
    }
    let offer = offer_here(&v);
    let q = HSTRING::from(trf("dlg.update.confirm", &[("version", &v)]));
    let style = MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION | crate::rtl::message_box();
    // The question gives the keyboard to its owner: back to the Updates window when that asked.
    let back = GetActiveWindow();
    let go = offer != Notice::Install || MessageBoxW(Some((*app).hwnd), PCWSTR(q.as_ptr()), w!("rexplorer"), style) == IDYES;
    let _ = SetActiveWindow(back);
    ASKING.store(false, Ordering::SeqCst);
    // The question's own message loop may have brought another answer or a check, or this copy uninstalled.
    if let Some(offer) = after_question(go, CHECKING.load(Ordering::SeqCst), &v, &found(), offer, || offer_here(&v)) {
        let notice = begin((*app).hwnd, v.clone(), offer, install_release);
        set_notice(app, v, notice);
    }
}

/// Starts installing `version` if `offer` allows it: the notice to show from now on.
fn begin(hwnd: HWND, version: String, offer: Notice, install: impl FnOnce(&str) -> Result<(), Failure> + Send + 'static) -> Notice {
    if offer != Notice::Install {
        return offer;
    }
    let hwnd = hwnd.0 as isize;
    std::thread::spawn(move || {
        let _ = DONE.post(hwnd, WM_UPDATE_DONE, install(&version));
    });
    Notice::Installing
}

/// WM_UPDATE_DONE.
pub(crate) unsafe fn on_done(app: *mut App, result: Result<(), Failure>) {
    let Some((v, _)) = found() else { return };
    set_notice(app, v, after_install(result));
}

/// The one state changed: the status bar and the window, if open, follow.
unsafe fn set_notice(app: *mut App, version: String, notice: Notice) {
    set_found(Some((version.clone(), notice)));
    ui::update_status(app);
    set_step(Step::Release(version, notice));
}

/// WM_UPDATE_ACT.
pub(crate) unsafe fn on_act(app: *mut App, act: usize) {
    match act {
        x if x == Act::Check as usize => check(app),
        x if x == Act::Install as usize => update_now(app),
        // Only where the button exists: the message can come from any program at this integrity level.
        x if x == Act::Page as usize && matches!(found(), Some((_, Notice::Page))) => open_release_page((*app).hwnd),
        _ => {}
    }
}

/// Only the "Open release page" button comes here, which only a copy that cannot update itself has.
unsafe fn open_release_page(hwnd: HWND) {
    // A browser started by an elevated window runs elevated. There the page goes to Explorer under the desktop shell's
    // token (a link it is handed opens in the default browser); with no way down, the address is shown instead.
    let explorer = rexplorer_core::fallback::explorer_exe();
    let page = HSTRING::from(update::RELEASE_PAGE);
    match elevation::below(Some((&explorer, &format!("\"{}\" \"{}\"", explorer.display(), update::RELEASE_PAGE))), false) {
        Ok(None) => drop(ShellExecuteW(Some(hwnd), w!("open"), &page, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL)),
        Ok(Some(_)) => {}
        Err(_) => drop(MessageBoxW(Some(hwnd), &page, w!("rexplorer"), crate::rtl::message_box() | MB_OK | MB_ICONINFORMATION)),
    }
}

// ---- the window --------------------------------------------------------------------------------

const DM_GETDEFID: u32 = 0x0400; // WM_USER
const DC_HASDEFID: isize = 0x534B;
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_POPUP.0 | WS_CAPTION.0 | WS_SYSMENU.0);
/// Client width in 96-DPI pixels; the height follows the text.
const WIDTH: i32 = 440;

struct State {
    owner: HWND,
    view: View,
    theme: Theme,
    font: HFONT,
    title_font: HFONT,
    bg: HBRUSH,
    error: HICON,
    icon: HWND,
    title: HWND,
    text: HWND,
    bar: HWND,
    ok: HWND,
    close: HWND,
    /// The control that had the keyboard when the window was left.
    focus: HWND,
    scroll: crate::fit::Scroll,
}

type Rc4 = (i32, i32, i32, i32); // x, y, w, h

struct Layout {
    icon: Rc4,
    title: Rc4,
    text: Rc4,
    bar: Rc4,
    ok: Rc4,
    close: Rc4,
    size: (i32, i32),
}

/// The size `text` takes in `font`, wrapped to `width` (one line without one).
unsafe fn measure(dc: HDC, font: HFONT, text: &str, width: Option<i32>) -> (i32, i32) {
    let mut r = RECT { right: width.unwrap_or(0), ..Default::default() };
    let old = SelectObject(dc, font.into());
    theme::draw_text(dc, text, &mut r, DT_CALCRECT | DT_NOPREFIX | if width.is_some() { DT_WORDBREAK } else { DT_SINGLELINE });
    SelectObject(dc, old);
    (r.right - r.left, r.bottom - r.top)
}

/// Where everything of `v` goes: the icon beside the title and its text, the progress bar under them, the buttons at the
/// end, each as wide as its label needs.
unsafe fn layout(dc: HDC, fonts: (HFONT, HFONT), v: &View, dpi: i32) -> Layout {
    let s = |n: i32| n * dpi / 96;
    let (pad, gap) = (s(24), s(8));
    let button = |key: Option<&'static str>| key.map_or(0, |k| (measure(dc, fonts.0, tr(k), None).0 + s(32)).max(s(96)));
    let (ok_w, close_w) = (button(v.ok.map(|b| b.0)), button(Some(v.close)));
    let w = s(WIDTH).max(2 * pad + ok_w + gap + close_w);
    let x = if v.error { pad + s(32) + s(16) } else { pad };
    let wide = w - pad - x;
    let title_h = measure(dc, fonts.1, &v.title, Some(wide)).1;
    let text_h = if v.text.is_empty() { 0 } else { measure(dc, fonts.0, &v.text, Some(wide)).1 };
    let title = (x, pad, wide, title_h);
    let text = (x, pad + title_h + if text_h > 0 { gap } else { 0 }, wide, text_h);
    let mut y = text.1 + text.3;
    let bar = (x, y + s(16), wide, s(4));
    if v.busy {
        y = bar.1 + bar.3;
    }
    if v.error {
        y = y.max(pad + s(32));
    }
    let by = y + pad;
    let close = (w - pad - close_w, by, close_w, s(32));
    Layout { icon: (pad, pad, s(32), s(32)), title, text, bar, ok: (close.0 - gap - ok_w, by, ok_w, s(32)), close, size: (w, by + s(32) + pad) }
}

fn dpi_of(h: HWND) -> i32 {
    theme::text_dpi(unsafe { GetDpiForWindow(h) }) as i32
}

unsafe fn layout_of(hwnd: HWND, st: &State) -> Layout {
    let dc = GetDC(Some(hwnd));
    let l = layout(dc, (st.font, st.title_font), &st.view, dpi_of(hwnd));
    ReleaseDC(Some(hwnd), dc);
    l
}

unsafe fn place(hwnd: HWND, st: &State) {
    let l = layout_of(hwnd, st);
    for (h, r) in [(st.icon, l.icon), (st.title, l.title), (st.text, l.text), (st.bar, l.bar), (st.ok, l.ok), (st.close, l.close)] {
        let _ = MoveWindow(h, r.0 - st.scroll.x, r.1 - st.scroll.y, r.2, r.3, true);
    }
}

/// Sizes the window to what it shows, centered on `over` inside its monitor's work area, and lays it out.
unsafe fn fit(hwnd: HWND, st: &mut State, over: &RECT) {
    let size = layout_of(hwnd, st).size;
    let r = crate::fit::window_rect(size, STYLE, GetDpiForWindow(hwnd), over);
    let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
    st.scroll.fit(hwnd, size);
    place(hwnd, st);
    let _ = InvalidateRect(Some(hwnd), None, true);
}

/// Fonts, colours and frame for the window's DPI, the text size and `st.theme`.
unsafe fn dress(hwnd: HWND, st: &mut State, frame_dpi: u32) {
    drop_gdi(st);
    let t = &st.theme;
    st.font = theme::ui_font(t, frame_dpi);
    st.title_font = theme::header_font(t, frame_dpi, t.font_size + 1);
    st.bg = CreateSolidBrush(COLORREF(t.surface));
    let px = 32 * theme::text_dpi(frame_dpi) as i32 / 96;
    st.error = LoadIconWithScaleDown(None, IDI_ERROR, px, px).unwrap_or_default();
    SendMessageW(st.icon, STM_SETICON, Some(WPARAM(st.error.0 as usize)), None);
    for (h, f) in [(st.title, st.title_font), (st.text, st.font), (st.ok, st.font), (st.close, st.font)] {
        SendMessageW(h, WM_SETFONT, Some(WPARAM(f.0 as usize)), Some(LPARAM(1)));
    }
    // A contrast theme keeps the system's caption and frame; back from one, the theme's are set again.
    let plain = t.contrast.is_some();
    theme::apply_control(hwnd, t); // its scroll bars, when it has them
    let dark = (t.dark && !plain) as i32;
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const i32 as *const c_void, 4);
    let edge = if plain { 0xFFFF_FFFF /* DWMWA_COLOR_DEFAULT */ } else { t.surface };
    for attr in [DWMWA_CAPTION_COLOR, DWMWA_BORDER_COLOR] {
        let _ = DwmSetWindowAttribute(hwnd, attr, &edge as *const u32 as *const c_void, 4);
    }
    // Drawn without a visual style, the bar takes the theme's colours; the styled one has a light track only. The classic
    // edge that comes with it is white in the dark theme.
    let _ = SetWindowTheme(st.bar, w!(""), w!(""));
    let ex = GetWindowLongPtrW(st.bar, GWL_EXSTYLE) & !(WS_EX_STATICEDGE.0 as isize);
    SetWindowLongPtrW(st.bar, GWL_EXSTYLE, ex);
    let _ = SetWindowPos(st.bar, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    SendMessageW(st.bar, PBM_SETBARCOLOR, None, Some(LPARAM(t.accent as isize)));
    SendMessageW(st.bar, PBM_SETBKCOLOR, None, Some(LPARAM(theme::blend(t.surface, t.text, 0.14) as isize)));
}

unsafe fn drop_gdi(st: &State) {
    for o in [st.font.into(), st.title_font.into(), st.bg.into()] {
        let _ = DeleteObject(o);
    }
    if !st.error.is_invalid() {
        let _ = DestroyIcon(st.error);
    }
}

unsafe fn create_children(hwnd: HWND, st: &mut State) {
    let hinst = GetModuleHandleW(None).map(Into::into).unwrap_or_default();
    let mk = |class: PCWSTR, style: u32, id: i32| {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            PCWSTR::null(),
            WS_CHILD | WINDOW_STYLE(style),
            0,
            0,
            0,
            0,
            Some(hwnd),
            Some(HMENU(id as usize as *mut c_void)),
            Some(hinst),
            None,
        )
        .unwrap_or_default()
    };
    const SS_ICON: u32 = 3;
    const SS_NOPREFIX: u32 = 0x80;
    st.icon = mk(w!("STATIC"), SS_ICON, -1);
    st.title = mk(w!("STATIC"), WS_VISIBLE.0 | SS_NOPREFIX, -1);
    st.text = mk(w!("STATIC"), WS_VISIBLE.0 | SS_NOPREFIX, -1);
    st.bar = mk(PROGRESS_CLASSW, PBS_MARQUEE, -1);
    // Pills drawn on WM_DRAWITEM; Enter still presses the main one through DM_GETDEFID.
    st.ok = mk(w!("BUTTON"), WS_TABSTOP.0 | BS_OWNERDRAW as u32, IDOK.0);
    st.close = mk(w!("BUTTON"), WS_VISIBLE.0 | WS_TABSTOP.0 | BS_OWNERDRAW as u32, IDCANCEL.0);
}

/// Puts `st.view` into the controls and the keyboard on the main button, and has a screen reader read it.
unsafe fn fill(hwnd: HWND, st: &mut State) {
    let v = &st.view;
    let label = v.ok.map_or("", |b| tr(b.0));
    for (h, text) in [(st.title, v.title.as_str()), (st.text, v.text.as_str()), (st.ok, label), (st.close, tr(v.close))] {
        let _ = SetWindowTextW(h, &HSTRING::from(text));
    }
    let _ = access::set_name(st.bar, &v.title);
    SendMessageW(st.bar, PBM_SETMARQUEE, Some(WPARAM(v.busy as usize)), None);
    let (title, text, ok, main) = (st.title, st.text, st.ok, v.ok.is_some());
    for (h, on) in [(st.icon, v.error), (st.bar, v.busy)] {
        let _ = ShowWindow(h, if on { SW_SHOWNA } else { SW_HIDE });
    }
    st.focus = if main { ok } else { st.close };
    let (had, focus) = (GetFocus(), st.focus);
    if main {
        let _ = ShowWindow(ok, SW_SHOWNA);
    }
    if had == hwnd || IsChild(hwnd, had).as_bool() {
        let _ = SetFocus(Some(focus));
    }
    // Hidden only once the keyboard has left it.
    if !main {
        let _ = ShowWindow(ok, SW_HIDE);
    }
    let mut r = RECT::default();
    let _ = GetWindowRect(hwnd, &mut r);
    fit(hwnd, st, &r);
    for h in [title, text] {
        access::say(h, None);
    }
}

fn open_window() -> Option<HWND> {
    let h = OPEN.load(Ordering::SeqCst);
    (h != 0).then_some(HWND(h as *mut c_void))
}

unsafe fn state_of(hwnd: HWND) -> *mut State {
    GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State
}

/// Shows `step` in the window, if it is open.
fn set_step(step: Step) {
    unsafe {
        if let Some(hwnd) = open_window()
            && let Some(st) = state_of(hwnd).as_mut()
        {
            st.view = view(&step);
            fill(hwnd, st);
        }
    }
}

/// Shows `step` in the window and gives it the keyboard, opening it over the main window when it is not open.
unsafe fn show(app: *mut App, step: Step) {
    let Some(hwnd) = open_window().or_else(|| create((*app).hwnd, &(*app).theme)) else { return };
    set_step(step);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    if let Some(st) = state_of(hwnd).as_ref() {
        let _ = SetFocus(Some(st.focus));
    }
}

unsafe fn create(owner: HWND, t: &Theme) -> Option<HWND> {
    static ONCE: Once = Once::new();
    let hinst = GetModuleHandleW(None).map(Into::into).unwrap_or_default();
    ONCE.call_once(|| {
        let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_PROGRESS_CLASS });
        let wc = WNDCLASSW {
            hInstance: hinst,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(hinst), PCWSTR(std::ptr::without_provenance(1))).unwrap_or_default(),
            lpfnWndProc: Some(wndproc),
            lpszClassName: w!("RexUpdates"),
            ..Default::default()
        };
        RegisterClassW(&wc);
    });
    let mut over = RECT::default();
    let _ = GetWindowRect(owner, &mut over);
    // Freed by WM_NCDESTROY.
    let st = Box::into_raw(Box::new(State {
        owner,
        view: view(&Step::Checking),
        theme: t.clone(),
        font: HFONT::default(),
        title_font: HFONT::default(),
        bg: HBRUSH::default(),
        error: HICON::default(),
        icon: HWND::default(),
        title: HWND::default(),
        text: HWND::default(),
        bar: HWND::default(),
        ok: HWND::default(),
        close: HWND::default(),
        focus: HWND::default(),
        scroll: Default::default(),
    }));
    // Made where the owner is, so it has the owner's monitor and DPI from the start; `fill` sizes it.
    let caption = HSTRING::from(tr("upd.caption"));
    let (w, h) = (over.right - over.left, over.bottom - over.top);
    let hwnd = CreateWindowExW(crate::rtl::layout(), w!("RexUpdates"), &caption, STYLE, over.left, over.top, w, h, Some(owner), None, Some(hinst), Some(st as *const c_void)).ok()?;
    create_children(hwnd, &mut *st);
    dress(hwnd, &mut *st, GetDpiForWindow(hwnd));
    OPEN.store(hwnd.0 as isize, Ordering::SeqCst);
    Some(hwnd)
}

/// The main window's theme or text size changed: the open window follows, as it may stay open far longer than a modal
/// dialog.
pub(crate) unsafe fn restyle(app: *mut App) {
    if let Some(hwnd) = open_window()
        && let Some(st) = state_of(hwnd).as_mut()
    {
        st.theme = (*app).theme.clone();
        dress(hwnd, st, GetDpiForWindow(hwnd));
        let mut r = RECT::default();
        let _ = GetWindowRect(hwnd, &mut r);
        fit(hwnd, st, &r);
    }
}

/// Tab, Enter and Esc in the Updates window, for the main window's message loop. True when the message was the window's.
pub(crate) unsafe fn pre_translate(msg: &MSG) -> bool {
    let Some(hwnd) = open_window() else { return false };
    if !IsDialogMessageW(hwnd, msg).as_bool() {
        return false;
    }
    // Tab can move the focus to a button scrolled out of view.
    if msg.message == WM_KEYDOWN
        && let Some(st) = state_of(hwnd).as_mut()
        && st.scroll.reveal(hwnd, GetFocus())
    {
        place(hwnd, st);
        let _ = InvalidateRect(Some(hwnd), None, true);
    }
    true
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let p = state_of(hwnd);
    if msg == WM_NCDESTROY {
        OPEN.store(0, Ordering::SeqCst);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        if !p.is_null() {
            let st = Box::from_raw(p);
            drop_gdi(&st);
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    if msg == WM_COMMAND && (wparam.0 & 0xFFFF) as i32 == IDCANCEL.0 {
        let _ = DestroyWindow(hwnd);
        return LRESULT(0);
    }
    let Some(st) = p.as_mut() else { return DefWindowProcW(hwnd, msg, wparam, lparam) };
    match msg {
        WM_VSCROLL | WM_HSCROLL | WM_MOUSEWHEEL => {
            if st.scroll.on_message(hwnd, msg, wparam, 32 * dpi_of(hwnd) / 96) {
                place(hwnd, st);
                let _ = InvalidateRect(Some(hwnd), None, true);
            }
        }
        WM_DPICHANGED => {
            dress(hwnd, st, (wparam.0 & 0xFFFF) as u32);
            fit(hwnd, st, &*(lparam.0 as *const RECT));
        }
        WM_ERASEBKGND => {
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            FillRect(HDC(wparam.0 as *mut c_void), &rc, st.bg);
            return LRESULT(1);
        }
        WM_CTLCOLORSTATIC => {
            let hdc = HDC(wparam.0 as *mut c_void);
            let quiet = lparam.0 == st.text.0 as isize && !st.view.error;
            SetTextColor(hdc, COLORREF(if quiet { st.theme.secondary_text } else { st.theme.text }));
            SetBkColor(hdc, COLORREF(st.theme.surface));
            return LRESULT(st.bg.0 as isize);
        }
        WM_DRAWITEM => {
            let di = &*(lparam.0 as *const DRAWITEMSTRUCT);
            // The main button has no label, and draw_pill cannot draw none, in a state without one.
            if let Some(key) = if di.CtlID as i32 == IDOK.0 { st.view.ok.map(|b| b.0) } else { Some(st.view.close) } {
                crate::connect::draw_pill(&st.theme, st.font, tr(key), di);
            }
            return LRESULT(1);
        }
        // IsDialogMessage asks this which button Enter presses: an owner-drawn one does not say so itself.
        DM_GETDEFID => {
            let id = if st.view.ok.is_none() || GetFocus() == st.close { IDCANCEL } else { IDOK };
            return LRESULT((DC_HASDEFID << 16) | id.0 as isize);
        }
        // Back from a question or another window, the keyboard returns to the button it left.
        WM_ACTIVATE if wparam.0 & 0xFFFF == 0 => {
            let f = GetFocus();
            if IsChild(hwnd, f).as_bool() {
                st.focus = f;
            }
        }
        WM_SETFOCUS => {
            let _ = SetFocus(Some(st.focus));
        }
        WM_COMMAND if (wparam.0 & 0xFFFF) as i32 == IDOK.0 => {
            // Posted: what it does may ask a question, whose message loop comes back here.
            if let Some((_, act)) = st.view.ok {
                let _ = PostMessageW(Some(st.owner), WM_UPDATE_ACT, WPARAM(act as usize), LPARAM(0));
            }
        }
        _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rexplorer_core::attest::Reject;
    use rexplorer_core::i18n::{AR, ES, Table};

    fn newer(v: &str) -> Checked {
        Checked::Newer(v.into())
    }

    #[test]
    fn the_daily_check_off_asks_nothing_and_writes_nothing() {
        let dir = std::env::temp_dir().join(format!("rexplorer-daily-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let files = || std::fs::read_dir(&dir).unwrap().count();
        // A request ends the worker with a panic.
        let off = daily(HWND::default(), false, dir.clone(), || panic!("a request")).join();
        let written_off = files();
        let on = daily(HWND::default(), true, dir.clone(), || panic!("a request")).join();
        let written_on = files();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(off.is_ok() && written_off == 0);
        assert!(on.is_err() && written_on == 1, "with the setting on the same worker stamps and asks");
    }

    #[test]
    fn a_later_release_replaces_the_one_found_but_never_the_one_being_installed() {
        let one = after_check(None, &newer("9.0.0"), Notice::Install, true);
        assert_eq!(one, Some(("9.0.0".into(), Notice::Install)));
        assert_eq!(after_check(one.clone(), &newer("9.1.0"), Notice::Install, true), Some(("9.1.0".into(), Notice::Install)));
        let busy = Some(("9.0.0".to_string(), Notice::Installing));
        for a in [newer("9.1.0"), Checked::Current, Checked::Offline] {
            assert_eq!(after_check(busy.clone(), &a, Notice::Install, true), busy, "{a:?}");
            assert_eq!(after_answer(a, busy.clone(), String::new()), Step::Release("9.0.0".into(), Notice::Installing), "one progress state");
        }
        for none in [Checked::Offline, Checked::RateLimited(None), Checked::Malformed] {
            assert_eq!(after_check(one.clone(), &none, Notice::Page, true), one, "{none:?} says nothing about releases");
        }
        assert_eq!(after_check(one, &Checked::Current, Notice::Page, true), None, "the release was withdrawn");
        // The daily answer counts only while nothing is known.
        assert_eq!(after_check(None, &newer("9.0.0"), Notice::Install, false), Some(("9.0.0".into(), Notice::Install)));
        let failed = Some(("9.0.0".to_string(), Notice::Failed(Failure::Verify)));
        for late in [newer("9.0.0"), newer("9.1.0"), Checked::Current] {
            assert_eq!(after_check(failed.clone(), &late, Notice::Install, false), failed, "a daily answer that comes late offers nothing again: {late:?}");
        }
        assert_eq!(after_check(failed, &newer("9.0.0"), Notice::Install, true), Some(("9.0.0".into(), Notice::Install)), "a check asked for does");
    }

    #[test]
    fn the_question_answered_starts_only_what_still_holds() {
        let found = Some(("9.0.0".to_string(), Notice::Install));
        let ask = |go, checking, now: &Option<(String, Notice)>, again: Notice| after_question(go, checking, "9.0.0", now, Notice::Install, || again);
        assert_eq!(ask(true, false, &found, Notice::Install), Some(Notice::Install));
        assert_eq!(ask(true, false, &found, Notice::Page), Some(Notice::Page), "uninstalled, or elevated, while the question was open");
        assert_eq!(ask(true, false, &found, Notice::Installed), Some(Notice::Installed), "another window installed it meanwhile");
        assert_eq!(ask(false, false, &found, Notice::Install), None, "the answer was no");
        assert_eq!(ask(true, true, &found, Notice::Install), None, "a check asked for meanwhile is on its way");
        assert_eq!(ask(true, false, &Some(("9.1.0".into(), Notice::Install)), Notice::Install), None, "a newer release was found");
        assert_eq!(ask(true, false, &Some(("9.0.0".into(), Notice::Failed(Failure::Verify))), Notice::Install), None, "its verification failed");
        assert_eq!(ask(true, false, &None, Notice::Install), None, "the release was withdrawn");
        // What was no install before the question is not looked up again: it only shows.
        assert_eq!(after_question(true, false, "9.0.0", &found, Notice::Page, || panic!("looked up again")), Some(Notice::Page));
    }

    #[test]
    fn an_elevated_window_and_a_copy_that_is_not_installed_never_install() {
        for (runs_installed, elevated, have, want) in [
            (true, true, Some("1.0.0"), Notice::Page),
            (false, false, Some("1.0.0"), Notice::Page),
            (false, true, None, Notice::Page),
            (true, true, None, Notice::Page),
            (true, false, None, Notice::Page),
            (true, false, Some("9.9.9"), Notice::Installed),
            (true, true, Some("9.9.9"), Notice::Installed),
        ] {
            let offer = offer("9.9.9", runs_installed, elevated, have);
            let started = std::sync::Arc::new(AtomicBool::new(false));
            let flag = started.clone();
            let notice = begin(HWND::default(), "9.9.9".into(), offer, move |_| {
                flag.store(true, Ordering::SeqCst);
                Ok(())
            });
            assert_eq!(notice, want);
            assert_eq!(std::sync::Arc::strong_count(&started), 1, "the install was dropped, not handed to a worker");
        }
        assert_eq!(offer("9.9.9", true, false, Some("1.0.0")), Notice::Install);
        assert_eq!(offer("9.9.9", true, false, Some("1.4.1 ")), Notice::Page, "an installed version that cannot be read");
        let (tx, rx) = std::sync::mpsc::channel();
        let notice = begin(HWND::default(), "9.9.9".into(), Notice::Install, move |v| tx.send(v.to_string()).map_err(|_| Failure::Install));
        assert_eq!((notice, rx.recv().unwrap()), (Notice::Installing, "9.9.9".to_string()));
    }

    #[test]
    fn a_failed_verification_leads_nowhere_but_to_its_message() {
        for why in [Failure::Verify, Failure::Provenance(Reject::Identity), Failure::NotPublished] {
            let notice = after_install(Err(why));
            assert_eq!(notice, Notice::Failed(why));
            assert!(!can_start(notice), "no retry that skips the check");
            let v = view(&Step::Release("9.9.9".into(), notice));
            assert!(v.ok.is_none() && v.error, "Close is the only button: no release page, no retry");
            assert_eq!((v.title.as_str(), v.close), (tr("upd.unverified"), "upd.close"));
            assert_eq!(reason(why), tr("status.update.fail_verify"));
        }
        for step in steps() {
            let page = matches!(view(&step).ok, Some((_, Act::Page)));
            assert_eq!(page, matches!(step, Step::Release(_, Notice::Page)), "{step:?}: only a copy that cannot update itself has the page");
        }
        assert!(can_start(after_install(Err(Failure::Download))));
        assert_eq!(after_install(Err(Failure::NotNewer)), Notice::Installed);
    }

    /// Every state the window has.
    fn steps() -> Vec<Step> {
        let mut v = vec![Step::Checking, Step::Current("26/12/2026 04:30 a. m.".into()), Step::Ahead("1.4.1".into()), Step::Offline, Step::RateLimited(None), Step::RateLimited(Some(1_800_000_000)), Step::Malformed];
        let failed = [Failure::Verify, Failure::Provenance(Reject::Identity), Failure::Download, Failure::Install, Failure::NotPublished, Failure::NotNewer].map(Notice::Failed);
        v.extend([Notice::Install, Notice::Page, Notice::Installing, Notice::Installed].into_iter().chain(failed).map(|n| Step::Release("10.20.30".into(), n)));
        v
    }

    #[test]
    fn every_state_has_a_title_a_way_out_and_room_for_its_text() {
        unsafe {
            let dc = CreateCompatibleDC(None);
            for dpi in [96, 120, 216, 432] {
                let t = Theme::light();
                let fonts = (theme::ui_font(&t, dpi), theme::header_font(&t, dpi, t.font_size + 1));
                for step in steps() {
                    let v = view(&step);
                    assert!(!v.title.is_empty() && !v.title.contains('{') && !v.text.contains('{'), "{step:?}: {} / {}", v.title, v.text);
                    let l = layout(dc, fonts, &v, dpi as i32);
                    let bottom = |r: Rc4| r.1 + r.3;
                    assert!(l.text.1 >= bottom(l.title) && l.close.1 >= bottom(l.text), "{step:?} at {dpi}");
                    assert!(!v.busy || l.bar.1 >= bottom(l.text) && l.close.1 >= bottom(l.bar), "{step:?} at {dpi}");
                    assert!(!v.error || l.title.0 >= l.icon.0 + l.icon.2 && l.close.1 >= bottom(l.icon), "{step:?} at {dpi}");
                    assert!(l.ok.0 > 0 && l.ok.0 + l.ok.2 <= l.close.0 && l.close.0 + l.close.2 < l.size.0 && bottom(l.close) < l.size.1, "{step:?} at {dpi}");
                }
                let _ = DeleteObject(fonts.0.into());
                let _ = DeleteObject(fonts.1.into());
            }
            let _ = DeleteDC(dc);
        }
    }

    #[test]
    fn the_buttons_shown_together_fit_the_window_in_every_language() {
        unsafe {
            let dc = CreateCompatibleDC(None);
            let font = theme::ui_font(&Theme::light(), 96);
            for lang in [None, Some(ES), Some(AR)] {
                let t = Table::new(lang);
                for (ok, close) in [("upd.install", "upd.later"), ("upd.page", "upd.later"), ("upd.retry", "upd.close")] {
                    let w = |k: &'static str| (measure(dc, font, t.get(k), None).0 + 32).max(96);
                    assert!(w(ok) + 8 + w(close) <= WIDTH - 48, "{lang:?}: {ok} and {close}");
                }
            }
            let _ = DeleteObject(font.into());
            let _ = DeleteDC(dc);
        }
    }

    #[test]
    fn times_are_local_and_an_absurd_one_is_none() {
        assert!(local_time(1_800_000_000, FDTF_SHORTTIME).is_some_and(|t| !t.is_empty()));
        assert_eq!(local_time(u64::MAX, FDTF_SHORTTIME), None);
        assert_eq!(view(&Step::RateLimited(Some(u64::MAX))).title, tr("upd.limited_later"));
    }
}
