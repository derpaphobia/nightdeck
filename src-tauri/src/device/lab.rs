//! Raw HID tools for decoding the protocol: list interfaces, watch their
//! input reports, send reports, and a watcher that opens the deck when a
//! recorded report shows up.

use std::{
    ffi::CString,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use hidapi::HidApi;
use parking_lot::Mutex;
use serde::Serialize;

use super::CORSAIR_VID;
use crate::profiles::ReportTrigger;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Interface {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub product: String,
    pub usage_page: u16,
    pub usage: u16,
    pub interface_number: i32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub ms: u128,
    pub path: String,
    pub hex: String,
}

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")
}

pub fn from_hex(s: &str) -> Result<Vec<u8>, String> {
    s.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
        .map(|t| {
            u8::from_str_radix(t.trim_start_matches("0x"), 16)
                .map_err(|_| format!("\"{t}\" isn't a hex byte"))
        })
        .collect()
}

fn now_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}

/// Lists HID interfaces. Corsair-only unless `all` is set.
pub fn scan(api: &mut HidApi, all: bool) -> Vec<Interface> {
    let _ = api.refresh_devices();
    api.device_list()
        .filter(|d| all || d.vendor_id() == CORSAIR_VID)
        .map(|d| Interface {
            path: d.path().to_string_lossy().into_owned(),
            vid: d.vendor_id(),
            pid: d.product_id(),
            product: d.product_string().unwrap_or("").to_string(),
            usage_page: d.usage_page(),
            usage: d.usage(),
            interface_number: d.interface_number(),
        })
        .collect()
}

/// A background read loop that can be stopped.
pub struct Reader {
    stop: Arc<AtomicBool>,
}

impl Reader {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Reads input reports from one interface and passes each to `on_report`.
pub fn listen(
    api: &Arc<Mutex<HidApi>>,
    path: &str,
    on_report: impl Fn(Report) + Send + 'static,
) -> Result<Reader, String> {
    let cpath = CString::new(path).map_err(|e| e.to_string())?;
    let dev = api.lock().open_path(&cpath).map_err(|e| e.to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let path = path.to_string();
    thread::spawn(move || {
        let mut buf = [0u8; 256];
        while !flag.load(Ordering::Relaxed) {
            match dev.read_timeout(&mut buf, 100) {
                Ok(0) => {}
                Ok(n) => on_report(Report { ms: now_ms(), path: path.clone(), hex: to_hex(&buf[..n]) }),
                Err(_) => break, // unplugged
            }
        }
    });
    Ok(Reader { stop })
}

#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReportKind {
    Output,
    Feature,
}

pub fn send(api: &Arc<Mutex<HidApi>>, path: &str, hex: &str, kind: ReportKind) -> Result<(), String> {
    let bytes = from_hex(hex)?;
    if bytes.is_empty() {
        return Err("Enter at least one byte. The first byte is the report ID (use 00 if there isn't one).".into());
    }
    let cpath = CString::new(path).map_err(|e| e.to_string())?;
    let dev = api.lock().open_path(&cpath).map_err(|e| e.to_string())?;
    match kind {
        ReportKind::Output => dev.write(&bytes).map(|_| ()),
        ReportKind::Feature => dev.send_feature_report(&bytes),
    }
    .map_err(|e| e.to_string())
}

/// Keeps looking for the interface named in `trigger`, and calls `fire`
/// whenever a report starting with the recorded bytes arrives.
pub fn watch_trigger(
    api: Arc<Mutex<HidApi>>,
    trigger: ReportTrigger,
    fire: impl Fn() + Send + 'static,
) -> Reader {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let prefix = from_hex(&trigger.prefix).unwrap_or_default();
    thread::spawn(move || {
        let mut last_fire = Instant::now() - Duration::from_secs(1);
        while !flag.load(Ordering::Relaxed) {
            let dev = {
                let mut api = api.lock();
                let _ = api.refresh_devices();
                let opened = api
                    .device_list()
                    .find(|d| {
                        d.vendor_id() == trigger.vid
                            && d.product_id() == trigger.pid
                            && d.usage_page() == trigger.usage_page
                            && trigger.usage.is_none_or(|u| d.usage() == u)
                    })
                    .and_then(|d| d.open_device(&api).ok());
                opened
            };
            let Some(dev) = dev else {
                thread::sleep(Duration::from_secs(2));
                continue;
            };
            let mut buf = [0u8; 256];
            while !flag.load(Ordering::Relaxed) {
                match dev.read_timeout(&mut buf, 100) {
                    Ok(0) => {}
                    Ok(n) => {
                        if !prefix.is_empty()
                            && buf[..n].starts_with(&prefix)
                            && last_fire.elapsed() > Duration::from_millis(250)
                        {
                            last_fire = Instant::now();
                            fire();
                        }
                    }
                    Err(_) => break, // unplugged; go back to searching
                }
            }
        }
    });
    Reader { stop }
}
