//! A drop-down of suggestions under an Edit, the system's own (IAutoComplete2) over a list we hand it.
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::{HWND, S_FALSE, S_OK};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemAlloc, IEnumString, IEnumString_Impl};
use windows::Win32::UI::Shell::{ACO_AUTOSUGGEST, ACO_UPDOWNKEYDROPSLIST, CLSID_AutoComplete, IAutoComplete2};
use windows::core::{HRESULT, PCWSTR, PWSTR, Result, implement};

/// The suggestions, read again at every `Reset` so a change is offered at once. The control calls `Reset` and `Next` on
/// a thread of its own: the owner's thread writes the list, the enumerator only copies it.
pub type Items = Arc<Mutex<Vec<String>>>;

#[implement(IEnumString)]
struct Enum {
    items: Items,
    /// What `Reset` copied, and the next one to hand out.
    shown: Mutex<(Vec<String>, usize)>,
}

// The control calls from any thread (`#[implement]` objects are agile): every field must be safe for that.
const _: fn() = || {
    fn agile<T: Send + Sync>() {}
    agile::<Enum>();
};

fn copy(items: &Items) -> Vec<String> {
    items.lock().map(|v| v.clone()).unwrap_or_default()
}

#[allow(non_snake_case)] // the COM method names
impl IEnumString_Impl for Enum_Impl {
    fn Next(&self, celt: u32, rgelt: *mut PWSTR, pceltfetched: *mut u32) -> HRESULT {
        let Ok(mut guard) = self.shown.lock() else { return S_FALSE };
        let (shown, pos) = &mut *guard;
        let mut got = 0u32;
        while got < celt {
            let Some(s) = shown.get(*pos) else { break };
            let wide: Vec<u16> = s.encode_utf16().chain(Some(0)).collect();
            // The control frees each string with CoTaskMemFree.
            let mem = unsafe { CoTaskMemAlloc(wide.len() * 2) } as *mut u16;
            if mem.is_null() {
                break;
            }
            unsafe {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), mem, wide.len());
                *rgelt.add(got as usize) = PWSTR(mem);
            }
            got += 1;
            *pos += 1;
        }
        if !pceltfetched.is_null() {
            unsafe { *pceltfetched = got };
        }
        if got == celt { S_OK } else { S_FALSE }
    }

    fn Skip(&self, celt: u32) -> HRESULT {
        let Ok(mut guard) = self.shown.lock() else { return S_FALSE };
        guard.1 += celt as usize;
        if guard.1 <= guard.0.len() { S_OK } else { S_FALSE }
    }

    fn Reset(&self) -> Result<()> {
        let list = copy(&self.items);
        if let Ok(mut guard) = self.shown.lock() {
            *guard = (list, 0);
        }
        Ok(())
    }

    fn Clone(&self) -> Result<IEnumString> {
        // The copy lists what this one listed, from where it stands.
        let shown = self.shown.lock().map(|g| g.clone()).unwrap_or_default();
        Ok(Enum { items: self.items.clone(), shown: Mutex::new(shown) }.into())
    }
}

fn enumerator(items: Items) -> IEnumString {
    Enum { items, shown: Mutex::default() }.into()
}

/// Gives `edit` the system's suggestion drop-down over `items`: suggested without appending, and Down in the empty box
/// opens it. OLE must be initialized on the calling thread.
pub fn attach(edit: HWND, items: Items) -> Result<()> {
    unsafe {
        let ac: IAutoComplete2 = CoCreateInstance(&CLSID_AutoComplete, None, CLSCTX_INPROC_SERVER)?;
        ac.Init(edit, &enumerator(items), PCWSTR::null(), PCWSTR::null())?;
        ac.SetOptions((ACO_AUTOSUGGEST.0 | ACO_UPDOWNKEYDROPSLIST.0) as u32)?;
        // The box keeps using it for as long as it lives.
        std::mem::forget(ac);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::core::Interface;

    fn take(e: &IEnumString, n: u32) -> (HRESULT, Vec<String>) {
        let mut out = vec![PWSTR::null(); n as usize];
        let mut got = 0;
        let hr = unsafe { e.Next(&mut out, Some(&mut got)) };
        let v = out[..got as usize]
            .iter()
            .map(|p| {
                let s = unsafe { p.to_string() }.unwrap_or_default();
                unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
                s
            })
            .collect();
        (hr, v)
    }

    #[test]
    fn the_enumerator_reads_the_list_again_at_each_reset() {
        let list: Items = Arc::new(Mutex::new(vec!["b".to_string(), "caf\u{e9}".to_string()]));
        let e = enumerator(list.clone());
        unsafe { e.Reset() }.unwrap();
        assert_eq!(take(&e, 5), (S_FALSE, vec!["b".to_string(), "caf\u{e9}".to_string()]));
        assert_eq!(take(&e, 1), (S_FALSE, Vec::new()));
        list.lock().unwrap().insert(0, "a".into());
        unsafe { e.Reset() }.unwrap();
        assert_eq!(take(&e, 1), (S_OK, vec!["a".to_string()]));
        let copy = unsafe { e.Clone() }.unwrap();
        assert_eq!(take(&copy, 5).1, ["b", "caf\u{e9}"], "a copy goes on from where it was copied");
    }

    #[test]
    fn another_thread_can_reset_and_read_while_the_owner_writes() {
        let list: Items = Arc::new(Mutex::new(vec!["a".to_string()]));
        let e = enumerator(list.clone());
        // The control's own thread holds the object as a raw pointer, as COM hands it over.
        let raw = e.as_raw() as usize;
        let reader = std::thread::spawn(move || {
            let raw = raw as *mut std::ffi::c_void;
            let e = unsafe { IEnumString::from_raw_borrowed(&raw) }.unwrap().clone();
            (0..200).map(|_| {
                unsafe { e.Reset() }.unwrap();
                take(&e, 50).1.len()
            }).max()
        });
        for i in 0..200 {
            list.lock().unwrap().push(format!("q{i}"));
        }
        assert!(reader.join().unwrap().is_some_and(|n| n >= 1));
        unsafe { e.Reset() }.unwrap();
        assert_eq!(take(&e, 500).1.len(), 201, "the reader saw the owner's writes");
    }
}
