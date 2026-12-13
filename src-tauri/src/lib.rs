mod actions;
mod backup;
mod deck_focus;
mod device;
mod foreground;
mod game_profile;
mod log;
mod polling;
mod profiles;
mod remote_keys;

use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

use hidapi::HidApi;
use parking_lot::Mutex;
use serde::Serialize;
use tauri::{
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

use actions::{Action, Followup};
use device::{lab, Backend, Connection, DeviceInfo, SendStatus};
use log::nlog;
use polling::Outcome;
use profiles::{normalize_app, Binding, Profile, ReportTrigger, Settings, Store};

struct AppState {
    store: Mutex<Store>,
    store_path: PathBuf,
    api: Arc<Mutex<HidApi>>,
    device: Mutex<Box<dyn Backend>>,
    /// No saves to the mouse right after a polling change (device::SETTLE).
    hold: Mutex<device::WriteHold>,
    listener: Mutex<Option<lab::Reader>>,
    trigger: Mutex<Option<lab::Reader>>,
    /// Programs that were recently in front, newest first.
    recent_apps: Mutex<Vec<String>>,
}

type Res<T> = Result<T, String>;

fn err(e: impl ToString) -> String {
    e.to_string()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    store: Store,
    device: DeviceInfo,
    config_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ApplyReport {
    performance: SendStatus,
    lighting: SendStatus,
    buttons: SendStatus,
}

fn apply_profile(app: &AppHandle, p: &Profile) -> ApplyReport {
    let state = app.state::<AppState>();
    if state.hold.lock().defer(Instant::now()) {
        // Right after a polling change: the device watcher sends the active
        // profile when the mouse has settled.
        nlog!("apply {}: held until the mouse has settled after the polling change", p.name);
        let pending = || SendStatus::from(Err(device::DeviceError::ProtocolPending));
        return ApplyReport { performance: pending(), lighting: pending(), buttons: pending() };
    }
    let [performance, lighting, buttons] = with_reconnect(
        || state.device.lock().apply_profile(p),
        || reopen_device(&state),
    );
    let mut failed = false;
    for (what, r) in [("performance", &performance), ("lighting", &lighting), ("buttons", &buttons)] {
        match r {
            // Pending (e.g. on the cable) is expected, not a failure.
            Ok(()) | Err(device::DeviceError::ProtocolPending) => {}
            Err(e) => {
                nlog!("apply {}: {what} failed: {e}", p.name);
                failed = true;
            }
        }
    }
    if failed {
        log_recent(&**state.device.lock(), "the failed save");
    }
    let reset = state.device.lock().looks_reset();
    if reset && !RESET_WARNED.swap(true, Ordering::Relaxed) {
        warn_reset(app);
    } else if !reset && !failed {
        RESET_WARNED.store(false, Ordering::Relaxed);
    }
    ApplyReport { performance: performance.into(), lighting: lighting.into(), buttons: buttons.into() }
}

/// Whether the user was told the mouse reset itself. Once per reset.
static RESET_WARNED: AtomicBool = AtomicBool::new(false);

/// The mouse reset itself to factory settings (docs/PROTOCOL.md). Its Stream
/// Deck button types Ctrl+Alt+F12 again, which locks the keyboard in League,
/// and Nightdeck won't write to it until a backup is restored.
fn warn_reset(app: &AppHandle) {
    nlog!("device: the mouse looks reset to factory settings, told the user");
    notify(
        app,
        "Your mouse reset itself to factory settings. Its Stream Deck button types Ctrl+Alt+F12 again, \
         which locks the keyboard in League until pressed again. Open Nightdeck to restore a backup.",
    );
    let info = app.state::<AppState>().device.lock().info(false);
    let _ = app.emit("device-changed", &info);
}

/// True while the main window is in front or the deck is open. Only then
/// does Nightdeck ask the mouse for its DPI stage and battery: in a game it
/// sends the mouse nothing unless the profile changes. The main window can
/// sit open behind a fullscreen game, so it has to have focus.
fn windows_open(app: &AppHandle) -> bool {
    let main = app.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false));
    let deck = app.get_webview_window("deck").is_some_and(|w| w.is_visible().unwrap_or(false));
    main || deck
}

/// Writes the device's last commands to the log, oldest first:
/// `time target session command args -> answer`.
fn log_recent(dev: &dyn Backend, why: &str) {
    let lines = dev.recent_commands();
    if lines.is_empty() {
        return;
    }
    nlog!("last {} commands before {why}:", lines.len());
    for l in lines {
        nlog!("  {l}");
    }
}

type Sent = [Result<(), device::DeviceError>; 3];

/// Sends, and if USB said the device is gone, reconnects and sends once more.
/// The receiver can drop off USB and come back between two checks for it;
/// the old handle then fails every time ("The device is not connected").
fn with_reconnect(mut send: impl FnMut() -> Sent, reconnect: impl FnOnce()) -> Sent {
    let sent = send();
    if !sent.iter().any(|r| matches!(r, Err(device::DeviceError::Hid(_)))) {
        return sent;
    }
    reconnect();
    send()
}

/// Opens the receiver again, dropping the old handle.
fn reopen_device(state: &AppState) {
    let mut dev = state.device.lock();
    let mut api = state.api.lock();
    let _ = api.refresh_devices();
    // A simulated mouse never fails over USB, so this is always the real one.
    *dev = device::detect(&api, false);
    nlog!("reopened the device: {:?}", dev.connection());
}

