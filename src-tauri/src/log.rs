//! A small log file, `nightdeck.log` next to `nightdeck.json`, so a problem
//! during a game (issue #1) can be looked at afterwards. Past `MAX` bytes the
//! file becomes `nightdeck.old.log` and a new one starts, so at most about
//! twice `MAX` is kept.

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

use parking_lot::Mutex;

const MAX: u64 = 1_000_000;

static PATH: OnceLock<PathBuf> = OnceLock::new();
static LOCK: Mutex<()> = Mutex::new(());

/// Starts logging to `path`. Lines logged before this are dropped.
pub fn init(path: PathBuf) {
    let _ = PATH.set(path);
}

pub fn write(msg: &str) {
    #[cfg(debug_assertions)]
    eprintln!("{msg}");
    let Some(path) = PATH.get() else { return };
    let _held = LOCK.lock();
    if fs::metadata(path).is_ok_and(|m| m.len() > MAX) {
        let _ = fs::rename(path, path.with_extension("old.log"));
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{} {msg}", utc(secs));
    }
}

/// The time now, as the log writes it (`2026-11-30 14:05:09Z`).
pub fn now() -> String {
    utc(SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0))
}

/// The time of day in UTC to the millisecond (`14:05:09.123`), for the
/// command history that is logged when the mouse drops out.
pub fn clock() -> String {
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let secs = ms / 1000;
    format!("{:02}:{:02}:{:02}.{:03}", secs / 3600 % 24, secs / 60 % 60, secs % 60, ms % 1000)
}

/// `2026-11-30 14:05:09Z` for seconds since the epoch.
fn utc(secs: u64) -> String {
    let (days, rem) = ((secs / 86_400) as i64, secs % 86_400);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}Z", rem / 3600, rem / 60 % 60, rem % 60)
}

/// `nlog!("polling: {hz}")` writes one line to the log.
macro_rules! nlog {
    ($($t:tt)*) => { $crate::log::write(&format!($($t)*)) };
}
pub(crate) use nlog;

#[cfg(test)]
mod tests {
    #[test]
    fn utc_dates() {
        assert_eq!(super::utc(0), "1970-01-01 00:00:00Z");
        assert_eq!(super::utc(951_782_400), "2000-02-29 00:00:00Z");
        assert_eq!(super::utc(1_795_997_109), "2026-11-30 00:05:09Z");
    }
}
