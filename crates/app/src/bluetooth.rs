//! "Send via Bluetooth" in a file's menu: a picker of the paired devices, the transfer with its progress window, and
//! what came of it. All of it runs on one thread of its own with windows of its own, as Delete's (delete.rs): rexplorer
//! can be used, or closed, meanwhile. Nothing here is logged: the device names are the user's.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::Ordering;

use rexplorer_core::bluetooth;
use rexplorer_core::com::ComInit;
use rexplorer_core::i18n::{tr, trf, trn};
use rexplorer_core::obex::{self, Failure, Session};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

use crate::sftp_view::Bar;

/// Asks for a paired device and sends it the files at `paths`, all of them or, after a message, none.
pub(crate) fn send_files(paths: Vec<String>) {
    // The process outlives its window until the transfer has ended.
    let job = crate::source::job_started();
    std::thread::spawn(move || {
        let _job = job;
        let _com = ComInit::ole();
        // Before a device is asked for: a file gone since the menu opened, or too big, is no reason to connect.
        if let Some((path, e)) = paths.iter().find_map(|p| obex::file_size(Path::new(p)).err().map(|e| (p, e))) {
            return tell(message("", path, 0, paths.len(), Some(Failure::File(e))));
        }
        let devices = bluetooth::paired();
        let names: Option<Vec<&str>> = devices.as_ref().map(|all| all.iter().map(|d| d.name.as_str()).collect());
        match pick(names.as_deref()) {
            Some(Pick::Device(i)) => {
                let Some(d) = devices.unwrap_or_default().into_iter().nth(i) else { return };
                let connecting = trf("bt.connecting", &[("device", &d.name)]);
                let (sent, failed) = transfer(&paths, &connecting, |go_on| bluetooth::connect(&d, go_on));
                tell(message(&d.name, paths.get(sent).map_or("", String::as_str), sent, paths.len(), failed));
            }
            Some(Pick::Settings) => {
                unsafe { ShellExecuteW(None, w!("open"), w!("ms-settings:bluetooth"), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
            }
            None => {}
        }
    });
}

fn tell((text, icon): (String, MESSAGEBOX_STYLE)) {
    unsafe { MessageBoxW(None, &HSTRING::from(text), &title(), crate::rtl::message_box() | MB_OK | icon) };
}

fn title() -> HSTRING {
    HSTRING::from(tr("menu.list.bluetooth"))
}

#[derive(Debug, PartialEq)]
enum Pick {
    /// The place in the list.
    Device(usize),
    Settings,
}

/// The picker: a command link per device's name (None: Bluetooth is off or missing) and one to Windows' Bluetooth
/// settings.
fn pick(devices: Option<&[&str]>) -> Option<Pick> {
    const SETTINGS: i32 = 100;
    const MORE: i32 = 101;
    const FIRST: i32 = 200;
    /// A task dialog does not scroll: what fits a small screen.
    const PAGE: usize = 8;
    let all = devices.unwrap_or_default();
    let heading = HSTRING::from(tr(match devices {
        None => "bt.off",
        Some([]) => "bt.none",
        Some(_) => "bt.pick",
    }));
    let note = HSTRING::from(if all.is_empty() { "" } else { tr("bt.note") });
    let title = title();
    let mut page = 0;
    loop {
        let start = page * PAGE;
        // An `&` in a device's name is no accelerator.
        let mut links: Vec<(i32, HSTRING)> =
            (FIRST..).zip(all).skip(start).take(PAGE).map(|(id, name)| (id, HSTRING::from(name.replace('&', "&&")))).collect();
        if all.len() > PAGE {
            links.push((MORE, HSTRING::from(tr("bt.more"))));
        }
        links.push((SETTINGS, HSTRING::from(tr("bt.settings"))));
        let buttons: Vec<_> = links.iter().map(|(id, t)| TASKDIALOG_BUTTON { nButtonID: *id, pszButtonText: PCWSTR(t.as_ptr()) }).collect();
        let config = TASKDIALOGCONFIG {
            cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
            dwFlags: TDF_USE_COMMAND_LINKS | TDF_ALLOW_DIALOG_CANCELLATION | crate::rtl::task_dialog(),
            dwCommonButtons: TDCBF_CANCEL_BUTTON,
            pszWindowTitle: PCWSTR(title.as_ptr()),
            pszMainInstruction: PCWSTR(heading.as_ptr()),
            pszContent: PCWSTR(note.as_ptr()),
            cButtons: buttons.len() as u32,
            pButtons: buttons.as_ptr(),
            // Enter pressed once more on the menu entry must not send to whatever device comes first.
            nDefaultButton: IDCANCEL.0,
            ..Default::default()
        };
        let mut picked = 0;
        unsafe { TaskDialogIndirect(&config, Some(&mut picked), None, None) }.ok()?;
        match picked {
            SETTINGS => return Some(Pick::Settings),
            MORE => page = if start + PAGE < all.len() { page + 1 } else { 0 },
            _ => return usize::try_from(picked - FIRST).ok().map(Pick::Device),
        }
    }
}

/// Sends the files at `paths` through the connection `connect` makes, one after another, with a progress window:
/// how many arrived, and what stopped the rest.
fn transfer<S: Read + Write>(paths: &[String], connecting: &str, connect: impl FnOnce(&dyn Fn(u64) -> bool) -> Result<S, Failure>) -> (usize, Option<Failure>) {
    let bar = Bar::new(0, tr("menu.list.bluetooth"));
    let line = |text: &str| {
        if let Some(b) = &bar {
            b.line(text);
        }
    };
    let total = paths.iter().filter_map(|p| obex::file_size(Path::new(p)).ok()).sum();
    let cancelled = || bar.as_ref().is_some_and(|b| b.cancel.load(Ordering::Relaxed));
    let go_on = |sent| {
        if let Some(b) = &bar {
            b.set(sent, total);
        }
        !cancelled()
    };
    let mut sent = 0;
    let r = (|| {
        line(connecting);
        let mut s = Session::connect(connect(&go_on)?, obex::PATIENCE, &go_on)?;
        for p in paths.iter().map(Path::new) {
            line(&p.file_name().unwrap_or_default().to_string_lossy());
            s.put_file(p)?;
            sent += 1;
        }
        s.disconnect();
        Ok(())
    })();
    // Whatever ended it after Cancel (the peer may hang up first), it was the user's doing.
    (sent, r.err().map(|e| if cancelled() { Failure::Cancelled } else { e }))
}

/// The message box after `sent` of `total` files went to the device called `device`; `file` is the one that failed.
fn message(device: &str, file: &str, sent: usize, total: usize, failed: Option<Failure>) -> (String, MESSAGEBOX_STYLE) {
    let Some(failure) = failed else {
        return (trn("bt.sent", sent as u64).replace("{device}", device), MB_ICONINFORMATION);
    };
    let to = ("device", &device as &dyn std::fmt::Display);
    let text = match &failure {
        Failure::Cancelled => trf("bt.cancelled", &[to]),
        Failure::Refused(obex::UNSUPPORTED_TYPE) => trf("bt.type", &[to]),
        Failure::Refused(code) => trf("bt.refused", &[to, ("reason", &obex::refusal_name(*code))]),
        Failure::NoService(e) => trf("bt.no_service", &[to, ("error", e)]),
        Failure::Unpaired(e) => trf("bt.unpaired", &[to, ("error", e)]),
        Failure::Unreachable(e) => trf("bt.unreachable", &[to, ("error", e)]),
        Failure::Lost | Failure::BadReply => trf("bt.lost", &[to]),
        Failure::TimedOut => trf("bt.timeout", &[to]),
        Failure::File(e) => trf("bt.file", &[("name", &file), ("error", e)]),
    };
    let some = if total > 1 { format!("\n\n{}", trf("bt.some", &[("n", &sent), ("total", &total)])) } else { String::new() };
    (text + &some, if matches!(failure, Failure::Cancelled) { MB_ICONINFORMATION } else { MB_ICONWARNING })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A device that gives these responses, whatever it is sent.
    struct Canned(std::io::Cursor<Vec<u8>>);

    impl Read for Canned {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.0.read(buf)
        }
    }

    impl Write for Canned {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn files_go_one_after_another_and_the_first_failure_stops_the_rest() {
        let _com = ComInit::ole();
        let dir = std::env::temp_dir().join(format!("rexplorer-bt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let paths: Vec<String> = ["a.txt", "b.txt"].iter().map(|n| dir.join(n).to_string_lossy().into_owned()).collect();
        paths.iter().for_each(|p| std::fs::write(p, "x").unwrap());
        let hello = [0xA0, 0, 7, 0x10, 0, 0x20, 0];
        let send = |rest: &[u8]| transfer(&paths, "", |_| Ok(Canned(std::io::Cursor::new([&hello[..], rest].concat()))));
        assert!(matches!(send(&[0xA0, 0, 3, 0xA0, 0, 3, 0xA0, 0, 3]), (2, None)));
        assert!(matches!(send(&[0xA0, 0, 3, 0xCF, 0, 3]), (1, Some(Failure::Refused(0xCF)))));
        assert!(matches!(send(&[0xA0, 0, 3]), (1, Some(Failure::Lost))));
        assert!(matches!(transfer(&paths, "", |_| Err::<Canned, _>(Failure::Lost)), (0, Some(Failure::Lost))));
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(matches!(send(&[]), (0, Some(Failure::File(_)))));
    }

    #[test]
    fn every_end_has_its_own_words() {
        let e = || std::io::Error::other("why");
        let ends = [
            Failure::Cancelled,
            Failure::Refused(0xC3),
            Failure::Refused(0xCF),
            Failure::NoService(e()),
            Failure::Unpaired(e()),
            Failure::Unreachable(e()),
            Failure::Lost,
            Failure::TimedOut,
            Failure::File(e()),
        ];
        let mut texts: Vec<String> = ends.into_iter().map(|f| message("{n} phone", "C:\\b.txt", 1, 2, Some(f)).0).collect();
        assert!(texts[1].contains("Forbidden") && texts[3..6].iter().all(|t| t.contains("why")) && texts[8].contains("C:\\b.txt"), "{texts:?}");
        assert!(texts.iter().all(|t| t.contains(&trf("bt.some", &[("n", &1), ("total", &2)]))), "{texts:?}");
        assert!(texts[..8].iter().all(|t| t.contains("{n} phone")), "{texts:?}");
        assert_eq!(message("p", "", 0, 1, Some(Failure::Lost)).0, trf("bt.lost", &[("device", &"p")]));
        let (text, icon) = message("{n} phone", "", 2, 2, None);
        assert!(text.contains("{n} phone") && text.contains('2') && icon == MB_ICONINFORMATION, "{text}");
        texts.push(text);
        texts.sort();
        texts.dedup();
        assert_eq!(texts.len(), 10);
    }
}
