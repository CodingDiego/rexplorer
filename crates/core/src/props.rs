//! The properties kept inside a file that Explorer's details pane edits in place (title, subject, tags, authors,
//! comments, rating), through the shell's property handler for the file's type.
//! Call it off the UI thread, in an STA (Office's handler is apartment-threaded), and never keep a store: an open
//! read-write store holds the file against every other program.
use std::path::Path;

use windows::Win32::Foundation::{ERROR_SHARING_VIOLATION, PROPERTYKEY, S_OK, STG_E_LOCKVIOLATION, STG_E_SHAREVIOLATION};
use windows::Win32::System::Com::StructuredStorage::{
    InitPropVariantFromStringAsVector, PROPVARIANT, PropVariantToStringVectorAlloc, PropVariantToUInt32WithDefault,
};
use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx};
use windows::Win32::UI::Shell::PropertiesSystem::{
    GETPROPERTYSTOREFLAGS, GPS_DEFAULT, GPS_READWRITE, IPropertyDescription, IPropertyStore, IPropertyStoreCapabilities, PDTF_ISINNATE,
    PSCoerceToCanonicalValue, PSGetPropertyDescriptionByName, PSLookupPropertyHandlerCLSID, SHGetPropertyStoreFromParsingName,
};
use windows::Win32::UI::Shell::{SHCNE_UPDATEITEM, SHCNF_PATHW, SHChangeNotify};
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, Result, w};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Title,
    Subject,
    Tags,
    Authors,
    Comments,
    Rating,
}

pub const FIELDS: [Field; 6] = [Field::Title, Field::Subject, Field::Tags, Field::Authors, Field::Comments, Field::Rating];

impl Field {
    fn name(self) -> PCWSTR {
        match self {
            Field::Title => w!("System.Title"),
            Field::Subject => w!("System.Subject"),
            Field::Tags => w!("System.Keywords"),
            Field::Authors => w!("System.Author"),
            Field::Comments => w!("System.Comment"),
            Field::Rating => w!("System.Rating"),
        }
    }

