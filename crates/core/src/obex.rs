//! OBEX Object Push, the client's side: what a phone speaks to receive a file over Bluetooth. Pure code over a stream
//! (`bluetooth.rs` has the radio's), one request and its response at a time. Every byte the peer sends is hostile: a
//! response is read whole within a time limit, and its length is checked before anything is allocated or read.

use std::io::{self, ErrorKind, Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

const CONNECT: u8 = 0x80;
const DISCONNECT: u8 = 0x81;
const PUT: u8 = 0x02;
const PUT_FINAL: u8 = 0x82;
const ABORT: u8 = 0xFF;

const NAME: u8 = 0x01;
const BODY: u8 = 0x48;
const END_OF_BODY: u8 = 0x49;
const LENGTH: u8 = 0xC3;

const CONTINUE: u8 = 0x90;
const SUCCESS: u8 = 0xA0;
pub const UNSUPPORTED_TYPE: u8 = 0xCF;

/// The longest response taken, told to the peer in CONNECT.
const MAX_REPLY: usize = 0x2000;
/// The smallest packet every OBEX peer must take.
const MIN_PACKET: usize = 255;
/// How long a packet may take to leave, and its response to come: a person has to accept the first file on the phone.
pub const PATIENCE: Duration = Duration::from_secs(120);
/// How long a cancelled or finished session waits for the peer before the connection is dropped.
const GRACE: Duration = Duration::from_secs(2);

/// Why the files, or the rest of them, were not sent.
#[derive(Debug)]
pub enum Failure {
    Cancelled,
    /// The peer's response code.
    Refused(u8),
    /// The device has no Object Push service.
    NoService(io::Error),
    /// The link could not be authenticated or encrypted with the pairing's key.
    Unpaired(io::Error),
    Unreachable(io::Error),
    /// The connection ended.
    Lost,
    TimedOut,
    /// Not an OBEX response, or not one to what was asked.
    BadReply,
    /// The file to send could not be read.
    File(io::Error),
}

/// The name the OBEX specification gives a refusal.
pub fn refusal_name(code: u8) -> &'static str {
    match code {
        0xC0 => "Bad Request",
        0xC1 => "Unauthorized",
        0xC3 => "Forbidden",
        0xC4 => "Not Found",
        0xC6 => "Not Acceptable",
        0xC8 => "Request Time Out",
        0xC9 => "Conflict",
        0xCB => "Length Required",
        0xCC => "Precondition Failed",
        0xCD => "Requested Entity Too Large",
        UNSUPPORTED_TYPE => "Unsupported Media Type",
        0xD0 => "Internal Server Error",
        0xD1 => "Not Implemented",
        0xD3 => "Service Unavailable",
        0xE0 => "Database Full",
        0xE1 => "Database Locked",
        _ => "Unknown",
    }
}

/// An open session. The stream may answer `WouldBlock` or `TimedOut` when it has nothing yet: `go_on` is asked then,
/// so a stream that waits a moment at a time keeps Cancel quick.
pub struct Session<'a, S: Read + Write> {
    stream: S,
    /// The longest packet the peer takes.
    max: usize,
    patience: Duration,
    /// Told the bytes the peer has taken so far, of all files; false cancels.
    go_on: &'a dyn Fn(u64) -> bool,
    sent: u64,
    /// A file has begun to leave and has not ended: what ABORT is for.
    putting: bool,
    /// ABORT or DISCONNECT is under way: `go_on` is not asked any more.
    ending: bool,
}

/// The size of the file at `path`, when it is there and can be sent.
pub fn file_size(path: &Path) -> io::Result<u64> {
    let size = std::fs::metadata(path)?.len();
    length_header(size).map(|_| size)
}

/// `size` in the 32 bits of the Length header.
fn length_header(size: u64) -> io::Result<u32> {
    const ERROR_FILE_TOO_LARGE: i32 = 223;
    u32::try_from(size).map_err(|_| io::Error::from_raw_os_error(ERROR_FILE_TOO_LARGE))
}

