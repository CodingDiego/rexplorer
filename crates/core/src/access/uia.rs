//! UI Automation for the same controls, over the same `Tree`: control types and patterns, which Windows' bridge from
//! MSAA does not give. A provider holds the window and an item's index, never the control's state, so any number of
//! them may stand for one item: a client compares runtime ids, made of the MSAA child ids.
#![allow(non_upper_case_globals)] // the UIA constants, matched on
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayDestroy, SafeArrayPutElement};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::Variant::{VARENUM, VARIANT, VT_I4, VT_UNKNOWN};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Controls::{STATE_SYSTEM_FOCUSABLE, STATE_SYSTEM_INVISIBLE, STATE_SYSTEM_OFFSCREEN, STATE_SYSTEM_PRESSED, STATE_SYSTEM_UNAVAILABLE};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, BSTR, Error, HRESULT, IUnknown, IUnknownImpl, Interface, Result, implement};

use super::{Accessible, Item, Tree, WM_ACC_EXPAND, WM_ACC_INVOKE, WM_ACC_SELECT, child_id, item_at, place, position, takes_input, tree_of};

pub(super) fn is_root(lparam: LPARAM) -> bool {
    lparam.0 as u32 as i32 == UiaRootObjectId
}

pub(super) fn answer(hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let root: IRawElementProviderSimple = Provider { hwnd, item: None }.into();
    unsafe { UiaReturnRawElementProvider(hwnd, wparam, lparam, &root) }
}

/// The window is going: UI Automation lets go of what it was given for it.
pub(super) fn gone(hwnd: HWND) {
    unsafe { UiaReturnRawElementProvider(hwnd, WPARAM(0), LPARAM(0), None::<&IRawElementProviderSimple>) };
}

/// The UI Automation event for the WinEvent `event`: a client that found our provider gets no WinEvents for the window.
pub(super) fn raise(event: u32, hwnd: HWND, item: Option<usize>) {
    if !unsafe { UiaClientsAreListening() }.as_bool() {
        return;
    }
    let Some(t) = tree(hwnd).filter(|t| item.is_none_or(|i| i < t.items.len())) else { return };
    let p = Provider::simple(hwnd, &t, item);
    let changed = |id, new: VARIANT| unsafe { UiaRaiseAutomationPropertyChangedEvent(&p, id, &VARIANT::default(), &new) };
    // An event that cannot be raised changes nothing the user could act on.
    let _ = match event {
        EVENT_OBJECT_FOCUS => unsafe { UiaRaiseAutomationEvent(&p, UIA_AutomationFocusChangedEventId) },
        EVENT_OBJECT_SELECTION => unsafe { UiaRaiseAutomationEvent(&p, UIA_SelectionItem_ElementSelectedEventId) },
        // No LiveSetting property: NVDA's source speaks the name on the event alone, and Narrator, for which `reread`
        // repeats the focus event, might say it twice.
        EVENT_OBJECT_LIVEREGIONCHANGED => unsafe { UiaRaiseAutomationEvent(&p, UIA_LiveRegionChangedEventId) },
        EVENT_OBJECT_REORDER => unsafe { UiaRaiseStructureChangedEvent(&p, StructureChangeType_ChildrenInvalidated, std::ptr::null_mut(), 0) },
        EVENT_OBJECT_NAMECHANGE => changed(UIA_NamePropertyId, BSTR::from(item.map_or(&t.name, |i| &t.items[i].name).as_str()).into()),
        EVENT_OBJECT_STATECHANGE => match item.map(|i| &t.items[i]) {
            Some(it) => changed(UIA_IsEnabledPropertyId, enabled(it).into()).and(changed(UIA_ToggleToggleStatePropertyId, toggled(it).0.into())),
            None => Ok(()),
        },
        _ => Ok(()),
    };
}

/// `tree_of` for a handle a client may have kept: the private message goes only to a live window of this thread.
fn tree(hwnd: HWND) -> Option<Tree> {
    (unsafe { GetWindowThreadProcessId(hwnd, None) == GetCurrentThreadId() }).then(|| tree_of(hwnd)).flatten()
}

fn enabled(it: &Item) -> bool {
    it.state & STATE_SYSTEM_UNAVAILABLE.0 == 0
}

fn shown(it: &Item) -> bool {
    it.state & STATE_SYSTEM_INVISIBLE.0 == 0
}

fn toggled(it: &Item) -> ToggleState {
    if it.state & (STATE_SYSTEM_CHECKED | STATE_SYSTEM_PRESSED.0) != 0 { ToggleState_On } else { ToggleState_Off }
}

