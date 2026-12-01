//! The polling rate follows the games that are running, not the window in
//! front: every change makes the receiver reset and the mouse pause for
//! about 5 seconds, so it may only happen when a game starts or closes.

use std::time::{Duration, Instant};

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter, Manager};

use crate::{device::Connection, log::nlog, profiles::Store};

/// A running program: file name and start time (seconds since the epoch).
#[derive(Debug, Clone)]
pub struct Running {
    pub exe: String,
    pub started: u64,
}

/// The rate the receiver should have right now: the rate of the most
/// recently started program whose profile has one, else the normal rate.
/// Also the name of that program's profile, when a game decides it.
pub fn desired(store: &Store, running: &[Running]) -> (u32, Option<String>) {
    running
        .iter()
        .filter_map(|r| {
            let p = store.profile_for_app(&r.exe)?;
            Some((r.started, p.performance.polling_hz?, p.name.clone()))
        })
        .max_by_key(|(started, _, _)| *started)
        .map(|(_, hz, name)| (hz, Some(name)))
        .unwrap_or((store.settings.polling_hz.unwrap_or(1000), None))
}

#[cfg(test)]
fn desired_rate(store: &Store, running: &[Running]) -> u32 {
    desired(store, running).0
}

/// How long the rate stays after the last linked game closes. Launchers
/// often exit just before the game starts; without this that would be three
/// resets (and ~15 s without a mouse) for one game start.
pub const GRACE: Duration = Duration::from_secs(20);

/// Never more than one receiver reset in this window, whatever happens.
/// Each reset takes the mouse away for about 5 seconds.
pub const MIN_GAP: Duration = Duration::from_secs(30);

/// How long to wait after the first, second and third failed change. After
/// the last one Nightdeck stops trying until the wanted rate changes.
pub const BACKOFF: [Duration; 3] = [Duration::from_secs(30), Duration::from_secs(120), Duration::from_secs(600)];

/// What came of asking for a rate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The receiver already had it: nothing was sent.
    Unchanged,
    /// Sent; the receiver reset and the mouse came back.
    Changed,
    /// Nothing was sent, e.g. the current rate couldn't be read.
    NotSent(String),
    /// Nothing was sent because the mouse is asleep: try again next tick,
    /// without counting it as a failure.
    Later,
    /// Sent, but it failed partway or the mouse didn't come back.
    Failed(String),
}

#[derive(Debug, Clone, Copy)]
struct Failure {
    hz: u32,
    count: usize,
    retry_at: Instant,
}

/// Remembers the last rate asked for, per device: when a different device
/// shows up (the real receiver after the simulated one), it gets the rate too.
#[derive(Default)]
pub struct Tracker {
    last: Option<u32>,
    conn: Option<Connection>,
    /// When the wanted rate went back to normal while an override was set.
    normal_since: Option<Instant>,
    /// The normal rate last time; a new one is the user's change, applied at once.
    normal: Option<u32>,
    /// When the real receiver was last reset. Survives device changes,
    /// because a reset is what makes the device change.
    last_reset: Option<Instant>,
    failure: Option<Failure>,
}

impl Tracker {
    pub fn next(&mut self, conn: Connection, desired: u32, normal: u32, now: Instant) -> Option<u32> {
        if self.conn != Some(conn) {
            self.conn = Some(conn);
            self.last = None;
            self.normal_since = None;
        }
        let normal_changed = self.normal.is_some_and(|n| n != normal);
        let leaving_game = !normal_changed && desired == normal && self.last.is_some_and(|l| l != normal);
        if leaving_game {
            let since = *self.normal_since.get_or_insert(now);
            if now.duration_since(since) < GRACE {
                self.normal = Some(normal);
                return None;
            }
        } else {
            self.normal_since = None;
        }
        let Some(hz) = step(self.last, desired) else {
            self.normal = Some(normal);
            return None;
        };
        // Held back below, the normal rate isn't recorded yet, so a change
        // by hand still goes out at once (no grace) when the wait is over.
        if let Some(f) = self.failure {
            if f.hz != hz {
                self.failure = None;
            } else if f.count >= BACKOFF.len() || now < f.retry_at {
                return None;
            }
        }
        let real = conn != Connection::Simulated;
        if real && self.last_reset.is_some_and(|t| now.duration_since(t) < MIN_GAP) {
            return None;
        }
        self.normal = Some(normal);
        self.last = Some(hz);
        self.normal_since = None;
        Some(hz)
    }