impl<'a, S: Read + Write> Session<'a, S> {
    pub fn connect(stream: S, patience: Duration, go_on: &'a dyn Fn(u64) -> bool) -> Result<Self, Failure> {
        let mut s = Session { stream, max: MIN_PACKET, patience, go_on, sent: 0, putting: false, ending: false };
        let [hi, lo] = (MAX_REPLY as u16).to_be_bytes();
        // Version 1.0, no flags. No Target header: the inbox of Object Push is what answers without one, and then no
        // Connection Id has to be repeated.
        let (code, rest) = s.exchange(&mut [CONNECT, 0, 0, 0x10, 0, hi, lo])?;
        if code != SUCCESS {
            return Err(refused(code));
        }
        let &[_version, _flags, hi, lo, ..] = &rest[..] else { return Err(Failure::BadReply) };
        s.max = usize::from(u16::from_be_bytes([hi, lo])).max(MIN_PACKET);
        Ok(s)
    }

    /// Sends the file at `path` under its own name (never its folder's).
    pub fn put_file(&mut self, path: &Path) -> Result<(), Failure> {
        let mut file = std::fs::File::open(path).map_err(Failure::File)?;
        let size = file.metadata().map_err(Failure::File)?.len();
        self.put(&path.file_name().unwrap_or_default().to_string_lossy(), size, &mut file)
    }

    /// Sends the first `size` bytes of `data` as a file called `name`.
    pub fn put(&mut self, name: &str, size: u64, data: &mut dyn Read) -> Result<(), Failure> {
        let length = length_header(size).map_err(Failure::File)?;
        let mut left = length as usize;
        // Next to the name go the packet's head, the Length header and a body header with a byte in it.
        let mut packet = vec![0; 3];
        packet.extend(name_header(name, self.max - 3 - 5 - 4));
        packet.push(LENGTH);
        packet.extend(length.to_be_bytes());
        loop {
            let n = left.min(self.max - packet.len() - 3);
            let last = n == left;
            packet[0] = if last { PUT_FINAL } else { PUT };
            packet.push(if last { END_OF_BODY } else { BODY });
            packet.extend((n as u16 + 3).to_be_bytes());
            let at = packet.len();
            packet.resize(at + n, 0);
            if let Err(e) = data.read_exact(&mut packet[at..]) {
                self.abort();
                return Err(Failure::File(e));
            }
            match self.exchange(&mut packet)?.0 {
                CONTINUE if !last => {}
                SUCCESS if last => {}
                code => return Err(refused(code)),
            }
            self.sent += n as u64;
            left -= n;
            if last {
                self.putting = false;
                return Ok(());
            }
            packet.truncate(3);
        }
    }

    /// Ends the session: what was sent has arrived already, so nothing here can fail it.
    pub fn disconnect(mut self) {
        self.end(DISCONNECT);
    }

    fn abort(&mut self) {
        if self.putting {
            self.end(ABORT);
        }
    }

    /// Sends the bodiless request `opcode` and gives the peer `GRACE` to act on it.
    fn end(&mut self, opcode: u8) {
        self.ending = true;
        self.patience = self.patience.min(GRACE);
        let _ = self.exchange(&mut [opcode, 0, 0]);
    }

    /// Fills in `packet`'s length, sends it and reads the response: its code and what follows its length.
    fn exchange(&mut self, packet: &mut [u8]) -> Result<(u8, Vec<u8>), Failure> {
        // Never longer than the peer's maximum, a u16.
        let len = (packet.len() as u16).to_be_bytes();
        packet[1..3].copy_from_slice(&len);
        let r = self.write(packet).and_then(|()| self.reply());
        if matches!(r, Err(Failure::Cancelled)) {
            self.abort();
        }
        r
    }

    fn cancelled(&self) -> bool {
        !self.ending && !(self.go_on)(self.sent)
    }