/// The first time a real mouse shows up, copy its current settings (from
/// Web Hub or the factory) into the active profile instead of overwriting them.
fn import_from_mouse(app: &AppHandle) {
    let state = app.state::<AppState>();
    let (settings_done, buttons_done) = {
        let s = &state.store.lock().settings;
        (s.mouse_imported, s.buttons_imported)
    };
    if settings_done && buttons_done {
        return;
    }
    let mut profile = state.store.lock().active().clone();
    let ok = {
        let mut dev = state.device.lock();
        // 0.1.1 copied the settings but never the bindings: do just those
        // once, so remaps made in Web Hub aren't overwritten.
        if settings_done { dev.import_buttons(&mut profile) } else { dev.import(&mut profile) }
    };
    if !ok {
        return;
    }
    let mut store = state.store.lock();
    if let Some(slot) = store.profiles.iter_mut().find(|p| p.id == profile.id) {
        *slot = profile;
    }
    store.settings.mouse_imported = true;
    store.settings.buttons_imported = true;
    let _ = save(&state, &store);
    drop(store);
    let _ = app.emit("store-changed", ());
}

/// How long after the Stream Deck button's release the deck opens, so the
/// mouse's own key releases reach the game first (capture 15: ~3 ms).
const DECK_BUTTON_DELAY: Duration = Duration::from_millis(150);

/// The Stream Deck button's own event on the receiver. Used unless a
/// different trigger was recorded in the Lab.
fn builtin_trigger() -> ReportTrigger {
    ReportTrigger {
        vid: device::CORSAIR_VID,
        pid: device::corsair::RECEIVER_PID,
        usage_page: device::corsair::VENDOR_PAGE,
        usage: Some(device::corsair::EVENT_USAGE),
        prefix: "01 00 00 02 00 04".into(),
    }
}

/// `01 00 00 02 [buttons]`: every button's state as bits; the Stream Deck
/// button is 04 in byte 5. Act on its release, not the press, so the key the
/// button types (F24 once Nightdeck has written it) is up before the deck
/// shows. Any other button letting go
/// sends the same all-clear report, so only a release after its press counts.
fn deck_button_release() -> lab::ReleaseOf {
    lab::ReleaseOf::new(vec![0x01, 0x00, 0x00, 0x02], 5, 0x04)
}

fn save(state: &AppState, store: &Store) -> Res<()> {
    store.save(&state.store_path).map_err(|e| format!("Couldn't save settings: {e}"))
}

// ---------- Commands: profiles & device ----------

#[tauri::command(async)]
fn get_snapshot(app: AppHandle, state: State<AppState>) -> Snapshot {
    // Never hold the store while waiting for the device: change_polling holds
    // the device for seconds and then needs the store.
    let store = state.store.lock().clone();
    Snapshot {
        store,
        device: state.device.lock().info(windows_open(&app)),
        config_path: state.store_path.to_string_lossy().into_owned(),
    }
}

#[tauri::command(async)]
fn save_profile(app: AppHandle, state: State<AppState>, profile: Profile) -> Res<ApplyReport> {
    let mut store = state.store.lock();
    let Some(slot) = store.profiles.iter_mut().find(|p| p.id == profile.id) else {
        return Err(format!("No profile with id {}", profile.id));
    };
    *slot = profile.clone();
    save(&state, &store)?;
    let is_active = store.active_profile == profile.id;
    drop(store);
    Ok(if is_active {
        apply_profile(&app, &profile)
    } else {
        ApplyReport { performance: SendStatus::Sent, lighting: SendStatus::Sent, buttons: SendStatus::Sent }
    })
}

#[tauri::command]
fn create_profile(state: State<AppState>, name: String, copy_from: Option<String>) -> Res<Profile> {
    let mut store = state.store.lock();
    let id = format!("p{}", std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(err)?
        .as_millis());
    let profile = match copy_from.and_then(|src| store.profiles.iter().find(|p| p.id == src).cloned()) {
        Some(mut p) => {
            p.id = id;
            p.name = name;
            p
        }
        None => Profile::new(id, name),
    };
    store.profiles.push(profile.clone());
    save(&state, &store)?;
    Ok(profile)
}

#[tauri::command]
fn delete_profile(state: State<AppState>, id: String) -> Res<()> {
    let mut store = state.store.lock();
    if store.profiles.len() == 1 {
        return Err("You need at least one profile.".into());
    }
    store.profiles.retain(|p| p.id != id);
    if store.active_profile == id {
        store.active_profile = store.profiles[0].id.clone();
    }
    save(&state, &store)
}

fn activate(app: &AppHandle, id: &str) -> Res<ApplyReport> {
    let state = app.state::<AppState>();
    // The profile being left keeps the DPI stage picked with the mouse's
    // buttons: it isn't followed while no window is open.
    follow_dpi_stage(app, false);
    let mut store = state.store.lock();
    let profile = store
        .profiles
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .ok_or_else(|| format!("No profile with id {id}"))?;
    store.active_profile = id.to_string();
    save(&state, &store)?;
    drop(store);
    nlog!("profile: {}", profile.name);
    // Show the switch at once; sending to the mouse takes about a second.
    let _ = app.emit("profile-changed", id);
    Ok(apply_profile(app, &profile))
}

#[tauri::command(async)]
fn set_active_profile(app: AppHandle, id: String) -> Res<ApplyReport> {
    // A manual choice sticks until a linked game starts or closes.
    activate(&app, &id)
}

// ---------- Commands: per-app profiles ----------

#[tauri::command]
fn recent_apps(state: State<AppState>) -> Vec<String> {
    state.recent_apps.lock().clone()
}

/// Links a program to a profile. A program can only belong to one profile,
/// so it's removed from any other first.
#[tauri::command]
fn link_app(state: State<AppState>, profile_id: String, exe: String) -> Res<Store> {
    let name = exe.trim().rsplit(['/', '\\']).next().unwrap_or("").trim().to_string();
    if name.is_empty() {
        return Err("Enter a program name, like Warframe.x64.exe.".into());
    }
    let key = normalize_app(&name);
    let mut store = state.store.lock();
    if !store.profiles.iter().any(|p| p.id == profile_id) {
        return Err(format!("No profile with id {profile_id}"));
    }
    for p in store.profiles.iter_mut() {
        p.apps.retain(|a| normalize_app(a) != key);
        if p.id == profile_id {
            p.apps.push(name.clone());
        }
    }
    save(&state, &store)?;
    Ok(store.clone())
}

