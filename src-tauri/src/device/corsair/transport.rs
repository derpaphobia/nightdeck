//! Talking to the receiver and the mouse behind it.
//!
//! Every packet is `[target] 01 [session] [cmd] [args…]`. The receiver
//! (target 0) and the mouse (target 1) each hand out their own session id
//! in the handshake reply. A reply with status 03 means that session is
//! gone; Web Hub then handshakes that target again and repeats the command
//! (capture 16), and so does `Link`.
//!
//! Over the cable there's no receiver: the mouse answers as target 0 itself
//! and refuses target 1 (status 06), and its reports are 512 bytes, not 64
//! (capture 17). `Link::wired` sends both targets to target 0 in reports of
//! that size, so the rest of the code doesn't need to know how the mouse is
//! connected.

use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const RECEIVER: u8 = 0x00;
pub const MOUSE: u8 = 0x01;

const SESSION: u8 = 0x1b;
const SET: u8 = 0x01;
const P_MODE: u8 = 0x03;
const MODE_HOST: u8 = 2;
/// Reply status meaning "no valid session".
const NO_SESSION: u8 = 0x03;

#[derive(Debug, thiserror::Error)]
pub enum Proto {
    #[error("USB: {0}")]
    Hid(#[from] hidapi::HidError),
    #[error("the mouse didn't answer (is it switched on and in range?)")]
    Timeout,
    #[error("the mouse refused command {cmd:#04x} {arg:#04x} (status {status:#04x})")]
    Status { cmd: u8, arg: u8, status: u8 },
    #[error("the mouse sent a {0} Nightdeck doesn't understand")]
    Malformed(&'static str),
    /// Seen 2026-12-01 after the mouse reset itself: one "Default Profile 1"
    /// and an empty `6eee`. Nightdeck doesn't guess the header from there.
    #[error("the mouse has no list of onboard profiles, so it looks reset to factory settings. Restore a backup in Settings → Mouse backup. If it won't connect without the cable, pair it with the receiver again")]
    NoProfileList,
}

/// Report size through the receiver.
pub const RECEIVER_REPORT: usize = 64;
/// Report size on the cable (capture 17).
pub const CABLE_REPORT: usize = 512;

/// One HID report out (with a leading report-id byte), one in. `HidDevice`
/// in the app, a script in tests.
pub trait Transport: Send {
    fn write(&mut self, report: &[u8]) -> Result<(), Proto>;
    fn read(&mut self, buf: &mut [u8], timeout_ms: i32) -> Result<usize, Proto>;
}

impl Transport for hidapi::HidDevice {
    fn write(&mut self, report: &[u8]) -> Result<(), Proto> {
        hidapi::HidDevice::write(self, report)?;
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8], timeout_ms: i32) -> Result<usize, Proto> {
        Ok(self.read_timeout(buf, timeout_ms)?)
    }
}

pub struct Link<T: Transport> {
    t: T,
    sessions: [Option<u8>; 2],
    wired: bool,
    size: usize,
    /// Commands sent and, of those, file reads (`08`), for the log.
    sent: (u32, u32),
    /// The last `HISTORY` commands and what came back, logged when the mouse
    /// drops out (it died at League match starts on 2026-12-01, cause unknown).
    recent: VecDeque<String>,
}

/// About 15 s of the background checks (four commands a second).
const HISTORY: usize = 60;

impl<T: Transport> Link<T> {
    pub fn new(t: T) -> Self {
        Self { t, sessions: [None, None], wired: false, size: RECEIVER_REPORT, sent: (0, 0), recent: VecDeque::new() }
    }

    /// The last commands sent, oldest first, one line each.
    pub fn recent(&self) -> Vec<String> {
        self.recent.iter().cloned().collect()
    }

    /// The mouse on its cable: receiver and mouse commands both go to it.
    pub fn wired(t: T) -> Self {
        Self { wired: true, size: CABLE_REPORT, ..Self::new(t) }
    }

    pub fn is_wired(&self) -> bool {
        self.wired
    }

    /// Commands sent so far, and how many were file reads.
    pub fn sent(&self) -> (u32, u32) {
        self.sent
    }

    /// File bytes in one read reply, after `[target] 00 [session] 08 [status]`.
    pub fn read_chunk(&self) -> usize {
        self.size - 5
    }

    /// File bytes in the first write report, after `06 00 [length u32]`.
    pub fn first_write_chunk(&self) -> usize {
        self.size - 9
    }

    /// File bytes in each "write more" report, after `07 00`.
    pub fn write_chunk(&self) -> usize {
        self.size - 5
    }

    /// Forget both sessions, e.g. after the receiver reset itself.
    pub fn invalidate(&mut self) {
        self.sessions = [None, None];
    }

    #[cfg(test)]
    pub fn transport(&mut self) -> &mut T {
        &mut self.t
    }

