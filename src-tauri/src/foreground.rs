//! Which program is in front, for switching profiles per app.
//!
//! Windows and Linux X11 are covered by active-win-pos-rs, which also handles
//! KDE and Hyprland on Wayland. Other Wayland desktops report nothing, so
//! auto-switching simply doesn't happen there.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ForegroundApp {
    /// Program file name, e.g. "Warframe.x64.exe".
    pub exe: String,
    pub title: String,
    #[serde(skip)]
    pub pid: u64,
}

pub fn current() -> Option<ForegroundApp> {
    let win = active_win_pos_rs::get_active_window().ok()?;
    #[allow(unused_mut)]
    let mut exe = win
        .process_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| win.app_name.clone());

    #[cfg(target_os = "linux")]
    if let Some(real) = wine_exe(win.process_id, &exe) {
        exe = real;
    }

    if exe.is_empty() {
        return None;
    }
    Some(ForegroundApp { exe, title: win.title, pid: win.process_id })
}

/// Games run through Wine or Proton show up as "wine64-preloader" and similar.
/// The Windows program they're running is the first command-line argument.
#[cfg(target_os = "linux")]
fn wine_exe(pid: u64, exe: &str) -> Option<String> {
    let lower = exe.to_lowercase();
    if !(lower.starts_with("wine") || lower.contains("preloader")) {
        return None;
    }
    let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let argv0 = cmdline.split(|b| *b == 0).next()?;
    let argv0 = String::from_utf8_lossy(argv0);
    let name = argv0.rsplit(['/', '\\']).next()?.to_string();
    name.to_lowercase().ends_with(".exe").then_some(name)
}