fn control_type(role: u32) -> UIA_CONTROLTYPE_ID {
    match role {
        ROLE_SYSTEM_PAGETABLIST => UIA_TabControlTypeId,
        ROLE_SYSTEM_PAGETAB => UIA_TabItemControlTypeId,
        ROLE_SYSTEM_LIST => UIA_ListControlTypeId,
        ROLE_SYSTEM_LISTITEM => UIA_ListItemControlTypeId,
        ROLE_SYSTEM_TOOLBAR => UIA_ToolBarControlTypeId,
        ROLE_SYSTEM_PUSHBUTTON | ROLE_SYSTEM_BUTTONMENU => UIA_ButtonControlTypeId,
        ROLE_SYSTEM_STATUSBAR => UIA_StatusBarControlTypeId,
        ROLE_SYSTEM_STATICTEXT => UIA_TextControlTypeId,
        ROLE_SYSTEM_PANE => UIA_PaneControlTypeId,
        _ => UIA_CustomControlTypeId,
    }
}

fn failed<T>(code: u32) -> Result<T> {
    Err(HRESULT(code as i32).into())
}

/// S_OK with a null result: no such neighbour, pattern or focus.
fn none<T>() -> Result<T> {
    Err(Error::empty())
}

/// A SAFEARRAY of `values`, each passed to SafeArrayPutElement as `at` points to it.
fn array<T>(vt: VARENUM, values: &[T], at: impl Fn(&T) -> *const std::ffi::c_void) -> Result<*mut SAFEARRAY> {
    unsafe {
        let a = SafeArrayCreateVector(vt, 0, values.len() as u32);
        if a.is_null() {
            return Err(windows::Win32::Foundation::E_OUTOFMEMORY.into());
        }
        for (i, v) in values.iter().enumerate() {
            if let Err(e) = SafeArrayPutElement(a, &(i as i32), at(v)) {
                let _ = SafeArrayDestroy(a);
                return Err(e);
            }
        }
        Ok(a)
    }
}

// Not agile, like Accessible: with UseComThreading every call reaches the window's thread through a proxy.
#[implement(
    IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot, IInvokeProvider, ISelectionProvider, ISelectionItemProvider,
    IExpandCollapseProvider, IToggleProvider, Agile = false
)]
struct Provider {
    hwnd: HWND,
    /// None: the control itself. An item keeps the name and role it was made with, as `Accessible::was`.
    item: Option<(usize, String, u32)>,
}

impl Provider {
    fn simple(hwnd: HWND, t: &Tree, item: Option<usize>) -> IRawElementProviderSimple {
        Provider { hwnd, item: item.map(|i| (i, t.items[i].name.clone(), t.items[i].role)) }.into()
    }

    fn fragment(&self, t: &Tree, item: Option<usize>) -> Result<IRawElementProviderFragment> {
        Provider::simple(self.hwnd, t, item).cast()
    }

    fn index(&self) -> Option<usize> {
        self.item.as_ref().map(|k| k.0)
    }

    fn tree(&self) -> Result<Tree> {
        match tree(self.hwnd).filter(|t| self.index().is_none_or(|i| i < t.items.len())) {
            Some(t) => Ok(t),
            None => failed(UIA_E_ELEMENTNOTAVAILABLE),
        }
    }

    /// Has the control act on the item, unless another took its index. Posted, as `accDoDefaultAction` does it.
    fn act(&self, msg: u32) -> Result<()> {
        let t = self.tree()?;
        match &self.item {
            None => failed(UIA_E_INVALIDOPERATION),
            Some((i, name, role)) if (&t.items[*i].name, &t.items[*i].role) != (name, role) => failed(UIA_E_ELEMENTNOTAVAILABLE),
            Some((i, ..)) if !enabled(&t.items[*i]) || !takes_input(self.hwnd) => failed(UIA_E_ELEMENTNOTENABLED),
            Some((i, ..)) => unsafe { PostMessageW(Some(self.hwnd), msg, WPARAM(*i), LPARAM(0)) },
        }
    }

    fn selected(&self) -> Result<bool> {
        let t = self.tree()?;
        Ok(self.index().is_some_and(|i| t.items[i].state & STATE_SYSTEM_SELECTED != 0))
    }
}