#[tauri::command]
fn unlink_app(state: State<AppState>, profile_id: String, exe: String) -> Res<Store> {
    let key = normalize_app(&exe);
    let mut store = state.store.lock();
    if let Some(p) = store.profiles.iter_mut().find(|p| p.id == profile_id) {
        p.apps.retain(|a| normalize_app(a) != key);
    }
    save(&state, &store)?;
    Ok(store.clone())
}

/// How often the program in front is checked, for the list of recent apps
/// to link. Cheap: no USB traffic.
const APP_CHECK: Duration = Duration::from_millis(250);

fn spawn_app_watcher(app: AppHandle) {
    std::thread::spawn(move || {
        let own_pid = std::process::id() as u64;
        let mut last: Option<String> = None;
        loop {
            std::thread::sleep(APP_CHECK);
            let Some(fg) = foreground::current() else { continue };
            // Our own windows (the deck, settings) don't count.
            if fg.pid == own_pid {
                continue;
            }
            let key = normalize_app(&fg.exe);
            if last.as_deref() == Some(key.as_str()) {
                continue;
            }
            last = Some(key.clone());

            let state = app.state::<AppState>();
            {
                let mut recent = state.recent_apps.lock();
                recent.retain(|e| normalize_app(e) != key);
                recent.insert(0, fg.exe.clone());
                recent.truncate(12);
            }
            let _ = app.emit("foreground-changed", &fg);
        }
    });
}

#[tauri::command(async)]
fn save_settings(app: AppHandle, state: State<AppState>, settings: Settings) -> Res<()> {
    let old = state.store.lock().settings.clone();
    register_shortcuts(&app, &settings.deck_shortcut)?;
    {
        let mut store = state.store.lock();
        store.settings = settings.clone();
        save(&state, &store)?;
    }
    if old.force_mock != settings.force_mock {
        *state.device.lock() = device::detect(&state.api.lock(), settings.force_mock);
    }
    restart_trigger(&app, settings.deck_trigger);
    Ok(())
}

// ---------- Mouse backups (#10) ----------

fn backup_dir(state: &AppState) -> PathBuf {
    state.store_path.parent().map(|p| p.to_path_buf()).unwrap_or_default()
}

/// Copies every file of the mouse's onboard profiles into a backup file.
fn make_backup(state: &AppState) -> Res<backup::BackupInfo> {
    let mut dev = state.device.lock();
    let conn = dev.connection();
    if conn == Connection::Simulated {
        return Err("No mouse is connected.".into());
    }
    let firmware = dev.info(true).firmware;
    let files = dev.backup().map_err(|e| format!("Couldn't read the mouse's settings: {e}"))?;
    drop(dev);
    let b = backup::MouseBackup::new(log::now(), format!("{conn:?}"), firmware, &files);
    let info = backup::save(&backup_dir(state), &b)?;
    nlog!("backup: {} files to {}", info.files, info.file);
    Ok(info)
}

/// The first time Nightdeck sees a mouse, and after its firmware changed,
/// before Nightdeck writes anything to it.
fn ensure_backup(state: &AppState) {
    let latest = backup::list(&backup_dir(state)).into_iter().next();
    let firmware = state.device.lock().info(true).firmware;
    let changed = match (&latest, &firmware) {
        (None, _) => true,
        // Backups made before firmware was recorded don't count as a change.
        (Some(b), Some(now)) => b.firmware.as_ref().is_some_and(|then| then != now),
        (Some(_), None) => false,
    };
    if !changed {
        return;
    }
    if let Err(e) = make_backup(state) {
        nlog!("backup failed: {e}");
    }
}

#[tauri::command(async)]
fn mouse_backups(state: State<AppState>) -> Vec<backup::BackupInfo> {
    backup::list(&backup_dir(&state))
}

#[tauri::command(async)]
fn back_up_mouse(state: State<AppState>) -> Res<backup::BackupInfo> {
    make_backup(&state)
}

/// Puts the mouse back the way the backup `file` has it. The mouse as it is
/// now is backed up first, and the active profile then takes what's on the
/// mouse, so Nightdeck doesn't write its own settings straight back over it.
#[tauri::command(async)]
fn restore_mouse(app: AppHandle, state: State<AppState>, file: String) -> Res<usize> {
    let files = backup::load(&backup_dir(&state), &file)?.files()?;
    // A reset mouse has nothing worth keeping, and can't be copied.
    if let Err(e) = make_backup(&state) {
        if !state.device.lock().looks_reset() {
            return Err(e);
        }
    }
    let written = state.device.lock().restore(&files).map_err(err)?;
    nlog!("restore: {written} files from {file}");
    let mut profile = state.store.lock().active().clone();
    if state.device.lock().import(&mut profile) {
        let mut store = state.store.lock();
        if let Some(slot) = store.profiles.iter_mut().find(|p| p.id == profile.id) {
            *slot = profile;
        }
        save(&state, &store)?;
        drop(store);
        let _ = app.emit("store-changed", ());
    }
    let info = state.device.lock().info(true);
    if !info.factory_reset {
        RESET_WARNED.store(false, Ordering::Relaxed);
    }
    let _ = app.emit("device-changed", &info);
    Ok(written)
}

/// What the device watcher found. Called by the UI every few seconds.
#[tauri::command(async)]
fn refresh_device(app: AppHandle, state: State<AppState>) -> DeviceInfo {
    state.device.lock().info(windows_open(&app))
}

/// How the mouse should be reached, from what's plugged in: the cable wins,
/// because the mouse talks over it whenever it's plugged in.
fn plugged_in(api: &HidApi) -> Connection {
    let has = |pid| {
        api.device_list().any(|d| {
            d.vendor_id() == device::CORSAIR_VID && d.product_id() == pid && d.usage_page() == device::corsair::VENDOR_PAGE
        })
    };
    if has(device::corsair::MOUSE_PID) {
        Connection::Cable
    } else if has(device::corsair::RECEIVER_PID) {
        Connection::Receiver
    } else {
        Connection::Simulated
    }
}

