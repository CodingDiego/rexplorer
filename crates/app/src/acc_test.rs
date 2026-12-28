//! Test helpers for the MSAA servers: read a control's accessible tree as a client would, and record the
//! WinEvents it raises (in-process, this thread only, so parallel tests do not see each other's events).
#![allow(dead_code, non_upper_case_globals)] // the UIA constants, matched on
use std::cell::RefCell;

use rexplorer_core::access;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::Variant::VARIANT;
pub use windows::Win32::UI::Accessibility::{UIA_ExpandCollapsePatternId, UIA_InvokePatternId, UIA_SelectionItemPatternId};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, HWINEVENTHOOK, IAccessible, IUIAutomation, IUIAutomation2, IUIAutomationElement, IUIAutomationExpandCollapsePattern, IUIAutomationInvokePattern,
    IUIAutomationSelectionItemPattern, SetWinEventHook, UIA_PATTERN_ID, UIA_PositionInSetPropertyId, UIA_SelectionItemIsSelectedPropertyId,
    UIA_SizeOfSetPropertyId, UnhookWinEvent,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, OBJID_CLIENT, PM_REMOVE, PeekMessageW, TranslateMessage, WINEVENT_OUTOFCONTEXT,
};
use windows::core::Result;

pub struct Kid {
    pub name: String,
    pub description: String,
    pub role: u32,
    pub state: u32,
    /// Screen ltrb.
    pub rect: RECT,
}

pub fn object(hwnd: HWND) -> IAccessible {
    access::object(hwnd).unwrap()
}

fn id(n: i32) -> VARIANT {
    VARIANT::from(n)
}

fn i4(v: &VARIANT) -> i32 {
    unsafe { v.Anonymous.Anonymous.Anonymous.lVal }
}

pub fn kid(acc: &IAccessible, n: i32) -> Kid {
    unsafe {
        let v = id(n);
        let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
        acc.accLocation(&mut x, &mut y, &mut w, &mut h, &v).unwrap();
        Kid {
            name: acc.get_accName(&v).map(|b| b.to_string()).unwrap_or_default(),
            description: acc.get_accDescription(&v).map(|b| b.to_string()).unwrap_or_default(),
            role: i4(&acc.get_accRole(&v).unwrap()) as u32,
            state: i4(&acc.get_accState(&v).unwrap()) as u32,
            rect: RECT { left: x, top: y, right: x + w, bottom: y + h },
        }
    }
}

pub fn kids(acc: &IAccessible) -> Vec<Kid> {
    let n = unsafe { acc.accChildCount() }.unwrap();
    (1..=n).map(|i| kid(acc, i)).collect()
}

pub fn root(acc: &IAccessible) -> Kid {
    kid(acc, 0)
}

pub fn screen(hwnd: HWND, r: RECT) -> RECT {
    let (mut a, mut b) = (POINT { x: r.left, y: r.top }, POINT { x: r.right, y: r.bottom });
    unsafe {
        let _ = ClientToScreen(hwnd, &mut a);
        let _ = ClientToScreen(hwnd, &mut b);
    }
    RECT { left: a.x, top: a.y, right: b.x, bottom: b.y }
}