thread_local! {
    /// The (window, item) whose menu `Expand` last opened; the state is Expanded while a menu is up.
    /// shortcut: a menu opened by click or key reads as collapsed, as MSAA has it; until a reader needs that state.
    static EXPANDED: std::cell::Cell<(isize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

/// A menu of this thread closed: no item's is open. Told by the window that owns the menus, not found out by a read of
/// the state: one right after Expand, before the menu is up, would forget the item.
pub fn menu_closed() {
    EXPANDED.set((0, 0));
}

fn menu_open() -> bool {
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe { GetGUIThreadInfo(GetCurrentThreadId(), &mut g) }.is_ok() && g.flags.contains(GUI_POPUPMENUMODE)
}

#[allow(non_snake_case)] // the interfaces' names
impl IRawElementProviderSimple_Impl for Provider_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        // HasNativeIAccessible: `event` raises the WinEvents itself; without it UI Automation raises each a second time.
        Ok(ProviderOptions(ProviderOptions_ServerSideProvider.0 | ProviderOptions_UseComThreading.0 | ProviderOptions_HasNativeIAccessible.0))
    }

    fn GetPatternProvider(&self, id: UIA_PATTERN_ID) -> Result<IUnknown> {
        let t = self.tree()?;
        let offered = match self.index().map(|i| &t.items[i]) {
            None => id == UIA_SelectionPatternId && t.items.iter().any(|it| it.state & STATE_SYSTEM_SELECTABLE != 0),
            Some(it) => match id {
                // A tab is selected, not invoked.
                UIA_InvokePatternId => !it.action.is_empty() && it.role != ROLE_SYSTEM_PAGETAB,
                UIA_SelectionItemPatternId => it.state & STATE_SYSTEM_SELECTABLE != 0,
                UIA_ExpandCollapsePatternId => it.expands,
                // Only while on: the model does not tell a button that is off from one that has no such state.
                UIA_TogglePatternId => toggled(it) == ToggleState_On,
                _ => false,
            },
        };
        if offered { Ok(self.to_interface()) } else { none() }
    }

    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> Result<VARIANT> {
        let t = self.tree()?;
        let item = self.index().map(|i| (i, &t.items[i]));
        let state = Accessible::state_of(self.hwnd, &t, self.index());
        let text = |s: &str| if s.is_empty() { VARIANT::default() } else { BSTR::from(s).into() };
        let place_in_set = || item.and_then(|(i, _)| position(&t.items, i));
        Ok(match id {
            UIA_ControlTypePropertyId => control_type(item.map_or(t.role, |(_, it)| it.role)).0.into(),
            UIA_NamePropertyId => text(item.map_or(&t.name, |(_, it)| &it.name)),
            UIA_FullDescriptionPropertyId => text(item.map_or("", |(_, it)| &it.description)),
            UIA_AcceleratorKeyPropertyId => text(item.map_or("", |(_, it)| &it.shortcut)),
            UIA_IsEnabledPropertyId => (state & STATE_SYSTEM_UNAVAILABLE.0 == 0).into(),
            UIA_IsOffscreenPropertyId => (state & (STATE_SYSTEM_OFFSCREEN.0 | STATE_SYSTEM_INVISIBLE.0) != 0).into(),
            UIA_IsKeyboardFocusablePropertyId => (state & STATE_SYSTEM_FOCUSABLE.0 != 0).into(),
            // One element has the focus: an item before the control itself.
            UIA_HasKeyboardFocusPropertyId => (state & STATE_SYSTEM_FOCUSED != 0 && (item.is_some() || t.focus.is_none())).into(),
            UIA_PositionInSetPropertyId => place_in_set().map_or_else(VARIANT::default, |p| (p.0 as i32).into()),
            UIA_SizeOfSetPropertyId => place_in_set().map_or_else(VARIANT::default, |p| (p.1 as i32).into()),
            _ => VARIANT::default(),
        })
    }

    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        if self.item.is_some() { none() } else { unsafe { UiaHostProviderFromHwnd(self.hwnd) } }
    }
}

#[allow(non_snake_case)]
impl IRawElementProviderFragment_Impl for Provider_Impl {
    /// Items the control does not show are skipped, as Windows' bridge skips them.
    fn Navigate(&self, direction: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let t = self.tree()?;
        let seen = |i: &usize| shown(&t.items[*i]);
        let n = t.items.len();
        let to = match (direction, self.index()) {
            (NavigateDirection_Parent, Some(_)) => return self.fragment(&t, None),
            (NavigateDirection_FirstChild, None) => (0..n).find(seen),
            (NavigateDirection_LastChild, None) => (0..n).rfind(seen),
            (NavigateDirection_NextSibling, Some(i)) => (i + 1..n).find(seen),
            (NavigateDirection_PreviousSibling, Some(i)) => (0..i).rfind(seen),
            _ => None,
        };
        if to.is_some() { self.fragment(&t, to) } else { none() }
    }

    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        match self.index() {
            // The window's own id serves the control.
            None => Ok(std::ptr::null_mut()),
            i => array(VT_I4, &[UiaAppendRuntimeId as i32, child_id(i)], |v| v as *const i32 as _),
        }
    }

    fn BoundingRectangle(&self) -> Result<UiaRect> {
        let t = self.tree()?;
        if self.index().is_some_and(|i| !shown(&t.items[i])) {
            return Ok(UiaRect::default());
        }
        let r: RECT = place(self.hwnd, &t, self.index())?;
        Ok(UiaRect { left: r.left.into(), top: r.top.into(), width: (r.right - r.left).into(), height: (r.bottom - r.top).into() })
    }

    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    /// The control takes the keyboard; which item then has it is the control's to say.
    fn SetFocus(&self) -> Result<()> {
        if !self.tree()?.focusable {
            return failed(UIA_E_INVALIDOPERATION);
        }
        unsafe { SetFocus(Some(self.hwnd))? };
        if self.index().is_none_or(|i| self.tree().is_ok_and(|t| t.focus == Some(i))) { Ok(()) } else { failed(UIA_E_INVALIDOPERATION) }
    }

    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Provider { hwnd: self.hwnd, item: None }.into())
    }
}

