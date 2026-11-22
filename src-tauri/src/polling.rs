//! The polling rate follows the games that are running, not the window in
//! front: every change makes the receiver reset and the mouse pause for
//! about 5 seconds, so it may only happen when a game starts or closes.

use std::time::Duration;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter, Manager};

use crate::{device::Connection, profiles::Store};

/// A running program: file name and start time (seconds since the epoch).
#[derive(Debug, Clone)]
pub struct Running {
    pub exe: String,
    pub started: u64,
}

/// The rate the receiver should have right now: the rate of the most
/// recently started program whose profile has one, else the normal rate.
pub fn desired_rate(store: &Store, running: &[Running]) -> u32 {
    running
        .iter()
        .filter_map(|r| {
            let hz = store.profile_for_app(&r.exe)?.performance.polling_hz?;
            Some((r.started, hz))
        })
        .max_by_key(|(started, _)| *started)
        .map(|(_, hz)| hz)
        .unwrap_or(store.settings.polling_hz.unwrap_or(1000))
}

/// Remembers the last rate asked for, per device: when a different device
/// shows up (the real receiver after the simulated one), it gets the rate too.
#[derive(Default)]
pub struct Tracker {
    last: Option<u32>,
    conn: Option<Connection>,
}

impl Tracker {
    pub fn next(&mut self, conn: Connection, desired: u32) -> Option<u32> {
        if self.conn != Some(conn) {
            self.conn = Some(conn);
            self.last = None;
        }
        let hz = step(self.last, desired)?;
        self.last = Some(hz);
        Some(hz)
    }
}

/// The rate to send now, or None if it was already asked for.
pub fn step(last: Option<u32>, desired: u32) -> Option<u32> {
    (last != Some(desired)).then_some(desired)
}

fn running(sys: &mut System) -> Vec<Running> {
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    sys.processes()
        .values()
        .map(|p| Running { exe: p.name().to_string_lossy().into_owned(), started: p.start_time() })
        .collect()
}

/// Checks the running programs once a second and calls `change` when the
/// wanted rate is different from the last one asked for. A failed change
/// isn't retried until the wanted rate changes again, so a missing mouse
/// can't cause a reset loop.
pub fn spawn_polling_watcher(app: AppHandle, change: fn(&AppHandle, u32) -> Result<(), String>) {
    std::thread::spawn(move || {
        let mut sys = match System::new() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("polling watcher off: {e}");
                return;
            }
        };
        let mut tracker = Tracker::default();
        loop {
            let procs = running(&mut sys);
            let state = app.state::<crate::AppState>();
            // One lock at a time: change_polling takes them in the other order.
            let desired = desired_rate(&state.store.lock(), &procs);
            let conn = state.device.lock().connection();
            if let Some(hz) = tracker.next(conn, desired) {
                if let Err(e) = change(&app, hz) {
                    let _ = app.emit("action-error", e);
                }
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::{Profile, Settings};

    fn store() -> Store {
        let mut warframe = Profile::new("w".into(), "Warframe".into());
        warframe.apps = vec!["Warframe.x64.exe".into()];
        warframe.performance.polling_hz = Some(1000);
        let mut other = Profile::new("o".into(), "Other".into());
        other.apps = vec!["Other.exe".into()];
        other.performance.polling_hz = Some(2000);
        let mut plain = Profile::new("p".into(), "Plain".into());
        plain.apps = vec!["Plain.exe".into()];
        let everyday = Profile::new("e".into(), "Everyday".into());
        Store {
            settings: Settings { polling_hz: Some(8000), ..Settings::default() },
            active_profile: "e".into(),
            profiles: vec![everyday, warframe, other, plain],
        }
    }

    fn run(exe: &str, started: u64) -> Running {
        Running { exe: exe.into(), started }
    }

    #[test]
    fn normal_rate_when_nothing_linked_runs() {
        assert_eq!(desired_rate(&store(), &[run("explorer.exe", 1)]), 8000);
    }

    #[test]
    fn game_override_wins() {
        assert_eq!(desired_rate(&store(), &[run("explorer.exe", 1), run("warframe.x64.exe", 5)]), 1000);
    }

    #[test]
    fn latest_started_game_wins() {
        let running = [run("Warframe.x64.exe", 10), run("Other.exe", 20)];
        assert_eq!(desired_rate(&store(), &running), 2000);
    }

    #[test]
    fn same_game_two_processes_counts_once() {
        let running = [run("Warframe.x64.exe", 10), run("Warframe.x64.exe", 30)];
        assert_eq!(desired_rate(&store(), &running), 1000);
        // First tick changes the rate, the next one with the same answer doesn't.
        assert_eq!(step(None, 1000), Some(1000));
        assert_eq!(step(Some(1000), 1000), None);
    }

    #[test]
    fn linked_without_override_uses_normal() {
        assert_eq!(desired_rate(&store(), &[run("Plain.exe", 3)]), 8000);
    }

    #[test]
    fn real_mouse_appearing_gets_the_rate() {
        use crate::device::Connection::{Receiver, Simulated};
        let mut t = Tracker::default();
        assert_eq!(t.next(Simulated, 8000), Some(8000));
        assert_eq!(t.next(Simulated, 8000), None);
        // The real receiver shows up later: send the rate to it too.
        assert_eq!(t.next(Receiver, 8000), Some(8000));
        assert_eq!(t.next(Receiver, 8000), None);
    }
}