/// After a failed attempt to switch, wait this long before the next one.
const SWITCH_RETRY: Duration = Duration::from_secs(3);

/// Follows the cable and the receiver being plugged in and out, once a
/// second. Runs in the backend, so it keeps going while the window is hidden.
fn spawn_device_watcher(app: AppHandle) {
    std::thread::spawn(move || {
        let mut failed: Option<(Connection, Instant)> = None;
        let mut present = true;
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let state = app.state::<AppState>();
            if state.store.lock().settings.force_mock {
                continue;
            }
            // Busy sending or changing the polling rate: next time.
            let Some(mut dev) = state.device.try_lock() else { continue };
            if state.hold.lock().due(Instant::now()) {
                if dev.mouse_answers() {
                    drop(dev);
                    nlog!("device: mouse settled after the polling change, sending the profile");
                    let profile = state.store.lock().active().clone();
                    apply_profile(&app, &profile);
                    let _ = app.emit("store-changed", ());
                } else {
                    state.hold.lock().retry();
                }
                continue;
            }
            let current = dev.connection();
            if current == Connection::Receiver {
                let now_present = dev.mouse_present();
                if now_present && !present && !dev.mouse_answers() {
                    // On the receiver again but not answering yet: next second.
                    continue;
                }
                if now_present != std::mem::replace(&mut present, now_present) {
                    nlog!("device: mouse {}", if now_present { "woke up" } else { "asleep or off" });
                    if !now_present {
                        log_recent(&**dev, "the mouse went away");
                    }
                    let info = dev.info(windows_open(&app));
                    drop(dev);
                    let _ = app.emit("device-changed", &info);
                    if now_present {
                        // Whatever was saved while it slept goes out now.
                        let profile = state.store.lock().active().clone();
                        apply_profile(&app, &profile);
                    }
                    continue;
                }
            }
            let wanted = {
                let mut api = state.api.lock();
                let _ = api.refresh_devices();
                plugged_in(&api)
            };
            if wanted == current {
                failed = None;
                continue;
            }
            if failed.is_some_and(|(c, at)| c == wanted && at.elapsed() < SWITCH_RETRY) {
                continue;
            }
            let found = device::detect(&state.api.lock(), false);
            let now = found.connection();
            if now != wanted {
                if failed.is_none_or(|(c, _)| c != wanted) {
                    nlog!("device: {wanted:?} plugged in but didn't answer; still {current:?}");
                }
                failed = Some((wanted, Instant::now()));
                if now == current {
                    continue;
                }
            }
            nlog!("device: {current:?} -> {now:?}");
            *dev = found;
            let info = dev.info(windows_open(&app));
            drop(dev);
            let _ = app.emit("device-changed", &info);
            if now != Connection::Simulated && current == Connection::Simulated {
                ensure_backup(&state);
                import_from_mouse(&app);
            }
            if now != Connection::Simulated {
                // Anything that didn't reach the mouse goes out now; unchanged
                // files aren't written again.
                let profile = state.store.lock().active().clone();
                apply_profile(&app, &profile);
                let _ = app.emit("store-changed", ());
            }
        }
    });
}

/// How often Nightdeck asks the mouse which DPI stage it's on while a
/// window is open, to follow the mouse's own DPI buttons. With no window
/// open it's read only before a profile switch (see `activate`).
const DPI_STAGE_CHECK: Duration = Duration::from_secs(1);

fn spawn_dpi_stage_follower(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(DPI_STAGE_CHECK);
        if windows_open(&app) {
            // Busy saving or reconnecting: try again next time.
            follow_dpi_stage(&app, true);
        }
    });
}

/// Copies the mouse's DPI stage into the active profile. With `skip_if_busy`
/// it gives up instead of waiting for a save in progress.
fn follow_dpi_stage(app: &AppHandle, skip_if_busy: bool) {
    let state = app.state::<AppState>();
    // Settling after a polling change: leave the mouse alone.
    if state.hold.lock().held(Instant::now()) {
        return;
    }
    let mut dev = if skip_if_busy {
        let Some(dev) = state.device.try_lock() else { return };
        dev
    } else {
        state.device.lock()
    };
    if dev.connection() == Connection::Simulated || dev.looks_reset() {
        return;
    }
    let stage = dev.dpi_stage();
    drop(dev);
    let Some(stage) = stage else { return };
    let mut store = state.store.lock();
    if store.sync_dpi_stage(stage) {
        let _ = save(&state, &store);
        drop(store);
        let _ = app.emit("store-changed", ());
    }
}

// ---------- Polling rate ----------