#[allow(non_snake_case)]
impl IRawElementProviderFragmentRoot_Impl for Provider_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let t = self.tree()?;
        self.fragment(&t, item_at(self.hwnd, &t, x as i32, y as i32))
    }

    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let t = self.tree()?;
        match t.focus.filter(|&f| f < t.items.len() && Accessible::state_of(self.hwnd, &t, Some(f)) & STATE_SYSTEM_FOCUSED != 0) {
            None => none(),
            f => self.fragment(&t, f),
        }
    }
}

#[allow(non_snake_case)]
impl IInvokeProvider_Impl for Provider_Impl {
    fn Invoke(&self) -> Result<()> {
        self.act(WM_ACC_INVOKE)
    }
}

#[allow(non_snake_case)]
impl ISelectionProvider_Impl for Provider_Impl {
    fn GetSelection(&self) -> Result<*mut SAFEARRAY> {
        let t = self.tree()?;
        let on = |&i: &usize| t.items[i].state & STATE_SYSTEM_SELECTED != 0;
        let picked: Vec<IUnknown> = (0..t.items.len()).filter(on).map(|i| Provider::simple(self.hwnd, &t, Some(i)).cast()).collect::<Result<_>>()?;
        array(VT_UNKNOWN, &picked, |p| p.as_raw())
    }

    // shortcut: Home alone takes several (Ctrl+click), and its items refuse AddToSelection; a Tree field when a reader needs it.
    fn CanSelectMultiple(&self) -> Result<BOOL> {
        Ok(false.into())
    }

    fn IsSelectionRequired(&self) -> Result<BOOL> {
        Ok((self.tree()?.role == ROLE_SYSTEM_PAGETABLIST).into())
    }
}

#[allow(non_snake_case)]
impl ISelectionItemProvider_Impl for Provider_Impl {
    fn Select(&self) -> Result<()> {
        self.act(WM_ACC_SELECT)
    }

    fn AddToSelection(&self) -> Result<()> {
        if self.selected()? { Ok(()) } else { failed(UIA_E_INVALIDOPERATION) }
    }

    fn RemoveFromSelection(&self) -> Result<()> {
        if self.selected()? { failed(UIA_E_INVALIDOPERATION) } else { Ok(()) }
    }

    fn IsSelected(&self) -> Result<BOOL> {
        Ok(self.selected()?.into())
    }

    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        Ok(Provider { hwnd: self.hwnd, item: None }.into())
    }
}

#[allow(non_snake_case)]
impl IExpandCollapseProvider_Impl for Provider_Impl {
    fn Expand(&self) -> Result<()> {
        self.act(WM_ACC_EXPAND)?;
        EXPANDED.set((self.hwnd.0 as isize, self.index().unwrap_or_default()));
        Ok(())
    }

    fn Collapse(&self) -> Result<()> {
        if self.ExpandCollapseState()? == ExpandCollapseState_Expanded { unsafe { EndMenu() } } else { Ok(()) }
    }

    fn ExpandCollapseState(&self) -> Result<ExpandCollapseState> {
        let ours = Some(EXPANDED.get()) == self.index().map(|i| (self.hwnd.0 as isize, i));
        Ok(if ours && menu_open() { ExpandCollapseState_Expanded } else { ExpandCollapseState_Collapsed })
    }
}

#[allow(non_snake_case)]
impl IToggleProvider_Impl for Provider_Impl {
    fn Toggle(&self) -> Result<()> {
        self.act(WM_ACC_INVOKE)
    }

    fn ToggleState(&self) -> Result<ToggleState> {
        let t = self.tree()?;
        Ok(self.index().map_or(ToggleState_Off, |i| toggled(&t.items[i])))
    }
}
