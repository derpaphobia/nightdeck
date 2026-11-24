//! A game's profile follows the game running, not the window in front:
//! alt-tabbing out of a game keeps its profile. Nightdeck only switches
//! when the game that should decide changes, so a profile picked by hand
//! stays until a linked game starts or closes.

use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use crate::polling::{running, Running, GRACE};
use crate::profiles::Store;

/// The profile of the most recently started running program that has one.
pub fn desired_profile(store: &Store, running: &[Running]) -> Option<String> {
    running
        .iter()
        .filter_map(|r| Some((r.started, store.profile_for_app(&r.exe)?.id.clone())))
        .max_by_key(|(started, _)| *started)
        .map(|(_, id)| id)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Switch {
    To(String),
    /// Back to the normal (fallback) profile.
    Normal,
}

/// Turns "which game's profile should be on" into switches, only when that
/// changes. After the last game closes it waits `GRACE`: launchers often
/// exit just before their game starts.
#[derive(Default)]
pub struct Follower {
    wanted: Option<String>,
    closed_since: Option<Instant>,
}

impl Follower {
    pub fn next(&mut self, desired: Option<String>, now: Instant) -> Option<Switch> {
        if desired == self.wanted {
            self.closed_since = None;
            return None;
        }
        match desired {
            Some(id) => {
                self.wanted = Some(id.clone());
                self.closed_since = None;
                Some(Switch::To(id))
            }
            None => {
                let since = *self.closed_since.get_or_insert(now);
                if now.duration_since(since) < GRACE {
                    return None;
                }
                self.wanted = None;
                self.closed_since = None;
                Some(Switch::Normal)
            }
        }
    }
}

/// Checks the running programs once a second and switches profiles when a
/// linked game starts or closes.
pub fn spawn(app: AppHandle, switch_to: fn(&AppHandle, &str)) {
    std::thread::spawn(move || {
        let Ok(mut sys) = sysinfo::System::new() else { return };
        let mut follower = Follower::default();
        loop {
            let procs = running(&mut sys);
            let state = app.state::<crate::AppState>();
            let (on, desired, normal) = {
                let store = state.store.lock();
                (store.settings.auto_switch, desired_profile(&store, &procs), store.fallback_id())
            };
            if on {
                match follower.next(desired, Instant::now()) {
                    Some(Switch::To(id)) => switch_to(&app, &id),
                    Some(Switch::Normal) => switch_to(&app, &normal),
                    None => {}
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
        let everyday = Profile::new("e".into(), "Everyday".into());
        let mut league = Profile::new("l".into(), "League".into());
        league.apps = vec!["League of Legends.exe".into()];
        let mut warframe = Profile::new("w".into(), "Warframe".into());
        warframe.apps = vec!["Warframe.x64.exe".into()];
        Store { settings: Settings::default(), active_profile: "e".into(), profiles: vec![everyday, league, warframe] }
    }

    fn run(exe: &str, started: u64) -> Running {
        Running { exe: exe.into(), started }
    }

    #[test]
    fn a_running_game_picks_its_profile() {
        let procs = [run("explorer.exe", 1), run("League of Legends.exe", 50)];
        assert_eq!(desired_profile(&store(), &procs).as_deref(), Some("l"));
        assert_eq!(desired_profile(&store(), &[run("explorer.exe", 1)]), None);
    }

    #[test]
    fn the_game_started_last_wins() {
        let procs = [run("Warframe.x64.exe", 10), run("League of Legends.exe", 50)];
        assert_eq!(desired_profile(&store(), &procs).as_deref(), Some("l"));
    }

    #[test]
    fn a_game_starting_switches_to_its_profile() {
        let mut f = Follower::default();
        let t = Instant::now();
        assert_eq!(f.next(None, t), None);
        assert_eq!(f.next(Some("l".into()), t), Some(Switch::To("l".into())));
    }

    #[test]
    fn a_running_game_does_not_switch_again() {
        // So a profile picked by hand while the game runs stays.
        let mut f = Follower::default();
        let t = Instant::now();
        f.next(Some("l".into()), t);
        assert_eq!(f.next(Some("l".into()), t + Duration::from_secs(60)), None);
    }

    #[test]
    fn closing_the_game_goes_back_to_normal_after_the_grace_period() {
        let mut f = Follower::default();
        let t = Instant::now();
        f.next(Some("l".into()), t);
        assert_eq!(f.next(None, t + Duration::from_secs(1)), None);
        assert_eq!(f.next(None, t + GRACE), None);
        assert_eq!(f.next(None, t + GRACE + Duration::from_secs(1)), Some(Switch::Normal));
        assert_eq!(f.next(None, t + GRACE + Duration::from_secs(2)), None);
    }

    #[test]
    fn a_game_back_within_the_grace_period_does_not_switch() {
        // A launcher closing just before the game starts.
        let mut f = Follower::default();
        let t = Instant::now();
        f.next(Some("l".into()), t);
        f.next(None, t + Duration::from_secs(1));
        assert_eq!(f.next(Some("l".into()), t + Duration::from_secs(5)), None);
        assert_eq!(f.next(Some("l".into()), t + GRACE + Duration::from_secs(5)), None);
    }

    #[test]
    fn another_game_starting_switches_at_once() {
        let mut f = Follower::default();
        let t = Instant::now();
        f.next(Some("l".into()), t);
        f.next(None, t + Duration::from_secs(1));
        assert_eq!(f.next(Some("w".into()), t + Duration::from_secs(2)), Some(Switch::To("w".into())));
    }
}