/// Gives the receiver the polling rate `hz` (for the profile `game`, or the
/// normal rate). It resets the receiver, so it's only sent when the rate can
/// be read and is different: a failed read never causes a reset (issue #1).
/// Then it waits for the receiver to go away and come back, and re-sends the
/// active profile.
fn change_polling(app: &AppHandle, hz: u32, game: Option<&str>) -> Outcome {
    let force_mock = app.state::<AppState>().store.lock().settings.force_mock;
    let state = app.state::<AppState>();
    let mut dev = state.device.lock();
    if !dev.mouse_present() {
        // Asleep: setting the rate needs the mouse. Asked again next second.
        return Outcome::Later;
    }
    let mut now = dev.polling();
    if now.is_none() && dev.connection() != Connection::Simulated {
        // Maybe a stale USB handle: open the device again and read once more.
        drop(dev);
        reopen_device(&state);
        dev = state.device.lock();
        now = dev.polling();
    }
    match now {
        Some(current) if current == hz => return Outcome::Unchanged,
        Some(current) => nlog!("polling: {:?} has {current} Hz", dev.connection()),
        None => {
            return Outcome::NotSent("Couldn't read the polling rate from the mouse, so it wasn't changed.".into())
        }
    }
    let conn = dev.connection();
    let real = conn != Connection::Simulated;
    if real {
        // The receiver is gone for about 5 seconds, the mouse on its cable for
        // under one (capture 18).
        let pause = if conn == Connection::Cable { "for a moment" } else { "for about 5 seconds" };
        notify(app, &match game {
            Some(name) => format!("Polling {hz} Hz for {name}. The mouse pauses {pause}."),
            None => format!("Polling back to {hz} Hz. The mouse pauses {pause}."),
        });
    }
    if real {
        // From here until the mouse has settled, nothing is saved to it.
        state.hold.lock().start(Instant::now());
    }
    match dev.set_polling(hz) {
        Ok(()) => {}
        // The receiver can drop off USB before its answer is read (seen
        // 2026-12-01: "The device is not connected", yet it had 8000 Hz
        // afterwards). The rate is read back once it's here again.
        Err(device::DeviceError::Hid(e)) if real => {
            nlog!("polling: no answer ({e}); checking whether it went through");
        }
        Err(e) => return Outcome::Failed(format!("Couldn't change the polling rate: {e}.")),
    }
    if !real {
        return Outcome::Changed;
    }
    let _ = app.emit("device-reconnecting", ());

    // Whichever was changed resets: the receiver, or the mouse on its cable.
    let pid = if conn == Connection::Cable { device::corsair::MOUSE_PID } else { device::corsair::RECEIVER_PID };
    let present = || {
        let mut api = state.api.lock();
        let _ = api.refresh_devices();
        let present = api.device_list().any(|d| d.vendor_id() == device::CORSAIR_VID && d.product_id() == pid);
        present
    };
    // It answers first and drops off USB a moment later: the receiver for
    // seconds, the cable mouse for well under one, which this may not see.
    // Waiting the full time also means the reset is over before reconnecting.
    let gone = Instant::now() + Duration::from_secs(3);
    let mut left = false;
    while Instant::now() < gone {
        if !present() {
            left = true;
            if conn != Connection::Cable {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    nlog!("polling: {conn:?} {} USB", if left { "left" } else { "wasn't seen leaving" });
    let found = device::reconnect(
        || {
            let mut api = state.api.lock();
            let _ = api.refresh_devices();
            device::corsair::Nightsword::find(&api).map(|n| Box::new(n) as Box<dyn Backend>)
        },
        Duration::from_secs(10),
        Duration::from_millis(500),
    );
    let ok = found.is_some();
    *dev = found.unwrap_or_else(|| device::detect(&state.api.lock(), force_mock));
    let after = dev.polling();
    nlog!("polling: back: {ok}, now {:?} on {:?}", after, dev.connection());
    let info = dev.info(windows_open(app));
    drop(dev);
    let _ = app.emit("device-changed", &info);
    if !ok {
        return Outcome::Failed("The mouse didn't come back after changing the polling rate.".into());
    }
    if let Some(now) = after.filter(|&now| now != hz) {
        return Outcome::Failed(format!("The polling rate didn't change: it's still {now} Hz."));
    }
    // Nothing is sent to the mouse now: the device watcher sends the active
    // profile once device::SETTLE is over (see WriteHold).
    nlog!("polling: saves held for {} s while the mouse settles", device::SETTLE.as_secs());
    Outcome::Changed
}

/// A Windows notification from Nightdeck.
fn notify(app: &AppHandle, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    let _ = app.notification().builder().title("Nightdeck").body(body).show();
}

// ---------- Commands: actions & deck ----------

async fn run_and_follow(app: &AppHandle, action: &Action) -> Res<()> {
    let obs = app.state::<AppState>().store.lock().settings.obs.clone();
    match actions::run(action, &obs).await.map_err(err)? {
        Followup::None => Ok(()),
        Followup::SwitchProfile(id) => activate(app, &id).map(|_| ()),
    }
}

#[tauri::command]
async fn run_action(app: AppHandle, action: Action) -> Res<()> {
    run_and_follow(&app, &action).await
}

/// A key on the deck was pressed. Hides the deck first so keystrokes go to
/// whatever window was in front before it opened.
#[tauri::command]
async fn press_deck_key(app: AppHandle, page: usize, index: usize) -> Res<()> {
    let action = {
        let state = app.state::<AppState>();
        let store = state.store.lock();
        store
            .active()
            .deck
            .pages
            .get(page)
            .and_then(|p| p.keys.get(index))
            .and_then(|k| k.as_ref())
            .map(|k| k.action.clone())
    };
    hide_deck(&app);
    let Some(action) = action else { return Ok(()) };
    tokio::time::sleep(Duration::from_millis(120)).await;
    run_and_follow(&app, &action).await
}

#[tauri::command]
fn toggle_deck_window(app: AppHandle) {
    toggle_deck(&app);
}

#[tauri::command]
fn hide_deck_window(app: AppHandle) {
    hide_deck(&app);
}

// ---------- Commands: lab ----------

#[tauri::command]
fn lab_scan(state: State<AppState>, all: bool) -> Vec<lab::Interface> {
    lab::scan(&mut state.api.lock(), all)
}

#[tauri::command]
fn lab_listen(app: AppHandle, state: State<AppState>, path: String) -> Res<()> {
    let handle = app.clone();
    let reader = lab::listen(&state.api, &path, move |r| {
        let _ = handle.emit("lab-report", r);
    })?;
    *state.listener.lock() = Some(reader);
    Ok(())
}

#[tauri::command]
fn lab_stop(state: State<AppState>) {
    state.listener.lock().take();
}

#[tauri::command]
fn lab_send(state: State<AppState>, path: String, hex: String, kind: lab::ReportKind) -> Res<()> {
    lab::send(&state.api, &path, &hex, kind)
}

#[tauri::command]
fn set_deck_trigger(app: AppHandle, state: State<AppState>, trigger: Option<ReportTrigger>) -> Res<()> {
    {
        let mut store = state.store.lock();
        store.settings.deck_trigger = trigger.clone();
        save(&state, &store)?;
    }
    restart_trigger(&app, trigger);
    Ok(())
}

// ---------- Deck window ----------

static LAST_TOGGLE: Mutex<Option<std::time::Instant>> = Mutex::new(None);

/// Keys the deck answers to. It never has focus on Windows (see
/// `deck_focus`), so while it's open they're taken as global shortcuts and
/// passed on as `deck-key` events, and given back when it closes.
const DECK_KEYS: [&str; 17] = [
    "Escape", "Enter", "Tab", "Shift+Tab", "ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Digit1", "Digit2",
    "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9",
];

/// Takes the deck's keys (`on`) or gives them back.
pub(crate) fn deck_keys(app: &AppHandle, on: bool) {
    if !cfg!(windows) {
        // Elsewhere the deck has focus and gets the keys itself.
        return;
    }
    let gs = app.global_shortcut();
    for k in DECK_KEYS {
        if on {
            if let Err(e) = gs.register(k) {
                nlog!("deck: couldn't take {k}: {e}");
            }
        } else {
            let _ = gs.unregister(k);
        }
    }
}

/// Which deck key this shortcut is, if any.
fn deck_key(shortcut: &Shortcut) -> Option<&'static str> {
    DECK_KEYS.into_iter().find(|k| k.parse::<Shortcut>().is_ok_and(|s| &s == shortcut))
}

fn toggle_deck(app: &AppHandle) {
    // The button event and a keyboard shortcut can arrive together; only act once.
    {
        let mut last = LAST_TOGGLE.lock();
        if last.is_some_and(|t| t.elapsed() < Duration::from_millis(300)) {
            return;
        }
        *last = Some(std::time::Instant::now());
    }
    let Some(win) = app.get_webview_window("deck") else { return };
    if win.is_visible().unwrap_or(false) {
        deck_focus::hide(&win);
        return;
    }
    // Open centred on the cursor, kept on the cursor's monitor.
    let placed = (|| {
        let cursor = app.cursor_position().ok()?;
        let monitor = app.monitor_from_point(cursor.x, cursor.y).ok()??;
        // Size it for this monitor's scaling every time. A game that changes
        // the display mode (or a monitor with other scaling) can leave the
        // window at its old pixel size while the page is drawn at the new
        // scale, which squeezes the deck into a corner of itself.
        let scale = monitor.scale_factor();
        let size = PhysicalSize::new(
            (DECK_SIZE.0 * scale).round() as u32,
            (DECK_SIZE.1 * scale).round() as u32,
        );
        let _ = win.set_size(size);
        let (mp, ms) = (monitor.position(), monitor.size());
        let (x, y) = deck_origin(
            (cursor.x as i32, cursor.y as i32),
            (size.width, size.height),
            (mp.x, mp.y, ms.width, ms.height),
        );
        win.set_position(PhysicalPosition::new(x, y)).ok()
    })();
    if placed.is_none() {
        let _ = win.center();
    }
    let _ = win.emit("deck-opened", ());
    deck_focus::show(&win);
    deck_keys(app, true);
}

/// The deck window's size in logical pixels; tauri.conf.json has the same.
const DECK_SIZE: (f64, f64) = (560.0, 370.0);

/// Top-left corner for the deck: centred on the cursor, but kept inside the
/// monitor (x, y, width, height). All in physical pixels.
fn deck_origin(cursor: (i32, i32), deck: (u32, u32), monitor: (i32, i32, u32, u32)) -> (i32, i32) {
    let place = |c: i32, size: u32, start: i32, span: u32| {
        let max = start + span as i32 - size as i32;
        (c - size as i32 / 2).min(max).max(start)
    };
    (place(cursor.0, deck.0, monitor.0, monitor.2), place(cursor.1, deck.1, monitor.1, monitor.3))
}

fn hide_deck(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("deck") {
        deck_focus::hide(&win);
    }
}

/// Registers the deck shortcut and F13–F21, the keys buttons with a
/// Nightdeck action type (see remote_keys.rs).
fn register_shortcuts(app: &AppHandle, deck_shortcut: &str) -> Res<()> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let names = remote_keys::REMOTE_BUTTONS
        .into_iter()
        .filter_map(remote_keys::shortcut_name)
        .chain([remote_keys::STREAM_DECK_SHORTCUT.to_string()]);
    for name in names {
        if let Err(e) = gs.register(name.as_str()) {
            nlog!("couldn't register {name}: {e}");
        }
    }
    if deck_shortcut.trim().is_empty() {
        return Ok(());
    }
    gs.register(deck_shortcut)
        .map_err(|e| format!("Couldn't use \"{deck_shortcut}\" as a shortcut: {e}"))
}

/// Whether a shortcut event runs its binding. A mouse button's F13–F21 key
/// runs on its release: what it does (switching profiles) can rewrite the
/// mouse, and doing that while the mouse is still holding the key leaves the
/// key stuck down, repeating forever. The deck shortcut opens on the press.
fn acts_on(mouse_button: bool, state: ShortcutState) -> bool {
    match state {
        ShortcutState::Released => mouse_button,
        ShortcutState::Pressed => !mouse_button,
    }
}

/// Which button's F13–F21 key (or the Stream Deck button's F24) this
/// shortcut is, if any.
fn remote_button(shortcut: &Shortcut) -> Option<&'static str> {
    let is = |name: &str| name.parse::<Shortcut>().is_ok_and(|s| &s == shortcut);
    if is(remote_keys::STREAM_DECK_SHORTCUT) {
        return Some("streamDeck");
    }
    remote_keys::REMOTE_BUTTONS.into_iter().find(|b| remote_keys::shortcut_name(b).is_some_and(|n| is(&n)))
}

