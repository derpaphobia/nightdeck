//! Copies of the files on the mouse (#10). Nightdeck makes one the first
//! time it sees a mouse, before it writes anything, and another before every
//! restore, so a restore can be undone too. Saved as
//! `mouse-backup-<date>.json` next to `nightdeck.json`, files in hex.

use std::{
    collections::BTreeMap,
    fs,
    path::Path,
};

use serde::{Deserialize, Serialize};

use crate::device::lab::{from_hex, to_hex};

const PREFIX: &str = "mouse-backup-";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MouseBackup {
    /// When it was made, e.g. `2026-11-30 14:05:09Z`.
    pub made: String,
    /// How the mouse was connected (Receiver or Cable).
    pub connection: String,
    /// The mouse's firmware then, if known.
    #[serde(default)]
    pub firmware: Option<String>,
    /// File id (`6eee`) → contents (`60 6d 00 00 …`).
    pub files: BTreeMap<String, String>,
}

/// What the UI lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub file: String,
    pub made: String,
    pub files: usize,
    pub firmware: Option<String>,
    /// It has a profile list. One taken of a mouse that had reset itself
    /// (2026-12-01) holds only an empty `6eee` and can't be restored.
    pub restorable: bool,
}

impl MouseBackup {
    pub fn new(made: String, connection: String, firmware: Option<String>, files: &BTreeMap<u16, Vec<u8>>) -> Self {
        let files = files.iter().map(|(id, data)| (format!("{id:04x}"), to_hex(data))).collect();
        Self { made, connection, firmware, files }
    }

    pub fn files(&self) -> Result<BTreeMap<u16, Vec<u8>>, String> {
        self.files
            .iter()
            .map(|(id, hex)| {
                let id = u16::from_str_radix(id, 16).map_err(|_| format!("\"{id}\" isn't a file id"))?;
                Ok((id, from_hex(hex)?))
            })
            .collect()
    }

    fn info(&self, file: String) -> BackupInfo {
        let restorable = self.files.get("6eee").is_some_and(|list| !list.trim().is_empty());
        BackupInfo { file, made: self.made.clone(), files: self.files.len(), firmware: self.firmware.clone(), restorable }
    }
}

/// `2026-11-30 14:05:09Z` → `mouse-backup-2026-11-30-140509`.
fn stem(made: &str) -> String {
    let compact: String = made.trim_end_matches('Z').replace(' ', "-").replace(':', "");
    format!("{PREFIX}{compact}")
}

/// Saves `b` in `dir` under a name from its date, never over another backup.
pub fn save(dir: &Path, b: &MouseBackup) -> Result<BackupInfo, String> {
    let stem = stem(&b.made);
    let name = (1..)
        .map(|n| if n == 1 { format!("{stem}.json") } else { format!("{stem}-{n}.json") })
        .find(|name| !dir.join(name).exists())
        .expect("some name is free");
    let json = serde_json::to_string_pretty(b).map_err(|e| e.to_string())?;
    fs::write(dir.join(&name), json).map_err(|e| format!("Couldn't save the backup: {e}"))?;
    Ok(b.info(name))
}

/// The backups in `dir`, newest first.
pub fn list(dir: &Path) -> Vec<BackupInfo> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<BackupInfo> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.starts_with(PREFIX) || !name.ends_with(".json") {
                return None;
            }
            load(dir, &name).ok().map(|b| b.info(name))
        })
        .collect();
    out.sort_by(|a, b| b.made.cmp(&a.made).then(b.file.cmp(&a.file)));
    out
}

/// Reads the backup called `file` in `dir`. Only names `list` gives are accepted.
pub fn load(dir: &Path, file: &str) -> Result<MouseBackup, String> {
    let plain = !file.contains(['/', '\\']) && file != ".." && file.starts_with(PREFIX) && file.ends_with(".json");
    if !plain {
        return Err(format!("\"{file}\" isn't a mouse backup."));
    }
    let text = fs::read_to_string(dir.join(file)).map_err(|e| format!("Couldn't read the backup: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("The backup can't be read: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("nightdeck-backup-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn files() -> BTreeMap<u16, Vec<u8>> {
        BTreeMap::from([(0x6eee, vec![0x60, 0x6d, 0, 0]), (0x6d62, vec![0x3d, 0xd4, 0x0e, 0x00])])
    }

    #[test]
    fn files_survive_saving_and_loading() {
        let d = dir("roundtrip");
        let b = MouseBackup::new("2026-11-30 14:05:09Z".into(), "Receiver".into(), None, &files());
        let info = save(&d, &b).unwrap();
        assert_eq!(info.file, "mouse-backup-2026-11-30-140509.json");
        assert_eq!(info.files, 2);
        assert_eq!(load(&d, &info.file).unwrap().files().unwrap(), files());
    }

    #[test]
    fn never_saves_over_another_backup() {
        let d = dir("collide");
        let b = MouseBackup::new("2026-11-30 14:05:09Z".into(), "Cable".into(), None, &files());
        assert_eq!(save(&d, &b).unwrap().file, "mouse-backup-2026-11-30-140509.json");
        assert_eq!(save(&d, &b).unwrap().file, "mouse-backup-2026-11-30-140509-2.json");
    }

    #[test]
    fn lists_newest_first_and_ignores_other_files() {
        let d = dir("list");
        for made in ["2026-11-29 10:00:00Z", "2026-11-30 09:00:00Z"] {
            save(&d, &MouseBackup::new(made.into(), "Receiver".into(), None, &files())).unwrap();
        }
        fs::write(d.join("nightdeck.json"), "{}").unwrap();
        fs::write(d.join("mouse-backup-broken.json"), "not json").unwrap();
        let made: Vec<String> = list(&d).into_iter().map(|b| b.made).collect();
        assert_eq!(made, vec!["2026-11-30 09:00:00Z", "2026-11-29 10:00:00Z"]);
    }

    #[test]
    fn a_copy_of_a_reset_mouse_is_not_restorable() {
        // mouse-backup-2026-12-01-121821.json: made of the reset mouse.
        let d = dir("reset");
        let good = save(&d, &MouseBackup::new("2026-11-30 21:21:57Z".into(), "Receiver".into(), None, &files())).unwrap();
        let empty = BTreeMap::from([(0x6eee, vec![])]);
        let reset = save(&d, &MouseBackup::new("2026-12-01 12:18:21Z".into(), "Cable".into(), None, &empty)).unwrap();
        assert!(good.restorable);
        assert!(!reset.restorable);
    }

    #[test]
    fn only_backup_names_can_be_loaded() {
        let d = dir("names");
        assert!(load(&d, "../nightdeck.json").is_err());
        assert!(load(&d, "nightdeck.json").is_err());
        assert!(load(&d, "mouse-backup-x/../../secret.json").is_err());
    }
}