pub fn pump() {
    unsafe {
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

pub fn invoke(acc: &IAccessible, n: i32) -> Result<()> {
    let r = unsafe { acc.accDoDefaultAction(&id(n)) };
    pump();
    r
}

/// Runs `f` as a UI Automation client (Narrator's kind) on another thread, as in another process, while this one pumps.
/// One client for the whole test process: one that starts while another starts or ends gets E_FAIL from UIA. It does
/// not move the focus to what it acts on, as a client otherwise does.
fn uia_client<T: Send + 'static>(f: impl FnOnce(&IUIAutomation) -> T + Send + 'static) -> T {
    use rexplorer_core::com::ComInit;
    use std::sync::mpsc::{Sender, channel};
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    type Job = Box<dyn FnOnce(&IUIAutomation) + Send>;
    static CLIENT: std::sync::LazyLock<std::sync::Mutex<Sender<Job>>> = std::sync::LazyLock::new(|| {
        let (jobs, rx) = channel::<Job>();
        std::thread::spawn(move || {
            let _com = ComInit::mta();
            // A client's first call gets E_FAIL while another test's thread loads UI Automation as a provider.
            let start = || -> Result<IUIAutomation2> {
                let u: IUIAutomation2 = unsafe { CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)? };
                unsafe { u.SetAutoSetFocus(false)? };
                unsafe { u.RawViewWalker()? };
                Ok(u)
            };
            let u = (0..100).find_map(|_| start().inspect_err(|_| std::thread::sleep(std::time::Duration::from_millis(20))).ok()).unwrap();
            for job in rx {
                // A failed assertion inside a job fails the test that waits for it, not the client.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&u)));
            }
        });
        std::sync::Mutex::new(jobs)
    });
    let (done, result) = channel();
    CLIENT.lock().unwrap().send(Box::new(move |u| drop(done.send(f(u))))).unwrap();
    loop {
        pump();
        match result.recv_timeout(std::time::Duration::from_millis(1)) {
            Ok(r) => {
                pump();
                return r;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(e) => panic!("the UI Automation client failed: {e}"),
        }
    }
}

unsafe fn uia_children(u: &IUIAutomation, hwnd: isize) -> Vec<IUIAutomationElement> {
    unsafe {
        let walk = u.RawViewWalker().unwrap();
        // While other tests' threads answer UI Automation in this process, it now and then takes its MSAA bridge for one
        // call, although the window gave its provider: asked again, it has the provider.
        let ask = || u.ElementFromHandle(HWND(hwnd as *mut _)).unwrap();
        let root = (0..20).map(|_| ask()).find(|e| !e.CurrentProviderDescription().unwrap().to_string().contains("MSAA Proxy")).expect("the window's own provider");
        let first = walk.GetFirstChildElement(&root).ok();
        std::iter::successors(first, |e| walk.GetNextSiblingElement(e).ok()).collect()
    }
}

/// What a UI Automation client reads for each child of `hwnd`: (name, PositionInSet, SizeOfSet, selected), 0 where a
/// position is not given.
pub fn uia_kids(hwnd: HWND) -> Vec<(String, i32, i32, bool)> {
    let target = hwnd.0 as isize;
    uia_client(move |u| unsafe {
        let read = |e: &IUIAutomationElement| {
            let get = |id| e.GetCurrentPropertyValue(id).unwrap();
            let selected = bool::try_from(&get(UIA_SelectionItemIsSelectedPropertyId)).unwrap_or(false);
            (e.CurrentName().unwrap().to_string(), i4(&get(UIA_PositionInSetPropertyId)), i4(&get(UIA_SizeOfSetPropertyId)), selected)
        };
        uia_children(u, target).iter().map(read).collect()
    })
}

/// Has a UI Automation client act on the child of `hwnd` named `name` through pattern `id`: Invoke, Select or Expand.
/// An error when the child does not offer the pattern.
pub fn uia_act(hwnd: HWND, name: &str, id: UIA_PATTERN_ID) -> Result<()> {
    let (target, name) = (hwnd.0 as isize, name.to_string());
    uia_client(move |u| unsafe {
        let e = uia_children(u, target).into_iter().find(|e| e.CurrentName().unwrap() == name.as_str()).unwrap();
        match id {
            UIA_InvokePatternId => e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(id)?.Invoke(),
            UIA_SelectionItemPatternId => e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(id)?.Select(),
            UIA_ExpandCollapsePatternId => e.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(id)?.Expand(),
            _ => unreachable!(),
        }
    })
}

thread_local! {
    static EVENTS: RefCell<Vec<(u32, isize, i32)>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "system" fn record(_: HWINEVENTHOOK, event: u32, hwnd: HWND, id_object: i32, id_child: i32, _: u32, _: u32) {
    if id_object == OBJID_CLIENT.0 {
        EVENTS.with(|e| e.borrow_mut().push((event, hwnd.0 as isize, id_child)));
    }
}

pub struct Hook(HWINEVENTHOOK);

/// EVENT_OBJECT_REORDER ..= EVENT_OBJECT_NAMECHANGE (focus, selection, state change are in between).
pub fn hook() -> Hook {
    hook_range(0x8004, 0x800C)
}

/// Events `lo ..= hi` (`access::say`'s live region change lies past `hook`'s range), into the same record.
pub fn hook_range(lo: u32, hi: u32) -> Hook {
    EVENTS.with(|e| e.borrow_mut().clear());
    let h = unsafe { SetWinEventHook(lo, hi, None, Some(record), std::process::id(), GetCurrentThreadId(), WINEVENT_OUTOFCONTEXT) };
    Hook(h)
}

impl Hook {
    /// Pumps, then returns and clears what was recorded as (event, hwnd, child id).
    pub fn take(&self) -> Vec<(u32, HWND, i32)> {
        pump();
        EVENTS.with(|e| e.borrow_mut().drain(..).map(|(ev, h, c)| (ev, HWND(h as *mut _), c)).collect())
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        let _ = unsafe { UnhookWinEvent(self.0) };
    }
}