/// The Stream Deck button's F24 counts only on the cable; wirelessly the
/// button's event already ran its binding. Checked off the UI thread,
/// because the device may be busy sending.
fn stream_deck_key(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if app.state::<AppState>().device.lock().connection() != Connection::Cable {
            return;
        }
        let h = app.clone();
        let _ = app.run_on_main_thread(move || run_binding(&h, "streamDeck"));
    });
}

fn restart_trigger(app: &AppHandle, trigger: Option<ReportTrigger>) {
    let state = app.state::<AppState>();
    let mut slot = state.trigger.lock();
    slot.take();
    let release = trigger.is_none().then(deck_button_release);
    let t = trigger.unwrap_or_else(builtin_trigger);
    let handle = app.clone();
    *slot = Some(lab::watch_trigger(state.api.clone(), t, release, move || {
        std::thread::sleep(DECK_BUTTON_DELAY);
        let h = handle.clone();
        let _ = handle.run_on_main_thread(move || deck_button_pressed(&h));
    }));
}

/// The Stream Deck button was pressed. What it does depends on the active
/// profile, so it can open the deck in one game and do something else in another.
fn deck_button_pressed(app: &AppHandle) {
    run_binding(app, "streamDeck");
}

/// Switches to the next Nightdeck profile and sends it to the mouse, like a
/// manual switch. Runs off the UI thread because it talks to the mouse.
fn next_profile(app: &AppHandle) {
    use std::sync::atomic::{AtomicBool, Ordering};
    /// Presses while a switch is still being sent to the mouse are dropped.
    static SWITCHING: AtomicBool = AtomicBool::new(false);
    if SWITCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let id = state.store.lock().next_profile_id();
        match activate(&app, &id) {
            Ok(_) => notify_profile(&app, &id),
            Err(e) => {
                let _ = app.emit("action-error", e);
            }
        }
        SWITCHING.store(false, Ordering::SeqCst);
    });
}