    /// Its key, and whether Windows lets anyone set it (not one it works out by itself, as the size).
    fn key(self) -> Result<(PROPERTYKEY, bool)> {
        unsafe {
            let mut p = std::ptr::null_mut();
            PSGetPropertyDescriptionByName(self.name(), &IPropertyDescription::IID, &mut p)?;
            let d = IPropertyDescription::from_raw(p);
            let mut key = PROPERTYKEY::default();
            d.GetPropertyKey(&mut key)?;
            Ok((key, d.GetTypeFlags(PDTF_ISINNATE)?.0 & PDTF_ISINNATE.0 == 0))
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Value {
    pub field: Field,
    /// "" when the file has none; several tags or authors as "a; b"; a rating as its stars, "1" to "5".
    pub text: String,
    pub editable: bool,
}

/// The stars Windows shows for a System.Rating (0 to 99).
fn stars(rating: u32) -> u32 {
    match rating {
        0 => 0,
        1..=12 => 1,
        13..=37 => 2,
        38..=62 => 3,
        63..=87 => 4,
        _ => 5,
    }
}

/// The System.Rating Windows writes for each number of stars.
const RATINGS: [u32; 6] = [0, 1, 25, 50, 75, 99];

fn open(path: &Path, flags: GETPROPERTYSTOREFLAGS) -> Result<IPropertyStore> {
    let name = HSTRING::from(path.as_os_str());
    let once = || unsafe { SHGetPropertyStoreFromParsingName(&name, None::<&IBindCtx>, flags) };
    // The pane's own thumbnail and dimensions, and a virus scan after a write, have the file open for a moment.
    for _ in 0..5 {
        match once() {
            Err(e) if [STG_E_SHAREVIOLATION, STG_E_LOCKVIOLATION, ERROR_SHARING_VIOLATION.to_hresult()].contains(&e.code()) => {
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            r => return r,
        }
    }
    once()
}

fn text_of(field: Field, v: &PROPVARIANT) -> String {
    if field == Field::Rating {
        let n = stars(unsafe { PropVariantToUInt32WithDefault(v, 0) });
        return if n == 0 { String::new() } else { n.to_string() };
    }
    let (mut list, mut n) = (std::ptr::null_mut::<PWSTR>(), 0u32);
    unsafe {
        // One string or a list of them: a list either way.
        if PropVariantToStringVectorAlloc(v, &mut list, &mut n).is_err() || list.is_null() {
            return String::new();
        }
        let all: Vec<String> = (0..n as usize).map(|i| crate::com::take_cotaskmem_string(*list.add(i))).filter(|s| !s.is_empty()).collect();
        CoTaskMemFree(Some(list as *const _));
        all.join("; ")
    }
}

/// The fields the file at `path` has or can take, in the pane's order; `editable` where its type has a handler that
/// writes them and the file is not read-only. Nothing for a type Windows keeps no such properties in. The file is not
/// opened for writing: looking at it must not get in another program's way, so one in use is told by `write` alone.
pub fn read(path: &Path) -> Vec<Value> {
    let Ok(store) = open(path, GPS_DEFAULT) else { return Vec::new() };
    // Without a handler the store is Windows' own, which calls every property writable and writes none.
    let handled = unsafe { PSLookupPropertyHandlerCLSID(&HSTRING::from(path.as_os_str())) }.is_ok();
    let writable = handled && std::fs::metadata(path).is_ok_and(|m| !m.permissions().readonly());
    // A handler without it takes every property it knows.
    let can = store.cast::<IPropertyStoreCapabilities>().ok();
    let value = |field: Field| {
        let (key, settable) = field.key().ok()?;
        let text = unsafe { store.GetValue(&key) }.map(|v| text_of(field, &v)).unwrap_or_default();
        let editable = writable && settable && can.as_ref().is_none_or(|c| unsafe { c.IsPropertyWritable(&key) } == S_OK);
        (editable || !text.is_empty()).then_some(Value { field, text, editable })
    };
    FIELDS.into_iter().filter_map(value).collect()
}

/// Puts `text` (as `Value::text` reads; "" removes it) into the file.
pub fn write(path: &Path, field: Field, text: &str) -> Result<()> {
    let (key, _) = field.key()?;
    let text = text.trim();
    let mut v = match field {
        Field::Rating => match RATINGS[text.parse::<usize>().unwrap_or(0).min(5)] {
            0 => PROPVARIANT::default(),
            n => PROPVARIANT::from(n),
        },
        _ if text.is_empty() => PROPVARIANT::default(),
        Field::Tags | Field::Authors => unsafe { InitPropVariantFromStringAsVector(&HSTRING::from(text))? },
        _ => PROPVARIANT::from(text),
    };
    unsafe {
        if !v.is_empty() {
            PSCoerceToCanonicalValue(&key, &mut v)?;
        }
        let store = open(path, GPS_READWRITE)?;
        store.SetValue(&key, &v)?;
        store.Commit()?;
        drop(store);
        // The handler swaps a new file in, which no folder window hears of by itself: its size and date stayed the old.
        SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(HSTRING::from(path.as_os_str()).as_ptr() as *const _), None);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::com::ComInit;
    use std::path::PathBuf;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rexplorer-props-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A 16 x 16 picture, by Windows' own encoder.
    fn jpeg(path: &Path) {
        use windows::Win32::Foundation::GENERIC_WRITE;
        use windows::Win32::Graphics::Imaging::*;
        use windows::Win32::System::Com::StructuredStorage::IPropertyBag2;
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
        unsafe {
            let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let s = f.CreateStream().unwrap();
            s.InitializeFromFilename(&HSTRING::from(path.as_os_str()), GENERIC_WRITE.0).unwrap();
            let enc = f.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null()).unwrap();
            enc.Initialize(&s, WICBitmapEncoderNoCache).unwrap();
            let mut frame = None;
            enc.CreateNewFrame(&mut frame, std::ptr::null_mut()).unwrap();
            let frame = frame.unwrap();
            frame.Initialize(None::<&IPropertyBag2>).unwrap();
            frame.SetSize(16, 16).unwrap();
            let mut format = GUID_WICPixelFormat24bppBGR;
            frame.SetPixelFormat(&mut format).unwrap();
            frame.WritePixels(16, 48, &[0x80u8; 16 * 48]).unwrap();
            frame.Commit().unwrap();
            enc.Commit().unwrap();
        }
    }

    /// The text of `field` in the file, read by a store of its own that cannot write.
    fn held(path: &Path, field: Field) -> String {
        let v = unsafe { open(path, GPS_DEFAULT).unwrap().GetValue(&field.key().unwrap().0).unwrap() };
        text_of(field, &v)
    }

    #[test]
    fn every_field_is_written_to_a_jpeg_and_removed() {
        let _com = ComInit::sta();
        let d = dir("jpeg");
        let p = d.join("a.jpg");
        jpeg(&p);
        let now = || (std::fs::read(&p).unwrap(), std::fs::metadata(&p).unwrap().modified().unwrap());
        let before = now();
        let fresh = read(&p);
        assert_eq!(fresh.iter().map(|v| v.field).collect::<Vec<_>>(), FIELDS);
        assert!(fresh.iter().all(|v| v.editable && v.text.is_empty()), "{fresh:?}");
        assert!(before == now(), "looking changes nothing");

        let set = [
            (Field::Title, "Sea, \u{f1} and \u{2602}", "Sea, \u{f1} and \u{2602}"),
            (Field::Subject, "Holidays", "Holidays"),
            (Field::Tags, "sun; sea;;  two words ", "sun; sea; two words"),
            (Field::Authors, "Ana; Luis", "Ana; Luis"),
            (Field::Comments, "line 1\r\nline 2", "line 1\r\nline 2"),
            (Field::Rating, "4", "4"),
        ];
        for (field, text, want) in set {
            write(&p, field, text).unwrap();
            assert_eq!(held(&p, field), want);
        }
        assert_eq!(read(&p).into_iter().map(|v| v.text).collect::<Vec<_>>(), set.map(|s| s.2), "one does not undo another");
        for field in FIELDS {
            write(&p, field, "").unwrap();
            assert_eq!(held(&p, field), "", "{field:?}");
        }
        std::fs::rename(&p, d.join("b.jpg")).expect("no store is left open");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_that_cannot_be_written_is_shown_and_refused() {
        use std::os::windows::fs::OpenOptionsExt;
        let _com = ComInit::sta();
        let d = dir("refused");
        let p = d.join("a.jpg");
        jpeg(&p);
        write(&p, Field::Title, "kept").unwrap();
        let lock = |on: bool| {
            let mut a = std::fs::metadata(&p).unwrap().permissions();
            a.set_readonly(on);
            std::fs::set_permissions(&p, a).unwrap();
        };
        lock(true);
        let shown = read(&p);
        assert_eq!((shown[0].field, shown[0].text.as_str()), (Field::Title, "kept"));
        assert!(shown.iter().all(|v| !v.editable), "{shown:?}");
        assert!(write(&p, Field::Title, "new").is_err());
        lock(false);
        assert_eq!(held(&p, Field::Title), "kept");
        // Another program has it open and lets nobody write: looking does not ask to, only the write is refused.
        let other = std::fs::OpenOptions::new().read(true).share_mode(1).open(&p).unwrap();
        let shown = read(&p);
        assert_eq!((shown.len(), shown[0].text.as_str()), (FIELDS.len(), "kept"));
        assert!(shown.iter().all(|v| v.editable), "{shown:?}");
        assert!(write(&p, Field::Title, "new").is_err());
        drop(other);
        assert_eq!(held(&p, Field::Title), "kept");
        // No handler: nothing to show, nothing to edit.
        let t = d.join("a.rexnone");
        std::fs::write(&t, "x").unwrap();
        assert_eq!(read(&t), []);
        assert!(write(&t, Field::Title, "new").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ratings_round_trip() {
        assert_eq!(RATINGS.map(stars), [0, 1, 2, 3, 4, 5]);
    }
}