    fn write(&mut self, packet: &[u8]) -> Result<(), Failure> {
        let mut deadline = Instant::now() + self.patience;
        let mut stopping = false;
        let mut rest = packet;
        while !rest.is_empty() {
            if !stopping && self.cancelled() {
                if rest.len() == packet.len() {
                    return Err(Failure::Cancelled);
                }
                // A packet begun is finished if the peer takes it soon: ABORT cannot follow half of one.
                stopping = true;
                deadline = deadline.min(Instant::now() + GRACE);
            }
            if Instant::now() >= deadline {
                // Lost, not Cancelled: no ABORT into the middle of a packet. The caller sees who asked to stop.
                return Err(if stopping { Failure::Lost } else { Failure::TimedOut });
            }
            match self.stream.write(rest) {
                Ok(0) => return Err(Failure::Lost),
                Ok(n) => {
                    self.putting = packet[0] & 0x7F == PUT;
                    rest = &rest[n..];
                }
                Err(e) if not_yet(&e) => {}
                Err(_) => return Err(Failure::Lost),
            }
        }
        if stopping { Err(Failure::Cancelled) } else { Ok(()) }
    }

    fn reply(&mut self) -> Result<(u8, Vec<u8>), Failure> {
        // For the whole response: a peer that sends a byte now and then does not get longer.
        let deadline = Instant::now() + self.patience;
        let mut head = [0; 3];
        self.fill(&mut head, deadline)?;
        let len = usize::from(u16::from_be_bytes([head[1], head[2]]));
        if !(head.len()..=MAX_REPLY).contains(&len) {
            return Err(Failure::BadReply);
        }
        let mut rest = vec![0; len - head.len()];
        self.fill(&mut rest, deadline)?;
        Ok((head[0], rest))
    }

    fn fill(&mut self, buf: &mut [u8], deadline: Instant) -> Result<(), Failure> {
        let mut at = 0;
        while at < buf.len() {
            if self.cancelled() {
                return Err(Failure::Cancelled);
            }
            if Instant::now() >= deadline {
                return Err(Failure::TimedOut);
            }
            match self.stream.read(&mut buf[at..]) {
                Ok(0) => return Err(Failure::Lost),
                Ok(n) => at += n,
                Err(e) if not_yet(&e) => {}
                Err(_) => return Err(Failure::Lost),
            }
        }
        Ok(())
    }
}

/// `code` where another one was due: a refusal, or nonsense (a success too early, a "go on" after the end).
fn refused(code: u8) -> Failure {
    if (0xC0..=0xE1).contains(&code) { Failure::Refused(code) } else { Failure::BadReply }
}

fn not_yet(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted)
}

/// The Name header (UTF-16BE, NUL-terminated) in at most `room` bytes. A name too long for a small peer loses the end
/// of its stem, never its extension, by which a phone tells the file's type.
fn name_header(name: &str, room: usize) -> Vec<u8> {
    let room = (room - 3) / 2 - 1;
    let mut units: Vec<u16> = name.encode_utf16().collect();
    if units.len() > room {
        let dot = units.iter().rposition(|&u| u == u16::from(b'.')).filter(|&d| units.len() - d <= room / 2).unwrap_or(units.len());
        let ext = units.split_off(dot);
        units.truncate(room - ext.len());
        // Not half of a character outside the BMP.
        if units.last().is_some_and(|u| (0xD800..0xDC00).contains(u)) {
            units.pop();
        }
        units.extend(ext);
    }
    units.push(0);
    let mut out = vec![NAME];
    out.extend((units.len() as u16 * 2 + 3).to_be_bytes());
    out.extend(units.iter().flat_map(|u| u.to_be_bytes()));
    out
}