    /// Sends a command inside the target's session, opening or reopening the
    /// session when needed.
    pub fn call(&mut self, target: u8, cmd: u8, args: &[u8]) -> Result<Vec<u8>, Proto> {
        let target = if self.wired { RECEIVER } else { target };
        let session = match self.sessions[target as usize] {
            Some(s) => s,
            None => self.handshake(target)?,
        };
        match self.send(target, session, cmd, args) {
            Err(Proto::Status { status: NO_SESSION, .. }) => {
                crate::log::nlog!("session {target} gone, opening a new one");
                let session = self.handshake(target)?;
                self.send(target, session, cmd, args)
            }
            other => other,
        }
    }

    /// Opens a session with `target` and returns its id. For the receiver,
    /// Web Hub puts it in host mode before and after (capture 01).
    fn handshake(&mut self, target: u8) -> Result<u8, Proto> {
        self.sessions[target as usize] = None;
        let host_mode = [P_MODE, 0x00, MODE_HOST];
        // The receiver goes into host mode with every session. Over the
        // cable target 0 is the mouse, which only goes into host mode
        // around file changes (`with_host_mode`), as it does wirelessly.
        let receiver = target == RECEIVER && !self.wired;
        if receiver {
            // Refused with status 03 when there's no session yet; that's fine.
            let _ = self.send(RECEIVER, 0x00, SET, &host_mode);
        }
        let n = nonce();
        let reply = self.send(target, 0x00, SESSION, &[0x01, n[0], n[1], n[2], n[3]])?;
        let session = reply[9];
        self.sessions[target as usize] = Some(session);
        if receiver {
            self.send(RECEIVER, session, SET, &host_mode)?;
        }
        Ok(session)
    }

    fn send(&mut self, target: u8, session: u8, cmd: u8, args: &[u8]) -> Result<Vec<u8>, Proto> {
        let at = crate::log::clock();
        let result = self.exchange(target, session, cmd, args);
        let answer = match &result {
            Ok(r) => format!("ok {}", hex(&r[5..r.len().min(9)])),
            Err(e) => e.to_string(),
        };
        if self.recent.len() == HISTORY {
            self.recent.pop_front();
        }
        self.recent.push_back(format!("{at} {target:02x} {session:02x} {cmd:02x} {} -> {answer}", hex(&args[..args.len().min(6)])));
        result
    }

    fn exchange(&mut self, target: u8, session: u8, cmd: u8, args: &[u8]) -> Result<Vec<u8>, Proto> {
        self.sent.0 += 1;
        if cmd == 0x08 {
            self.sent.1 += 1;
        }
        let mut out = vec![0u8; self.size + 1]; // byte 0 is the (absent) report id
        out[1] = target;
        out[2] = 0x01;
        out[3] = session;
        out[4] = cmd;
        out[5..5 + args.len()].copy_from_slice(args);
        self.t.write(&out)?;

        let deadline = Instant::now() + Duration::from_millis(800);
        let mut buf = vec![0u8; self.size];
        while Instant::now() < deadline {
            let n = self.t.read(&mut buf, 100)?;
            if n >= 5 && buf[0] == target && buf[3] == cmd {
                if buf[4] != 0 {
                    let arg = args.first().copied().unwrap_or(0);
                    return Err(Proto::Status { cmd, arg, status: buf[4] });
                }
                return Ok(buf);
            }
        }
        Err(Proto::Timeout)
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" ")
}

fn nonce() -> [u8; 4] {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() ^ d.as_secs() as u32)
        .unwrap_or(0x2c6754f4)
        .to_le_bytes()
}

#[cfg(test)]
pub mod testing {
    use std::collections::VecDeque;

    use super::{Proto, Transport};

    /// Answers each write with a reply made by `respond`, and records writes.
    pub struct Scripted {
        pub written: Vec<Vec<u8>>,
        pending: VecDeque<Vec<u8>>,
        respond: Box<dyn FnMut(&[u8]) -> Option<Vec<u8>> + Send>,
    }

    impl Scripted {
        pub fn new(respond: impl FnMut(&[u8]) -> Option<Vec<u8>> + Send + 'static) -> Self {
            Self { written: Vec::new(), pending: VecDeque::new(), respond: Box::new(respond) }
        }

        /// Replies taken in order; `None` means "no answer" (timeout).
        pub fn queue(replies: Vec<Option<&str>>) -> Self {
            let mut replies: VecDeque<Option<Vec<u8>>> = replies.into_iter().map(|r| r.map(hex)).collect();
            Self::new(move |_| replies.pop_front().flatten())
        }

        /// Written reports without the report-id byte, trailing zeros trimmed.
        pub fn sent(&self) -> Vec<String> {
            self.written
                .iter()
                .map(|w| {
                    let mut v = w.clone();
                    while v.last() == Some(&0) {
                        v.pop();
                    }
                    v.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")
                })
                .collect()
        }
    }

