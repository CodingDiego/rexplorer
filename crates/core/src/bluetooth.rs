//! The radio under `obex.rs`: the devices paired with this PC, and a connection to one's Object Push service. Winsock,
//! not WinRT: `connect` looks the service up by its class, and the socket is a plain `Read + Write`.
//! A device's name and address are shown to the user and go nowhere else: `Device` has no `Debug` on purpose.

use std::io::{self, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::os::windows::io::{AsRawSocket, FromRawSocket};
use std::sync::{Once, mpsc};
use std::time::{Duration, Instant};

use windows::Win32::Devices::Bluetooth::{
    AF_BTH, BLUETOOTH_DEVICE_INFO, BLUETOOTH_DEVICE_SEARCH_PARAMS, BLUETOOTH_FIND_RADIO_PARAMS, BTHPROTO_RFCOMM, SO_BTH_AUTHENTICATE, SO_BTH_ENCRYPT, SOCKADDR_BTH,
    SOL_RFCOMM,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Networking::WinSock::{
    FD_SET, SOCK_STREAM, SOCKADDR, SOCKET, TIMEVAL, WSA_FLAG_NO_HANDLE_INHERIT, WSA_FLAG_OVERLAPPED, WSADATA, WSAEACCES, WSAEADDRNOTAVAIL,
    WSAEHOSTDOWN, WSASERVICE_NOT_FOUND, WSASocketW, WSAStartup, connect as winsock_connect, select, setsockopt,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::core::{BOOL, GUID, s, w};

use crate::obex::{Failure, PATIENCE};

/// Object Push, 0x1105 on Bluetooth's base UUID.
const OBJECT_PUSH: GUID = GUID::from_u128(0x00001105_0000_1000_8000_00805F9B34FB);
/// How often Cancel is looked at while the radio has nothing.
const TICK: Duration = Duration::from_millis(50);
/// (level, option) of a socket that connects only over a link authenticated and encrypted with the pairing's key: any
/// device can claim a paired one's address, none has its key.
const PAIRED_ONLY: [(u32, u32); 2] = [(SOL_RFCOMM, SO_BTH_AUTHENTICATE), (SOL_RFCOMM, SO_BTH_ENCRYPT)];

pub struct Device {
    /// The name Windows gives it.
    pub name: String,
    address: u64,
    class: u32,
}

impl Device {
    /// A phone or a computer, which may take files; a headset or a mouse does not.
    fn takes_files(&self) -> bool {
        matches!((self.class >> 8) & 0x1F, 1 | 2)
    }
}

/// The devices paired with this PC, from what Windows remembers: nothing is searched for and no device is asked. None
/// without a Bluetooth radio, or with it off.
pub fn paired() -> Option<Vec<Device>> {
    type FindRadio = unsafe extern "system" fn(*const BLUETOOTH_FIND_RADIO_PARAMS, *mut HANDLE) -> isize;
    type FindFirst = unsafe extern "system" fn(*const BLUETOOTH_DEVICE_SEARCH_PARAMS, *mut BLUETOOTH_DEVICE_INFO) -> isize;
    type FindNext = unsafe extern "system" fn(isize, *mut BLUETOOTH_DEVICE_INFO) -> BOOL;
    type Close = unsafe extern "system" fn(isize) -> BOOL;
    unsafe {
        // Not linked: a Windows Server without Bluetooth may lack the DLL, and rexplorer would not start there.
        let dll = LoadLibraryExW(w!("bluetoothapis.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let find_radio: FindRadio = std::mem::transmute(GetProcAddress(dll, s!("BluetoothFindFirstRadio"))?);
        let close_radio: Close = std::mem::transmute(GetProcAddress(dll, s!("BluetoothFindRadioClose"))?);
        let find_first: FindFirst = std::mem::transmute(GetProcAddress(dll, s!("BluetoothFindFirstDevice"))?);
        let find_next: FindNext = std::mem::transmute(GetProcAddress(dll, s!("BluetoothFindNextDevice"))?);
        let close: Close = std::mem::transmute(GetProcAddress(dll, s!("BluetoothFindDeviceClose"))?);

        let mut radio = HANDLE::default();
        let found = find_radio(&BLUETOOTH_FIND_RADIO_PARAMS { dwSize: size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32 }, &mut radio);
        if found == 0 {
            return None;
        }
        let _ = CloseHandle(radio);
        let _ = close_radio(found);

        // Paired ones only, and no inquiry (which would look for devices around).
        let search = BLUETOOTH_DEVICE_SEARCH_PARAMS {
            dwSize: size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
            fReturnAuthenticated: true.into(),
            ..Default::default()
        };
        let mut info = BLUETOOTH_DEVICE_INFO { dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32, ..Default::default() };
        let mut devices = Vec::new();
        let find = find_first(&search, &mut info);
        if find != 0 {
            loop {
                devices.push(device(&info));
                if !find_next(find, &mut info).as_bool() {
                    break;
                }
            }
            let _ = close(find);
        }
        // Phones and computers first, by name.
        devices.sort_by_key(|d| (!d.takes_files(), d.name.to_lowercase()));
        Some(devices)
    }
}

fn device(info: &BLUETOOTH_DEVICE_INFO) -> Device {
    let address = unsafe { info.Address.Anonymous.ullLong };
    let len = info.szName.iter().position(|&c| c == 0).unwrap_or(info.szName.len());
    let name = String::from_utf16_lossy(&info.szName[..len]).replace(unshown, " ").trim().to_string();
    Device { name: if name.is_empty() { format!("{address:012X}") } else { name }, address, class: info.ulClassofDevice }
}

/// What a device may not put in its name, which it chose: line breaks, the characters that reorder the text around them
/// (marks, embeddings, overrides, isolates) and the zero-width ones. The two joiners (U+200C, U+200D) stay: emoji and
/// Persian are written with them. Other invisible characters stay too: with them a name can only look blank.
fn unshown(c: char) -> bool {
    c.is_control() || matches!(c, '\u{AD}' | '\u{61C}' | '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}')
}

/// Connects to `device`'s Object Push service; `go_on` false cancels.
pub fn connect(device: &Device, go_on: &dyn Fn(u64) -> bool) -> Result<Stream, Failure> {
    // Port 0: Windows asks the device for the service's port.
    let name = SOCKADDR_BTH { addressFamily: AF_BTH, btAddr: device.address, serviceClassId: OBJECT_PUSH, port: 0 };
    dialed(move || dial(i32::from(AF_BTH), BTHPROTO_RFCOMM as i32, &PAIRED_ONLY, &name), PATIENCE, go_on)
}

/// Runs `dial` on a thread of its own: nothing interrupts Winsock's connect, which waits many seconds for a device that
/// is off. One cancelled or past `patience` is left to end by itself, and closes its socket then.
fn dialed(dial: impl FnOnce() -> io::Result<Stream> + Send + 'static, patience: Duration, go_on: &dyn Fn(u64) -> bool) -> Result<Stream, Failure> {
    let deadline = Instant::now() + patience;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || tx.send(dial()));
    loop {
        match rx.recv_timeout(TICK) {
            Ok(r) => return r.map_err(connect_failure),
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(Failure::Lost),
            Err(mpsc::RecvTimeoutError::Timeout) if !go_on(0) => return Err(Failure::Cancelled),
            Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() >= deadline => return Err(Failure::TimedOut),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

/// Winsock's errors for a device that answers but has no such service (Microsoft's "Bluetooth and connect": no valid
/// port, or RFCOMM's DM response), and for one whose pairing did not hold; the others are the way to it.
fn connect_failure(e: io::Error) -> Failure {
    match e.raw_os_error() {
        Some(c) if [WSAEADDRNOTAVAIL.0, WSAEHOSTDOWN.0, WSASERVICE_NOT_FOUND.0].contains(&c) => Failure::NoService(e),
        Some(c) if c == WSAEACCES.0 => Failure::Unpaired(e),
        _ => Failure::Unreachable(e),
    }
}

/// A stream socket of `family` connected to `name`, its SOCKADDR.
fn dial<A>(family: i32, protocol: i32, options: &[(u32, u32)], name: &A) -> io::Result<Stream> {
    let s = socket(family, protocol, options)?;
    if unsafe { winsock_connect(SOCKET(s.as_raw_socket() as usize), (name as *const A).cast::<SOCKADDR>(), size_of::<A>() as i32) } != 0 {
        return Err(io::Error::last_os_error());
    }
    s.set_nonblocking(true)?;
    Ok(Stream(s))
}

/// An unconnected stream socket with each of `options` (level, name) on; none when Windows refuses one.
fn socket(family: i32, protocol: i32, options: &[(u32, u32)]) -> io::Result<TcpStream> {
    static WINSOCK: Once = Once::new();
    WINSOCK.call_once(|| {
        let _ = unsafe { WSAStartup(0x0202, &mut WSADATA::default()) };
    });
    unsafe {
        // Not inherited: a program started meanwhile would keep the connection open.
        let s = WSASocketW(family, SOCK_STREAM.0, protocol, None, 0, WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT).map_err(|_| io::Error::last_os_error())?;
        // The standard library's socket type, for its reads, writes and close; nothing in those is TCP's.
        let owned = TcpStream::from_raw_socket(s.0 as u64);
        for &(level, option) in options {
            if setsockopt(s, level as i32, option as i32, Some(&1u32.to_ne_bytes())) != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(owned)
    }
}

/// A connected socket that gives `WouldBlock` when nothing moved for `TICK`.
pub struct Stream(TcpStream);

impl Stream {
    /// Waits up to `TICK` until the socket can be read (or written).
    fn wait(&self, write: bool) -> io::Error {
        let mut set = FD_SET { fd_count: 1, ..Default::default() };
        set.fd_array[0] = SOCKET(self.0.as_raw_socket() as usize);
        let time = TIMEVAL { tv_sec: 0, tv_usec: TICK.as_micros() as i32 };
        let set: *mut FD_SET = &mut set;
        if unsafe { select(0, (!write).then_some(set), write.then_some(set), None, Some(&time)) } < 0 { io::Error::last_os_error() } else { ErrorKind::WouldBlock.into() }
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf).map_err(|e| if e.kind() == ErrorKind::WouldBlock { self.wait(false) } else { e })
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf).map_err(|e| if e.kind() == ErrorKind::WouldBlock { self.wait(true) } else { e })
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use windows::Win32::Networking::WinSock::{AF_INET, IN_ADDR, IN_ADDR_0, IPPROTO_TCP, SO_KEEPALIVE, SOCKADDR_IN, SOL_SOCKET, WSAECONNREFUSED, WSAETIMEDOUT};

    fn loopback(port: u16) -> io::Result<Stream> {
        let sin_addr = IN_ADDR { S_un: IN_ADDR_0 { S_addr: u32::from_ne_bytes([127, 0, 0, 1]) } };
        dial(i32::from(AF_INET.0), IPPROTO_TCP.0, &[], &SOCKADDR_IN { sin_family: AF_INET, sin_port: port.to_be(), sin_addr, sin_zero: [0; 8] })
    }

    /// The real list. Without a radio (a hosted runner) this shows only that `paired` says so and returns. No name in a
    /// message: the list is the user's.
    #[test]
    fn this_pcs_list_comes_quickly_and_can_be_shown() {
        let start = Instant::now();
        let list = paired().unwrap_or_default();
        assert!(list.iter().all(|d| !d.name.trim().is_empty() && !d.name.contains(unshown)), "a name that cannot be shown");
        assert!(list.is_sorted_by_key(|d| !d.takes_files()));
        // An inquiry takes 10 s and more.
        assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
    }

    #[test]
    fn a_device_is_named_as_windows_names_it() {
        let mut info = BLUETOOTH_DEVICE_INFO { ulClassofDevice: 0x5A020C, ..Default::default() };
        info.Address.Anonymous.ullLong = 0x0011_2233_4455;
        assert_eq!(device(&info).name, "001122334455");
        for (i, c) in "Made\nup ñ".encode_utf16().enumerate() {
            info.szName[i] = c;
        }
        let d = device(&info);
        assert_eq!((d.name.as_str(), d.takes_files(), d.address), ("Made up ñ", true, 0x0011_2233_4455));
        info.szName = [0; 248];
        for (i, c) in "\u{202E}gpj\u{2066}.\u{200B}ph\u{FEFF}one \u{1F468}\u{200D}\u{1F469}\u{200F}".encode_utf16().enumerate() {
            info.szName[i] = c;
        }
        assert_eq!(device(&info).name, "gpj . ph one \u{1F468}\u{200D}\u{1F469}");
        info.szName = [u16::from(b'x'); 248];
        info.ulClassofDevice = 0x240404; // a headset
        assert_eq!((device(&info).name.len(), device(&info).takes_files()), (248, false));
        // Winsock reads the structure's bytes.
        assert_eq!(size_of::<SOCKADDR_BTH>(), 30);
    }

    #[test]
    fn the_socket_waits_a_moment_at_a_time_and_carries_a_file() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut here = loopback(l.local_addr().unwrap().port()).unwrap();
        let mut there = l.accept().unwrap().0;
        let start = Instant::now();
        assert_eq!(here.read(&mut [0; 4]).unwrap_err().kind(), ErrorKind::WouldBlock);
        assert!(start.elapsed() >= TICK / 2, "the wait is not a spin");
        there.write_all(b"ok").unwrap();
        let mut got = [0; 4];
        let n = loop {
            match here.read(&mut got) {
                Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                r => break r.unwrap(),
            }
        };
        assert_eq!(&got[..n], b"ok");
        // Nobody reads: the socket fills up, and the write waits a moment too.
        let full = (0..10_000).find_map(|_| here.write(&[0; 0x10000]).err()).unwrap();
        assert_eq!(full.kind(), ErrorKind::WouldBlock);
        drop(there);
    }

    #[test]
    fn a_socket_without_its_options_is_no_socket() {
        let tcp = |options: &[(u32, u32)]| socket(i32::from(AF_INET.0), IPPROTO_TCP.0, options);
        let keep = (SOL_SOCKET as u32, SO_KEEPALIVE as u32);
        assert!(tcp(&[keep]).is_ok());
        assert!(tcp(&[keep, (keep.0, 0x7FFF)]).is_err());
        // The real options on a real socket, which no device hears of until it connects. Only a PC with a radio has one.
        if paired().is_some() {
            assert!(socket(i32::from(AF_BTH), BTHPROTO_RFCOMM as i32, &PAIRED_ONLY).is_ok());
        }
    }

    #[test]
    fn connecting_can_be_cancelled_and_says_why_it_failed() {
        // Bound and closed again: nothing listens there.
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let r = dialed(move || loopback(port), PATIENCE, &|_| true);
        assert!(matches!(&r, Err(Failure::Unreachable(e)) if e.raw_os_error() == Some(WSAECONNREFUSED.0)));
        // Windows completes a connection to a local listener that never accepts, so what never answers is a sleep here.
        let silent = || {
            std::thread::sleep(Duration::from_secs(3));
            Err(ErrorKind::Other.into())
        };
        let start = Instant::now();
        assert!(matches!(dialed(silent, PATIENCE, &|_| false), Err(Failure::Cancelled)));
        assert!(matches!(dialed(silent, Duration::from_millis(200), &|_| true), Err(Failure::TimedOut)));
        assert!((Duration::from_millis(200)..Duration::from_secs(2)).contains(&start.elapsed()), "{:?}", start.elapsed());
        let failure = |c| connect_failure(io::Error::from_raw_os_error(c));
        for c in [WSAEADDRNOTAVAIL, WSAEHOSTDOWN, WSASERVICE_NOT_FOUND] {
            assert!(matches!(failure(c.0), Failure::NoService(e) if e.raw_os_error() == Some(c.0)), "{}", c.0);
        }
        assert!(matches!(failure(WSAEACCES.0), Failure::Unpaired(e) if e.raw_os_error() == Some(WSAEACCES.0)));
        assert!(matches!(failure(WSAETIMEDOUT.0), Failure::Unreachable(_)));
    }
}