/// A session with a peer that answers `data`, whatever it was asked: it ends, without a panic, and every packet sent is
/// whole and no longer than the peer said it takes.
#[cfg(any(test, fuzzing))]
pub fn fuzz_check(data: &[u8]) {
    struct Peer<'a>(&'a [u8], Vec<u8>);
    impl Read for Peer<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.0.read(buf)
        }
    }
    impl Write for Peer<'_> {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.1.extend(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let Ok(mut s) = Session::connect(Peer(data, Vec::new()), PATIENCE, &|_| true) else { return };
    let max = s.max;
    assert!(max >= MIN_PACKET);
    for size in [0, 700, 70_000] {
        if s.put(&"é\u{1F600}".repeat(200), size, &mut io::repeat(7)).is_err() {
            break;
        }
    }
    let mut out = &s.stream.1[..];
    while let [_, hi, lo, ..] = *out {
        let len = usize::from(u16::from_be_bytes([hi, lo]));
        assert!((3..=max).contains(&len) && len <= out.len());
        out = &out[len..];
    }
    assert!(out.is_empty());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::net::{TcpListener, TcpStream};
    use std::thread::JoinHandle;

    /// What the fake receiver saw: each packet's opcode and length, and the files it took.
    #[derive(Default, Debug)]
    struct Seen {
        packets: Vec<(u8, usize)>,
        files: Vec<(String, u32, Vec<u8>)>,
        /// The bytes of a file cut short.
        partial: usize,
    }

    /// A receiver that takes packets of `max` bytes on a plain stream. `answer` may replace its response to a packet
    /// (its number and opcode); None there closes the connection.
    fn receiver(max: u16, answer: impl Fn(usize, u8) -> Option<Option<Vec<u8>>> + Send + 'static) -> (TcpStream, JoinHandle<Seen>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let here = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        here.set_read_timeout(Some(Duration::from_millis(10))).unwrap();
        let mut s = l.accept().unwrap().0;
        let seen = std::thread::spawn(move || {
            let mut seen = Seen::default();
            let (mut name, mut length, mut body) = (String::new(), 0, Vec::new());
            let mut head = [0; 3];
            while s.read_exact(&mut head).is_ok() {
                let len = usize::from(u16::from_be_bytes([head[1], head[2]]));
                let mut p = vec![0; len - 3];
                s.read_exact(&mut p).unwrap();
                let op = head[0];
                seen.packets.push((op, len));
                if op == CONNECT {
                    assert_eq!((p[0], p[1], p.len()), (0x10, 0, 4), "version 1.0, no flags, the maximum size");
                }
                if op & 0x7F == PUT {
                    assert!(len <= usize::from(max), "a packet of {len} bytes for a peer that takes {max}");
                    let mut h = &p[..];
                    while let [id, ..] = *h {
                        let n = if id >> 6 == 3 { 5 } else { usize::from(u16::from_be_bytes([h[1], h[2]])) };
                        match id {
                            NAME => {
                                let units: Vec<u16> = h[3..n].chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
                                assert_eq!(units.last(), Some(&0));
                                name = String::from_utf16(&units[..units.len() - 1]).unwrap();
                            }
                            LENGTH => length = u32::from_be_bytes(h[1..5].try_into().unwrap()),
                            BODY | END_OF_BODY => {
                                assert_eq!(id == END_OF_BODY, op == PUT_FINAL);
                                body.extend(&h[3..n]);
                            }
                            _ => panic!("header {id:#x}"),
                        }
                        h = &h[n..];
                    }
                }
                seen.partial = body.len();
                if op == PUT_FINAL {
                    seen.files.push((std::mem::take(&mut name), length, std::mem::take(&mut body)));
                }
                let reply = answer(seen.packets.len() - 1, op).unwrap_or_else(|| {
                    Some(match op {
                        CONNECT => connected(max),
                        PUT => vec![CONTINUE, 0, 3],
                        _ => vec![SUCCESS, 0, 3],
                    })
                });
                let Some(r) = reply else { break };
                if s.write_all(&r).is_err() {
                    break;
                }
            }
            seen
        });
        (here, seen)
    }

    fn connected(max: u16) -> Vec<u8> {
        let [hi, lo] = max.to_be_bytes();
        vec![SUCCESS, 0, 7, 0x10, 0, hi, lo]
    }

    fn bytes(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i * 7 + i / 251) as u8).collect()
    }

    const SHORT: Duration = Duration::from_millis(300);

    /// Sends one file of `n` bytes to a receiver that answers as `answer` says.
    fn one(n: usize, answer: impl Fn(usize, u8) -> Option<Option<Vec<u8>>> + Send + 'static) -> (Result<(), Failure>, Seen) {
        one_within(SHORT, n, answer)
    }

    fn one_within(patience: Duration, n: usize, answer: impl Fn(usize, u8) -> Option<Option<Vec<u8>>> + Send + 'static) -> (Result<(), Failure>, Seen) {
        let (s, seen) = receiver(1000, answer);
        let r = Session::connect(s, patience, &|_| true).and_then(|mut s| {
            s.put("a.txt", n as u64, &mut &bytes(n)[..])?;
            s.disconnect();
            Ok(())
        });
        (r, seen.join().unwrap())
    }

    #[test]
    fn one_file_arrives_with_its_name_and_length() {
        // Under one packet, exactly at its edges, over several, and empty.
        for n in [0, 1, 970, 971, 972, 973, 974, 994, 995, 5000] {
            let (r, seen) = one(n, |_, _| None);
            r.unwrap();
            assert_eq!(seen.files, [("a.txt".to_string(), n as u32, bytes(n))]);
            assert_eq!(seen.packets.last().unwrap().0, DISCONNECT);
        }
    }

    #[test]
    fn two_files_go_in_one_session_and_the_progress_counts_both() {
        let dir = std::env::temp_dir().join(format!("rexplorer-obex-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("first.bin"), dir.join("añ日\u{1F600}.jpg"));
        std::fs::write(&a, bytes(3000)).unwrap();
        std::fs::write(&b, bytes(10)).unwrap();
        let last = Cell::new(0);
        let go_on = |n| {
            assert!(n >= last.replace(n));
            true
        };
        let (s, seen) = receiver(0xFFFF, |_, _| None);
        let mut s = Session::connect(s, SHORT, &go_on).unwrap();
        s.put_file(&a).unwrap();
        s.put_file(&b).unwrap();
        assert_eq!(s.sent, 3010);
        s.disconnect();
        let gone = Session::connect(receiver(0xFFFF, |_, _| None).0, SHORT, &|_| true).unwrap().put_file(&dir.join("gone"));
        std::fs::remove_dir_all(&dir).unwrap();
        let seen = seen.join().unwrap();
        assert_eq!(last.get(), 3000, "the progress before the second file's response");
        assert_eq!(seen.files, [("first.bin".to_string(), 3000, bytes(3000)), ("añ日\u{1F600}.jpg".to_string(), 10, bytes(10))]);
        assert_eq!(seen.packets.iter().filter(|p| p.0 == CONNECT).count(), 1);
        assert!(matches!(gone, Err(Failure::File(e)) if e.kind() == ErrorKind::NotFound));
    }

    #[test]
    fn a_small_peer_gets_small_packets_and_a_shortened_name_with_its_extension() {
        // The receiver checks each packet against its own maximum.
        let (s, seen) = receiver(255, |_, _| None);
        let mut s = Session::connect(s, SHORT, &|_| true).unwrap();
        s.put(&format!("{}.jpeg", "x\u{1F600}".repeat(80)), 2000, &mut &bytes(2000)[..]).unwrap();
        s.disconnect();
        let seen = seen.join().unwrap();
        let (name, _, body) = &seen.files[0];
        assert_eq!(*body, bytes(2000));
        assert!(name.starts_with("x\u{1F600}x") && name.ends_with(".jpeg") && name.encode_utf16().count() > 110, "{name}");
        assert!(seen.packets.iter().any(|p| p.1 == 255));
        // A peer that claims less than every peer must take gets that minimum.
        for claimed in [0, 3, 254] {
            let (s, _seen) = receiver(255, move |i, _| (i == 0).then(|| Some(connected(claimed))));
            let mut s = Session::connect(s, SHORT, &|_| true).unwrap();
            assert_eq!(s.max, 255);
            s.put("a", 600, &mut &bytes(600)[..]).unwrap();
        }
    }

    #[test]
    fn a_shortened_name_is_whole_characters_and_fits() {
        for room in 20..60 {
            for name in ["\u{1F600}".repeat(60), format!("{}.jpeg", "\u{1F600}".repeat(60)), format!("a.{}", "b".repeat(80)), "x".repeat(300)] {
                let h = name_header(&name, room);
                assert!(h.len() <= room && h.len() + 4 >= room, "{} bytes in {room}", h.len());
                assert_eq!(usize::from(u16::from_be_bytes([h[1], h[2]])), h.len());
                let units: Vec<u16> = h[3..].chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
                assert!(String::from_utf16(&units).unwrap().ends_with('\0'));
            }
        }
    }

    #[test]
    fn a_refusal_is_named_and_ends_the_file() {
        for (at, code) in [(0, 0xC3), (1, 0xC3), (1, UNSUPPORTED_TYPE), (3, 0xE0)] {
            let (r, seen) = one(5000, move |i, _| (i == at).then(|| Some(vec![code, 0, 3])));
            assert!(matches!(r, Err(Failure::Refused(c)) if c == code), "{r:?}");
            assert_eq!(seen.packets.len(), at + 1, "nothing more is sent");
        }
        assert_eq!((refusal_name(0xC3), refusal_name(UNSUPPORTED_TYPE)), ("Forbidden", "Unsupported Media Type"));
    }

    #[test]
    fn a_peer_that_closes_or_goes_quiet_ends_the_transfer() {
        for at in [0, 1, 3] {
            let (r, _) = one(5000, move |i, _| (i == at).then_some(None));
            assert!(matches!(r, Err(Failure::Lost)), "{r:?}");
            let start = Instant::now();
            let (r, _) = one(5000, move |i, _| (i == at).then(|| Some(vec![CONTINUE, 0])));
            assert!(matches!(r, Err(Failure::TimedOut)), "{r:?}");
            assert!(start.elapsed() >= SHORT);
        }
    }

    #[test]
    fn cancel_sends_abort_and_no_more_of_the_file() {
        // While the peer has not answered yet (a person is asked on the phone), and between two packets.
        let quiet = Cell::new(0);
        let go_on = |_| quiet.replace(quiet.get() + 1) < 20;
        let (s, seen) = receiver(1000, |i, _| (i == 1).then(|| Some(Vec::new())));
        let mut s = Session::connect(s, PATIENCE, &go_on).unwrap();
        let r = s.put("a.txt", 5000, &mut &bytes(5000)[..]);
        assert!(matches!(r, Err(Failure::Cancelled)), "{r:?}");
        drop(s);
        assert_eq!(seen.join().unwrap().packets.iter().map(|p| p.0).collect::<Vec<_>>(), [CONNECT, PUT, ABORT]);

        let (s, seen) = receiver(1000, |_, _| None);
        let go_on = |sent| sent < 1900;
        let mut s = Session::connect(s, PATIENCE, &go_on).unwrap();
        let r = s.put("a.txt", 50_000, &mut &bytes(50_000)[..]);
        assert!(matches!(r, Err(Failure::Cancelled)), "{r:?}");
        drop(s);
        let seen = seen.join().unwrap();
        assert_eq!(seen.packets.last(), Some(&(ABORT, 3)));
        assert!(seen.files.is_empty() && (1900..3000).contains(&seen.partial), "{}", seen.partial);
    }

    #[test]
    fn a_packet_half_written_at_the_cancel_is_finished_before_the_abort() {
        /// Takes 100 bytes at a time.
        struct Slow(TcpStream);
        impl Read for Slow {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.0.read(buf)
            }
        }
        impl Write for Slow {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.0.write(&buf[..buf.len().min(100)])
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let (s, seen) = receiver(1000, |_, _| None);
        let stop = Cell::new(false);
        let asked = Cell::new(0);
        let go_on = |_| !stop.get() || asked.replace(asked.get() + 1) < 4;
        let mut s = Session::connect(Slow(s), PATIENCE, &go_on).unwrap();
        stop.set(true);
        let r = s.put("a.txt", 5000, &mut &bytes(5000)[..]);
        assert!(matches!(r, Err(Failure::Cancelled)), "{r:?}");
        drop(s);
        assert_eq!(seen.join().unwrap().packets, [(CONNECT, 7), (PUT, 1000), (ABORT, 3)]);
    }

    #[test]
    fn a_file_that_ends_early_or_is_too_big_is_the_files_failure() {
        let (s, seen) = receiver(1000, |_, _| None);
        let mut s = Session::connect(s, SHORT, &|_| true).unwrap();
        let r = s.put("a.txt", 5000, &mut &bytes(3000)[..]);
        assert!(matches!(&r, Err(Failure::File(e)) if e.kind() == ErrorKind::UnexpectedEof), "{r:?}");
        drop(s);
        let seen = seen.join().unwrap();
        assert!(seen.files.is_empty() && seen.packets.last() == Some(&(ABORT, 3)));

        let (s, seen) = receiver(1000, |_, _| None);
        let mut s = Session::connect(s, SHORT, &|_| true).unwrap();
        assert!(matches!(s.put("a", 1 << 32, &mut io::empty()), Err(Failure::File(_))));
        assert!(length_header(u64::from(u32::MAX)).is_ok());
        // Nor is a file that cannot be read at all: nothing is under way that ABORT could end.
        assert!(matches!(s.put("a", 10, &mut io::empty()), Err(Failure::File(_))));
        drop(s);
        assert_eq!(seen.join().unwrap().packets.len(), 1, "nothing of it was sent");
    }

    #[test]
    fn a_cancel_with_no_file_under_way_sends_no_abort() {
        // While CONNECT waits for its response, and between two files.
        let asked = Cell::new(0);
        let go_on = |_| asked.replace(asked.get() + 1) < 20;
        let (s, seen) = receiver(1000, |_, _| Some(Some(Vec::new())));
        assert!(matches!(Session::connect(s, PATIENCE, &go_on), Err(Failure::Cancelled)));
        assert_eq!(seen.join().unwrap().packets, [(CONNECT, 7)]);

        let (s, seen) = receiver(1000, |_, _| None);
        let go_on = |sent| sent < 10;
        let mut s = Session::connect(s, PATIENCE, &go_on).unwrap();
        s.put("a", 10, &mut &bytes(10)[..]).unwrap();
        assert!(matches!(s.put("b", 10, &mut &bytes(10)[..]), Err(Failure::Cancelled)));
        drop(s);
        assert_eq!(seen.join().unwrap().packets.iter().map(|p| p.0).collect::<Vec<_>>(), [CONNECT, PUT_FINAL]);
    }

    #[test]
    fn a_peer_that_takes_or_gives_a_byte_now_and_then_gets_no_longer() {
        /// Answers CONNECT at once, then a long response byte by byte; `stuck`, takes nothing after CONNECT.
        struct Drip {
            replies: std::collections::VecDeque<u8>,
            quick: usize,
            stuck: bool,
            writes: usize,
            born: Instant,
        }
        impl Drip {
            /// Without its deadline the session would go on for ever: this ends it, with another failure.
            fn wait(&self) -> io::Error {
                std::thread::sleep(Duration::from_millis(20));
                if self.born.elapsed() > SHORT * 8 { ErrorKind::BrokenPipe.into() } else { ErrorKind::WouldBlock.into() }
            }
        }
        impl Read for Drip {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if self.quick > 0 {
                    self.quick -= 1;
                } else if self.wait().kind() == ErrorKind::BrokenPipe {
                    return Err(ErrorKind::BrokenPipe.into());
                }
                buf[0] = self.replies.pop_front().unwrap_or(0);
                Ok(1)
            }
        }
        impl Write for Drip {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.writes += 1;
                if self.stuck && self.writes > 2 { Err(self.wait()) } else { Ok(buf.len().min(10)) }
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        for stuck in [false, true] {
            let mut replies = connected(1000);
            // 200 bytes, one each 20 ms: each soon enough, all of them not.
            replies.extend([CONTINUE, 0, 200]);
            let s = Drip { replies: replies.into(), quick: 7, stuck, writes: 0, born: Instant::now() };
            let mut s = Session::connect(s, SHORT, &|_| true).unwrap();
            let start = Instant::now();
            let r = s.put("a.txt", 5000, &mut &bytes(5000)[..]);
            assert!(matches!(r, Err(Failure::TimedOut)), "stuck {stuck}: {r:?}");
            assert!((SHORT..SHORT * 3).contains(&start.elapsed()), "stuck {stuck}: {:?}", start.elapsed());
        }
    }

    #[test]
    fn hostile_responses_are_refused() {
        // Not SHORT: on a busy machine the receiver's thread answers later than that, and the send times out instead.
        const LONG: Duration = Duration::from_secs(20);
        let bad: &[&[u8]] = &[
            &[SUCCESS, 0, 0], // shorter than its own head
            &[SUCCESS, 0, 2],
            &[SUCCESS, 0xFF, 0xFF, 0x10, 0, 1], // longer than told
            &[SUCCESS, 0x20, 0x01],
            &[0, 0, 3],
            &[0x7F, 0, 3],
            &[0xFF, 0, 3],
            b"HTTP/1.1 200 OK\r\n\r\n",
        ];
        for b in bad {
            for at in [0, 1, 6] {
                let (r, _) = one_within(LONG, 5000, move |i, _| (i == at).then(|| Some(b.to_vec())));
                assert!(matches!(r, Err(Failure::BadReply)), "{b:?} at {at}: {r:?}");
            }
        }
        // CONNECT's own fields missing, and the right codes at the wrong time.
        for (at, b) in [(0, vec![SUCCESS, 0, 3]), (0, vec![SUCCESS, 0, 6, 0x10, 0, 4]), (0, vec![CONTINUE, 0, 3]), (1, vec![SUCCESS, 0, 3]), (6, vec![CONTINUE, 0, 3])] {
            let (r, _) = one_within(LONG, 5000, move |i, _| (i == at).then(|| Some(b.clone())));
            assert!(matches!(r, Err(Failure::BadReply)), "{at}: {r:?}");
        }
        // Headers nobody asked for are read over.
        let (r, seen) = one(5000, |i, _| (i == 1).then(|| Some([&[CONTINUE, 0x20, 0][..], &[0x55; 0x2000 - 3]].concat())));
        r.unwrap();
        assert_eq!(seen.files.len(), 1);
        // A length past what comes: the rest is waited for, then given up.
        let (r, _) = one(5000, |i, _| (i == 1).then(|| Some(vec![CONTINUE, 0, 200, 1, 2, 3])));
        assert!(matches!(r, Err(Failure::TimedOut)), "{r:?}");
    }

    #[test]
    fn any_responses_end_without_a_panic() {
        let mut r = crate::fuzz::Rng::new(41);
        for _ in 0..3000 {
            let mut data = connected([0, 255, 256, 1000, 0xFFFF][r.below(5)]);
            for _ in 0..r.below(120) {
                match r.below(12) {
                    0 => data.push(r.step() as u8),
                    1 => data.extend([SUCCESS, 0, 3]),
                    2 => data.extend([CONTINUE, 0, 5, r.step() as u8, r.step() as u8]),
                    _ => data.extend([CONTINUE, 0, 3]),
                }
            }
            fuzz_check(&data);
        }
        // The fuzz target's seeds.
        for seed in ["three-files", "small-refused"] {
            let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/corpus/obex_reply").join(seed);
            fuzz_check(&std::fs::read(p).unwrap());
        }
    }
}