/// A linked game started or closed: switch unless that profile is already on.
fn auto_switch(app: &AppHandle, id: &str) {
    let current = app.state::<AppState>().store.lock().active_profile.clone();
    if current == id {
        return;
    }
    match activate(app, id) {
        Ok(_) => notify_profile(app, id),
        Err(e) => {
            let _ = app.emit("action-error", e);
        }
    }
}

/// A Windows notification naming the profile a mouse button switched to.
fn notify_profile(app: &AppHandle, id: &str) {
    let name = app.state::<AppState>().store.lock().profiles.iter().find(|p| p.id == id).map(|p| p.name.clone());
    if let Some(name) = name {
        notify(app, &format!("Switched to {name}"));
    }
}

/// Runs the Nightdeck side of a button's binding in the active profile: the
/// Stream Deck button's event, or a button typing its F13–F21 key.
fn run_binding(app: &AppHandle, button: &str) {
    let binding = app
        .state::<AppState>()
        .store
        .lock()
        .active()
        .buttons
        .get(button)
        .cloned()
        .unwrap_or(Binding::Default);
    let is_deck_button = button == "streamDeck";
    let action = match binding {
        Binding::OpenDeck => return toggle_deck(app),
        Binding::Default if is_deck_button => return toggle_deck(app),
        Binding::NextProfile => return next_profile(app),
        Binding::Action { action } => action,
        // Everything below runs on the mouse itself, except what the Stream
        // Deck button can't put there (key combinations, keys it can't type).
        _ if !is_deck_button || device::corsair::stream_deck_on_mouse(&binding) => return,
        Binding::Default | Binding::Disabled => return,
        Binding::Hotkey { keys } => Action::Hotkey { keys },
        Binding::Mouse { button } => {
            if let Err(e) = actions::click_mouse(&button) {
                let _ = app.emit("action-error", e.to_string());
            }
            return;
        }
        // These change the mouse's DPI, which needs the decoded protocol.
        Binding::DpiUp | Binding::DpiDown | Binding::DpiCycle | Binding::DpiShift { .. } => return,
    };
    let h = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = run_and_follow(&h, &action).await {
            let _ = h.emit("action-error", e);
        }
    });
}

