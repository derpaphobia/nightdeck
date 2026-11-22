//! Bringing the deck to the front over a game, and handing focus back.
//!
//! Tauri's `set_focus` can't take focus from another program's window, so on
//! Windows it fakes an Alt key press to get round that. The game receives the
//! Alt press and then loses focus before the release, and keeps thinking Alt
//! is held: its keys stop working. This module never sends keys.

use parking_lot::Mutex;

/// The window that was in front when the deck opened.
static PREVIOUS: Mutex<Option<isize>> = Mutex::new(None);

/// Which window to hand focus back to when the deck closes. Only when the deck
/// still has focus: if the person clicked another window, that one keeps it.
fn give_back_to(previous: Option<isize>, deck: isize, foreground: isize) -> Option<isize> {
    previous.filter(|&p| p != 0 && p != deck && foreground == deck)
}

/// Shows the deck in front and gives it keyboard focus.
pub fn show(win: &tauri::WebviewWindow) {
    let _ = win.show();
    #[cfg(windows)]
    if let Some(deck) = hwnd(win) {
        let foreground = unsafe { sys::GetForegroundWindow() };
        if foreground != deck {
            *PREVIOUS.lock() = Some(foreground);
        }
        unsafe { sys::bring_to_front(deck, foreground) };
        return;
    }
    let _ = win.set_focus();
}

/// Hides the deck and, if it still had focus, gives it back to the window
/// that had it before (the game).
pub fn hide(win: &tauri::WebviewWindow) {
    #[cfg(windows)]
    if let Some(deck) = hwnd(win) {
        let previous = PREVIOUS.lock().take();
        let foreground = unsafe { sys::GetForegroundWindow() };
        // Before hiding: while the deck is in front, Nightdeck is allowed to
        // choose the next window. Once hidden, Windows picks one itself.
        if let Some(target) = give_back_to(previous, deck, foreground) {
            unsafe {
                if sys::IsWindow(target) != 0 {
                    sys::SetForegroundWindow(target);
                }
            }
        }
    }
    let _ = win.hide();
}

#[cfg(windows)]
fn hwnd(win: &tauri::WebviewWindow) -> Option<isize> {
    win.hwnd().ok().map(|h| h.0 as isize)
}

#[cfg(windows)]
mod sys {
    #[link(name = "user32")]
    extern "system" {
        pub fn GetForegroundWindow() -> isize;
        pub fn SetForegroundWindow(hwnd: isize) -> i32;
        pub fn BringWindowToTop(hwnd: isize) -> i32;
        pub fn IsWindow(hwnd: isize) -> i32;
        pub fn GetWindowThreadProcessId(hwnd: isize, pid: *mut u32) -> u32;
        pub fn AttachThreadInput(attach: u32, to: u32, yes: i32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetCurrentThreadId() -> u32;
    }

    /// Windows only lets the program in front pick the foreground window.
    /// Sharing the front window's input queue for a moment counts as that.
    pub unsafe fn bring_to_front(deck: isize, foreground: isize) {
        if foreground == deck {
            return;
        }
        let me = GetCurrentThreadId();
        let other = if foreground != 0 { GetWindowThreadProcessId(foreground, std::ptr::null_mut()) } else { 0 };
        let attached = other != 0 && other != me && AttachThreadInput(me, other, 1) != 0;
        SetForegroundWindow(deck);
        BringWindowToTop(deck);
        if attached {
            AttachThreadInput(me, other, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::give_back_to;

    const GAME: isize = 0x100;
    const DECK: isize = 0x200;
    const BROWSER: isize = 0x300;

    #[test]
    fn closing_the_deck_gives_focus_back_to_the_game() {
        assert_eq!(give_back_to(Some(GAME), DECK, DECK), Some(GAME));
    }

    #[test]
    fn a_window_the_person_clicked_keeps_focus() {
        assert_eq!(give_back_to(Some(GAME), DECK, BROWSER), None);
    }

    #[test]
    fn nothing_to_give_back_without_a_previous_window() {
        assert_eq!(give_back_to(None, DECK, DECK), None);
        assert_eq!(give_back_to(Some(0), DECK, DECK), None);
        assert_eq!(give_back_to(Some(DECK), DECK, DECK), None);
    }
}