    impl Transport for Scripted {
        fn write(&mut self, report: &[u8]) -> Result<(), Proto> {
            let packet = report[1..].to_vec();
            if let Some(mut r) = (self.respond)(&packet) {
                // A reply is as long as the report that asked for it.
                r.resize(packet.len(), 0);
                self.pending.push_back(r);
            }
            self.written.push(packet);
            Ok(())
        }

        fn read(&mut self, buf: &mut [u8], _timeout_ms: i32) -> Result<usize, Proto> {
            match self.pending.pop_front() {
                Some(r) => {
                    let n = r.len().min(buf.len());
                    buf[..n].copy_from_slice(&r[..n]);
                    Ok(n)
                }
                None => Ok(0),
            }
        }
    }

    pub fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::testing::Scripted;
    use super::*;

    #[test]
    fn handshake_uses_session_from_reply() {
        let t = Scripted::queue(vec![Some("01 00 00 1b 00 7c 51 47 f2 02"), Some("01 00 02 02 00 da 02")]);
        let mut link = Link::new(t);
        link.call(MOUSE, 0x02, &[0x0f]).unwrap();
        let sent = link.transport().sent();
        assert_eq!(sent.len(), 2);
        assert!(sent[0].starts_with("01 01 00 1b 01"));
        assert_eq!(sent[1], "01 01 02 02 0f");
    }

    #[test]
    fn status_03_rehandshakes_and_retries() {
        let t = Scripted::queue(vec![
            Some("01 00 00 1b 00 11 22 33 44 01"),
            Some("01 00 01 01 03"),
            Some("01 00 00 1b 00 11 22 33 44 02"),
            Some("01 00 02 01 00"),
        ]);
        let mut link = Link::new(t);
        link.call(MOUSE, 0x01, &[0x03, 0x00, 0x01]).unwrap();
        let sent = link.transport().sent();
        assert_eq!(sent[1], "01 01 01 01 03 00 01");
        assert!(sent[2].starts_with("01 01 00 1b 01"));
        assert_eq!(sent[3], "01 01 02 01 03 00 01");
    }

    #[test]
    fn second_status_03_is_an_error() {
        let t = Scripted::queue(vec![
            Some("01 00 00 1b 00 11 22 33 44 01"),
            Some("01 00 01 01 03"),
            Some("01 00 00 1b 00 11 22 33 44 02"),
            Some("01 00 02 01 03"),
        ]);
        let mut link = Link::new(t);
        let r = link.call(MOUSE, 0x01, &[0x03, 0x00, 0x01]);
        assert!(matches!(r, Err(Proto::Status { status: 0x03, .. })));
    }

    #[test]
    fn receiver_handshake_sets_host_mode_around_it() {
        let t = Scripted::queue(vec![
            Some("00 00 00 01 03"),
            Some("00 00 00 1b 00 11 22 33 44 01"),
            Some("00 00 01 01 00"),
            Some("00 00 01 02 00 04"),
        ]);
        let mut link = Link::new(t);
        link.call(RECEIVER, 0x02, &[0x01]).unwrap();
        let sent = link.transport().sent();
        assert_eq!(sent[0], "00 01 00 01 03 00 02");
        assert!(sent[1].starts_with("00 01 00 1b 01"));
        assert_eq!(sent[2], "00 01 01 01 03 00 02");
        assert_eq!(sent[3], "00 01 01 02 01");
    }

    #[test]
    fn wired_mouse_commands_go_to_target_0_in_one_session() {
        // Replies from the mouse on its cable (probe, 2026-11-30).
        let t = Scripted::queue(vec![
            Some("00 00 00 1b 00 11 22 33 44 01"),
            Some("00 00 01 02 00 1c 2b"),
            Some("00 00 01 02 00 04"),
        ]);
        let mut link = Link::wired(t);
        let pid = link.call(MOUSE, 0x02, &[0x12]).unwrap();
        assert_eq!(&pid[5..7], &[0x1c, 0x2b]);
        link.call(RECEIVER, 0x02, &[0x01]).unwrap();
        let sent = link.transport().sent();
        // No host mode with the handshake, and one session for both.
        assert!(sent[0].starts_with("00 01 00 1b 01"));
        assert_eq!(sent[1], "00 01 01 02 12");
        assert_eq!(sent[2], "00 01 01 02 01");
    }
}

impl Transport for Box<dyn Transport> {
    fn write(&mut self, report: &[u8]) -> Result<(), Proto> {
        (**self).write(report)
    }

    fn read(&mut self, buf: &mut [u8], timeout_ms: i32) -> Result<usize, Proto> {
        (**self).read(buf, timeout_ms)
    }
}