fn show_main(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

// ---------- Entry ----------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Starting Nightdeck again (e.g. from the Start menu while it's in
        // the tray) shows the running copy instead of opening a second one.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if let Some(key) = deck_key(shortcut) {
                        if event.state() == ShortcutState::Pressed {
                            let _ = app.emit_to("deck", "deck-key", key);
                        }
                        return;
                    }
                    let button = remote_button(shortcut);
                    if acts_on(button.is_some(), event.state()) {
                        match button {
                            Some("streamDeck") => stream_deck_key(app),
                            Some(button) => run_binding(app, button),
                            None => toggle_deck(app),
                        }
                    }
                })
                .build(),
        )
        .setup(|app| {
            let store_path = app.path().app_config_dir()?.join("nightdeck.json");
            log::init(store_path.with_file_name("nightdeck.log"));
            nlog!("Nightdeck {} started", app.package_info().version);
            let store = Store::load(&store_path);
            let api = HidApi::new()?;
            let settings = store.settings.clone();

            // Register state before anything slow: the windows are already
            // loading and ask for it straight away. The real mouse is looked
            // for in the background, so a sleeping mouse can't hold up startup.
            app.manage(AppState {
                store: Mutex::new(store),
                store_path,
                api: Arc::new(Mutex::new(api)),
                device: Mutex::new(Box::new(device::mock::MockMouse::default())),
                hold: Mutex::new(device::WriteHold::default()),
                listener: Mutex::new(None),
                trigger: Mutex::new(None),
                recent_apps: Mutex::new(Vec::new()),
            });

            let handle = app.handle().clone();
            if let Some(deck) = app.get_webview_window("deck") {
                deck_focus::setup(&deck);
            }
            if let Err(e) = register_shortcuts(&handle, &settings.deck_shortcut) {
                eprintln!("{e}");
            }
            restart_trigger(&handle, settings.deck_trigger);
            spawn_app_watcher(handle.clone());
            game_profile::spawn(handle.clone(), auto_switch);
            polling::spawn_polling_watcher(handle.clone(), change_polling);
            spawn_dpi_stage_follower(handle.clone());
            spawn_device_watcher(handle.clone());
            {
                let h = handle.clone();
                std::thread::spawn(move || {
                    let state = h.state::<AppState>();
                    let force_mock = state.store.lock().settings.force_mock;
                    let found = device::detect(&state.api.lock(), force_mock);
                    let real = found.connection() != Connection::Simulated;
                    *state.device.lock() = found;
                    if real {
                        ensure_backup(&state);
                        import_from_mouse(&h);
                        let active = state.store.lock().active().clone();
                        apply_profile(&h, &active);
                    }
                    let _ = h.emit("store-changed", ());
                });
            }

            // Tray
            let open = MenuItem::with_id(app, "open", "Open Nightdeck", true, None::<&str>)?;
            let deck = MenuItem::with_id(app, "deck", "Show deck", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &deck, &quit])?;
            let mut tray = TrayIconBuilder::new()
                .tooltip("Nightdeck")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main(app),
                    "deck" => toggle_deck(app),
                    "quit" => app.exit(0),
                    _ => {}
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;

            // Closing the main window hides it to the tray.
            if let Some(main) = app.get_webview_window("main") {
                let h = handle.clone();
                main.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        let state = h.state::<AppState>();
                        if state.store.lock().settings.close_to_tray {
                            api.prevent_close();
                            if let Some(w) = h.get_webview_window("main") {
                                let _ = w.hide();
                            }
                        } else {
                            h.exit(0);
                        }
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            save_profile,
            create_profile,
            delete_profile,
            set_active_profile,
            save_settings,
            refresh_device,
            run_action,
            press_deck_key,
            toggle_deck_window,
            hide_deck_window,
            lab_scan,
            lab_listen,
            lab_stop,
            lab_send,
            set_deck_trigger,
            recent_apps,
            link_app,
            unlink_app,
            mouse_backups,
            back_up_mouse,
            restore_mouse,
        ])
        .build(tauri::generate_context!())
        .expect("error while starting Nightdeck")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                // Leave the mouse working on its own, as if Nightdeck was never there.
                app.state::<AppState>().device.lock().release();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::DeviceError;

    fn unplugged() -> Result<(), DeviceError> {
        Err(DeviceError::Hid(hidapi::HidError::HidApiError { message: "The device is not connected.".into() }))
    }

    #[test]
    fn a_dead_usb_handle_reconnects_and_sends_again() {
        let mut tries = 0;
        let mut reconnected = false;
        let r = with_reconnect(
            || {
                tries += 1;
                if tries == 1 { [Ok(()), unplugged(), unplugged()] } else { [Ok(()), Ok(()), Ok(())] }
            },
            || reconnected = true,
        );
        assert!(reconnected);
        assert_eq!(tries, 2);
        assert!(r.iter().all(|x| x.is_ok()));
    }

    #[test]
    fn other_errors_do_not_reconnect() {
        let mut tries = 0;
        let r = with_reconnect(
            || {
                tries += 1;
                [Ok(()), Err(DeviceError::Protocol("refused".into())), Ok(())]
            },
            || panic!("must not reconnect"),
        );
        assert_eq!(tries, 1);
        assert!(r[1].is_err());
    }

    // A 1920x1080 monitor at the origin and a 560x370 deck.
    const SCREEN: (i32, i32, u32, u32) = (0, 0, 1920, 1080);
    const DECK: (u32, u32) = (560, 370);

    #[test]
    fn deck_centres_on_the_cursor() {
        assert_eq!(deck_origin((960, 540), DECK, SCREEN), (680, 355));
    }

    #[test]
    fn deck_stays_on_screen_near_an_edge() {
        assert_eq!(deck_origin((5, 5), DECK, SCREEN), (0, 0));
        assert_eq!(deck_origin((1915, 1075), DECK, SCREEN), (1360, 710));
    }

    #[test]
    fn deck_stays_on_a_second_monitor_left_of_the_first() {
        let left = (-2560, 0, 2560, 1440);
        assert_eq!(deck_origin((-2555, 700), DECK, left), (-2560, 515));
    }

    #[test]
    fn deck_keys_parse_and_are_found() {
        for k in DECK_KEYS {
            let s: Shortcut = k.parse().unwrap_or_else(|e| panic!("{k}: {e}"));
            assert_eq!(deck_key(&s), Some(k));
        }
        assert_ne!(deck_key(&"Tab".parse().unwrap()), deck_key(&"Shift+Tab".parse().unwrap()));
        assert_eq!(deck_key(&"F19".parse().unwrap()), None);
    }

    #[test]
    fn f24_is_the_stream_deck_button_f19_the_profile_button() {
        let f = |n: &str| remote_button(&n.parse::<Shortcut>().unwrap());
        assert_eq!(f("F24"), Some("streamDeck"));
        assert_eq!(f("F19"), Some("profile"));
        assert_eq!(f("F22"), None);
        assert_eq!(f("Ctrl+Alt+D"), None);
    }

    #[test]
    fn mouse_button_keys_run_on_release_the_deck_shortcut_on_press() {
        assert!(acts_on(true, ShortcutState::Released));
        assert!(!acts_on(true, ShortcutState::Pressed));
        assert!(acts_on(false, ShortcutState::Pressed));
        assert!(!acts_on(false, ShortcutState::Released));
    }

    #[test]
    fn deck_button_fires_on_its_own_release_only() {
        // Press is 01 00 00 02 00 04, release 01 00 00 02 00 00 (capture 15).
        // Left click letting go sends the same release; it mustn't open the deck.
        let mut r = deck_button_release();
        assert!(!r.feed(&[1, 0, 0, 2, 1, 0]));
        assert!(!r.feed(&[1, 0, 0, 2, 0, 0]));
        assert!(!r.feed(&[1, 0, 0, 2, 0, 4]));
        assert!(r.feed(&[1, 0, 0, 2, 0, 0]));
        assert!(DECK_BUTTON_DELAY >= Duration::from_millis(100));
    }
}
