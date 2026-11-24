//! Showing the deck over a game without taking focus from it.
//!
//! A game that loses focus misses key releases (it then thinks Ctrl or Alt
//! is held) and lets go of the cursor (League stops scrolling at the screen
//! edge). Tauri's `set_focus` makes it worse by faking an Alt press to get
//! round Windows' focus rules. So on Windows the deck never takes focus: it
//! can't be activated (WS_EX_NOACTIVATE), is shown without activating, and
//! clicks on it still work. The game keeps focus the whole time.

/// Run once at startup.
pub fn setup(win: &tauri::WebviewWindow) {
    #[cfg(windows)]
    let _ = win.set_focusable(false);
    #[cfg(not(windows))]
    let _ = win;
}

/// Shows the deck in front.
pub fn show(win: &tauri::WebviewWindow) {
    #[cfg(windows)]
    if let Some(deck) = hwnd(win) {
        unsafe {
            sys::ShowWindow(deck, sys::SW_SHOWNOACTIVATE);
            sys::SetWindowPos(deck, sys::HWND_TOPMOST, 0, 0, 0, 0, sys::SWP_KEEP);
        }
        diag("opened", deck);
        close_on_click_outside(win.clone(), deck);
        return;
    }
    let _ = win.show();
    let _ = win.set_focus();
}

/// Whether a point is off the deck. `rect` is left, top, right, bottom
/// (right and bottom are just past the window, as Windows reports them).
#[cfg_attr(not(windows), allow(dead_code))]
fn outside(rect: [i32; 4], (x, y): (i32, i32)) -> bool {
    let [l, t, r, b] = rect;
    x < l || x >= r || y < t || y >= b
}

/// The deck never has focus, so it gets no blur or Esc. Close it when a
/// mouse button goes down anywhere else instead, like a menu.
#[cfg(windows)]
fn close_on_click_outside(win: tauri::WebviewWindow, deck: isize) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static OPENED: AtomicU64 = AtomicU64::new(0);
    let me = OPENED.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        // Ignore a button that's already down when the deck opens.
        let mut was_down = true;
        while OPENED.load(Ordering::SeqCst) == me && unsafe { sys::IsWindowVisible(deck) } != 0 {
            std::thread::sleep(std::time::Duration::from_millis(15));
            let down = unsafe { [0x01, 0x02, 0x04].iter().any(|&vk| sys::GetAsyncKeyState(vk) < 0) };
            if down && !was_down {
                let mut p = [0i32; 2];
                let mut r = [0i32; 4];
                let off = unsafe { sys::GetCursorPos(&mut p) != 0 && sys::GetWindowRect(deck, &mut r) != 0 }
                    && outside(r, (p[0], p[1]));
                if off {
                    hide(&win);
                    return;
                }
            }
            was_down = down;
        }
    });
}

pub fn hide(win: &tauri::WebviewWindow) {
    #[cfg(windows)]
    if let Some(deck) = hwnd(win) {
        // Natively, like show: Tauri's own idea of "visible" is never set.
        unsafe { sys::ShowWindow(deck, sys::SW_HIDE) };
        diag("closed", deck);
        return;
    }
    let _ = win.hide();
}

#[cfg(windows)]
fn hwnd(win: &tauri::WebviewWindow) -> Option<isize> {
    win.hwnd().ok().map(|h| h.0 as isize)
}

/// Logs who has focus and whether Ctrl/Alt look held, now and shortly after.
/// For tracking down games losing keys after the deck.
#[cfg(windows)]
fn diag(what: &'static str, deck: isize) {
    std::thread::spawn(move || {
        let mut waited = 0;
        for ms in [0u64, 300, 1000] {
            std::thread::sleep(std::time::Duration::from_millis(ms - waited));
            waited = ms;
            let (fg, ctrl, alt, gui, clip) = unsafe {
                let mut gui: sys::GuiThreadInfo = std::mem::zeroed();
                gui.size = std::mem::size_of::<sys::GuiThreadInfo>() as u32;
                // Thread 0: whichever thread owns the foreground window (the game).
                sys::GetGUIThreadInfo(0, &mut gui);
                let mut clip = [0i32; 4];
                sys::GetClipCursor(&mut clip);
                (
                    sys::GetForegroundWindow(),
                    sys::GetAsyncKeyState(0x11) < 0,
                    sys::GetAsyncKeyState(0x12) < 0,
                    gui,
                    clip,
                )
            };
            let name = |h: isize| if h == deck { "deck".to_string() } else { format!("{h:#x}") };
            eprintln!(
                "[deck] {what} +{ms}ms: foreground={} active={} focus={} capture={} flags={:#x} clip={clip:?} ctrl={ctrl} alt={alt}",
                name(fg),
                name(gui.active),
                name(gui.focus),
                name(gui.capture),
                gui.flags,
            );
        }
    });
}

#[cfg(windows)]
mod sys {
    pub const SW_HIDE: i32 = 0;
    pub const SW_SHOWNOACTIVATE: i32 = 4;
    pub const HWND_TOPMOST: isize = -1;
    /// SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE
    pub const SWP_KEEP: u32 = 0x0001 | 0x0002 | 0x0010;

    #[link(name = "user32")]
    extern "system" {
        pub fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        pub fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
        pub fn GetForegroundWindow() -> isize;
        pub fn GetAsyncKeyState(vk: i32) -> i16;
        pub fn IsWindowVisible(hwnd: isize) -> i32;
        pub fn GetCursorPos(point: *mut [i32; 2]) -> i32;
        pub fn GetWindowRect(hwnd: isize, rect: *mut [i32; 4]) -> i32;
        pub fn GetGUIThreadInfo(thread: u32, info: *mut GuiThreadInfo) -> i32;
        pub fn GetClipCursor(rect: *mut [i32; 4]) -> i32;
    }

    /// GUITHREADINFO
    #[repr(C)]
    pub struct GuiThreadInfo {
        pub size: u32,
        pub flags: u32,
        pub active: isize,
        pub focus: isize,
        pub capture: isize,
        pub menu_owner: isize,
        pub move_size: isize,
        pub caret: isize,
        pub caret_rect: [i32; 4],
    }
}

#[cfg(test)]
mod tests {
    use super::outside;

    // left, top, right, bottom
    const DECK: [i32; 4] = [100, 100, 860, 600];

    #[test]
    fn a_click_on_the_deck_is_inside() {
        assert!(!outside(DECK, (100, 100)));
        assert!(!outside(DECK, (500, 300)));
    }

    #[test]
    fn a_click_past_any_edge_is_outside() {
        assert!(outside(DECK, (99, 300)));
        assert!(outside(DECK, (860, 300)));
        assert!(outside(DECK, (500, 99)));
        assert!(outside(DECK, (500, 600)));
    }
}