    /// Records what came of the rate `next` asked for. Returns true when
    /// that was the last try for this rate, so the user should be told.
    pub fn outcome(&mut self, o: &Outcome, now: Instant) -> bool {
        let real = self.conn.is_some_and(|c| c != Connection::Simulated);
        if real && matches!(o, Outcome::Changed | Outcome::Failed(_)) {
            self.last_reset = Some(now);
        }
        if matches!(o, Outcome::Unchanged | Outcome::Changed) {
            self.failure = None;
            return false;
        }
        if *o == Outcome::Later {
            self.last = None;
            return false;
        }
        let Some(hz) = self.last.take() else { return false };
        let count = match self.failure {
            Some(f) if f.hz == hz => f.count + 1,
            _ => 1,
        };
        self.failure = Some(Failure { hz, count, retry_at: now + BACKOFF[count - 1] });
        count == BACKOFF.len()
    }
}

/// The rate to send now, or None if it was already asked for.
pub fn step(last: Option<u32>, desired: u32) -> Option<u32> {
    (last != Some(desired)).then_some(desired)
}

pub fn running(sys: &mut System) -> Vec<Running> {
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    sys.processes()
        .values()
        .map(|p| Running { exe: p.name().to_string_lossy().into_owned(), started: p.start_time() })
        .collect()
}

/// Checks the running programs once a second and calls `change` when the
/// wanted rate is different from the last one asked for. A failed change is
/// tried again after `BACKOFF`, then given up on until the wanted rate
/// changes, and there's never more than one reset per `MIN_GAP`, so a
/// receiver that doesn't come back can't be reset over and over (issue #1).
pub fn spawn_polling_watcher(app: AppHandle, change: fn(&AppHandle, u32, Option<&str>) -> Outcome) {
    std::thread::spawn(move || {
        let mut sys = match System::new() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("polling watcher off: {e}");
                return;
            }
        };
        let mut tracker = Tracker::default();
        // The rate last answered with Later: asked again every second while
        // the mouse sleeps, but logged once (it filled the log on 2026-12-01).
        let mut waiting: Option<u32> = None;
        loop {
            let procs = running(&mut sys);
            let state = app.state::<crate::AppState>();
            // One lock at a time: change_polling takes them in the other order.
            let ((want, game), normal) = {
                let store = state.store.lock();
                (desired(&store, &procs), store.settings.polling_hz.unwrap_or(1000))
            };
            let conn = state.device.lock().connection();
            if let Some(hz) = tracker.next(conn, want, normal, Instant::now()) {
                let quiet = waiting == Some(hz);
                if !quiet {
                    nlog!("polling: want {hz} Hz ({}) on {conn:?}", game.as_deref().unwrap_or("normal rate"));
                }
                let outcome = change(&app, hz, game.as_deref());
                if outcome == Outcome::Later {
                    if !quiet {
                        nlog!("polling: Later (the mouse is asleep; asking every second)");
                    }
                    waiting = Some(hz);
                } else {
                    nlog!("polling: {outcome:?}");
                    waiting = None;
                }
                let gave_up = tracker.outcome(&outcome, Instant::now());
                if let Outcome::NotSent(e) | Outcome::Failed(e) = outcome {
                    let msg = if gave_up {
                        format!("{e} Nightdeck stopped trying; it tries again when a game starts or closes.")
                    } else {
                        e
                    };
                    let _ = app.emit("action-error", msg);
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
        let now = std::time::Instant::now();
        assert_eq!(t.next(Simulated, 8000, 8000, now), Some(8000));
        assert_eq!(t.next(Simulated, 8000, 8000, now), None);
        // The real receiver shows up later: send the rate to it too.
        assert_eq!(t.next(Receiver, 8000, 8000, now), Some(8000));
        assert_eq!(t.next(Receiver, 8000, 8000, now), None);
    }

    #[test]
    fn launcher_handoff_resets_once() {
        use crate::device::Connection::Receiver;
        use std::time::{Duration, Instant};
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut t = Tracker::default();
        assert_eq!(t.next(Receiver, 8000, 8000, at(0)), Some(8000));
        // Launcher starts (linked, 1000 Hz).
        assert_eq!(t.next(Receiver, 1000, 8000, at(1)), Some(1000));
        // Launcher exits before the game is up: hold the game rate for now.
        assert_eq!(t.next(Receiver, 8000, 8000, at(5)), None);
        // The game starts: still 1000, no change.
        assert_eq!(t.next(Receiver, 1000, 8000, at(9)), None);
        // The game closes: back to normal only after the grace period.
        assert_eq!(t.next(Receiver, 8000, 8000, at(100)), None);
        assert_eq!(t.next(Receiver, 8000, 8000, at(110)), None);
        assert_eq!(t.next(Receiver, 8000, 8000, at(121)), Some(8000));
    }

    fn secs(t0: Instant, s: u64) -> Instant {
        t0 + Duration::from_secs(s)
    }

    #[test]
    fn a_change_that_failed_is_tried_again_after_a_wait() {
        use crate::device::Connection::Receiver;
        let t0 = Instant::now();
        let mut t = Tracker::default();
        assert_eq!(t.next(Receiver, 8000, 8000, t0), Some(8000));
        assert!(!t.outcome(&Outcome::NotSent("no answer".into()), t0));
        assert_eq!(t.next(Receiver, 8000, 8000, secs(t0, 1)), None);
        assert_eq!(t.next(Receiver, 8000, 8000, secs(t0, 29)), None);
        assert_eq!(t.next(Receiver, 8000, 8000, secs(t0, 30)), Some(8000));
    }

    #[test]
    fn a_receiver_that_never_comes_back_is_reset_three_times_at_most() {
        // Issue #1: League starts (1000 Hz), and the mouse never comes back
        // after the reset. Ticks every second for an hour, swapping between
        // the simulated mouse and the receiver as the app would.
        use crate::device::Connection::{Receiver, Simulated};
        let t0 = Instant::now();
        let mut t = Tracker::default();
        t.next(Receiver, 8000, 8000, t0);
        t.outcome(&Outcome::Unchanged, t0);
        let mut resets = Vec::new();
        let mut told = 0;
        for s in 1..3600 {
            let conn = if s % 7 < 3 { Simulated } else { Receiver };
            if let Some(hz) = t.next(conn, 1000, 8000, secs(t0, s)) {
                assert_eq!(hz, 1000);
                if conn == Simulated {
                    t.outcome(&Outcome::Changed, secs(t0, s));
                    continue;
                }
                resets.push(s);
                if t.outcome(&Outcome::Failed("gone".into()), secs(t0, s)) {
                    told += 1;
                }
            }
        }
        assert!(resets.len() <= 3, "{resets:?}");
        assert!(resets.windows(2).all(|w| w[1] - w[0] >= MIN_GAP.as_secs()), "{resets:?}");
        assert_eq!(told, 1);
    }

    #[test]
    fn a_read_that_fails_never_counts_as_a_reset() {
        use crate::device::Connection::Receiver;
        let t0 = Instant::now();
        let mut t = Tracker::default();
        t.next(Receiver, 8000, 8000, t0);
        t.outcome(&Outcome::NotSent("couldn't read".into()), t0);
        t.next(Receiver, 8000, 8000, secs(t0, 30));
        t.outcome(&Outcome::Unchanged, secs(t0, 30));
        // A game starting straight after isn't held back by a reset window.
        assert_eq!(t.next(Receiver, 1000, 8000, secs(t0, 31)), Some(1000));
    }

    #[test]
    fn two_real_resets_are_at_least_the_window_apart() {
        use crate::device::Connection::Receiver;
        let t0 = Instant::now();
        let mut t = Tracker::default();
        assert_eq!(t.next(Receiver, 1000, 8000, t0), Some(1000));
        t.outcome(&Outcome::Changed, t0);
        // The normal rate is changed by hand right after.
        assert_eq!(t.next(Receiver, 4000, 4000, secs(t0, 5)), None);
        assert_eq!(t.next(Receiver, 4000, 4000, secs(t0, 30)), Some(4000));
    }

    #[test]
    fn asleep_mouse_waits_without_failing() {
        use crate::device::Connection::Receiver;
        let t0 = Instant::now();
        let mut t = Tracker::default();
        for s in 0..120 {
            assert_eq!(t.next(Receiver, 1000, 8000, secs(t0, s)), Some(1000));
            assert!(!t.outcome(&Outcome::Later, secs(t0, s)));
        }
        // Wakes: changed at once, no backoff left over.
        assert_eq!(t.next(Receiver, 1000, 8000, secs(t0, 121)), Some(1000));
    }

    #[test]
    fn giving_up_ends_when_the_game_closes() {
        use crate::device::Connection::Receiver;
        let t0 = Instant::now();
        let mut t = Tracker::default();
        let mut now = 0;
        for _ in 0..3 {
            while t.next(Receiver, 1000, 8000, secs(t0, now)).is_none() {
                now += 1;
            }
            t.outcome(&Outcome::Failed("gone".into()), secs(t0, now));
        }
        assert_eq!(t.next(Receiver, 1000, 8000, secs(t0, now + 5000)), None);
        // The game closed long ago: the normal rate is a different one, so it's tried.
        assert_eq!(t.next(Receiver, 8000, 8000, secs(t0, now + 5000)), Some(8000));
    }

    #[test]
    fn changing_the_normal_rate_applies_at_once() {
        use crate::device::Connection::Receiver;
        let now = std::time::Instant::now();
        let mut t = Tracker::default();
        assert_eq!(t.next(Receiver, 8000, 8000, now), Some(8000));
        assert_eq!(t.next(Receiver, 1000, 1000, now), Some(1000));
    }
}
