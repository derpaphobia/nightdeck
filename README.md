# Nightdeck

Settings and a Stream Deck-style overlay for the Corsair Nightsword v2 Wireless SD, without Corsair Web Hub. Runs on Windows and Linux.

## What works now

- **Profiles:** create, rename, copy, delete and switch. Everything is saved to one JSON file.
- **Performance:** up to 5 DPI stages with indicator colours, sniper DPI, polling rate (125 Hz–8 kHz), lift-off distance and angle snapping.
- **Lighting:** solid, breathing, colour shift and rainbow effects, with brightness, speed and an option to turn lighting off on battery. The mouse picture previews the effect, and the app's accent colour follows it.
- **Buttons:** reassign every button except left click to a mouse button, a keyboard shortcut, DPI cycle, sniper, the deck, or any action.
- **Deck:** your own Stream Deck. A grid of up to 8×4 keys with multiple pages, drag to rearrange, and a test button for each key. It opens as an overlay on whichever monitor your cursor is on. Close it with Esc, arrow keys move around, Enter or 1–9 press a key.
- **Per-app profiles:** link games and programs to a profile in the Apps tab, and Nightdeck switches when one comes to the front. When you leave the game it goes back to the profile you pick as "everything else". Choosing a profile by hand sticks until a linked app comes to the front. Linux games running through Wine or Proton are recognised by their `.exe` name.
- **Stream Deck button per profile:** the button follows the current profile, so it can open the deck in one game and run a shortcut or action in another.
- **Actions** (deck keys and buttons): keyboard shortcuts, media keys, open apps or websites, type text, run commands, OBS (scenes, recording, streaming, mute), switch profile, or several actions in a row.
- **Lab:** lists Corsair HID interfaces, shows raw reports live, can send reports for testing, and lets you pick a report as the deck trigger.
- **Tray:** closing the window keeps Nightdeck running in the tray.

## What's waiting on the mouse

Corsair doesn't publish the protocol. Until the USB captures in [docs/CAPTURE_GUIDE.md](docs/CAPTURE_GUIDE.md) are decoded:

- Nightdeck **detects** the mouse, but settings are only saved in Nightdeck, not sent to the mouse. The sidebar says so.
- Battery and firmware readouts come from the simulated mouse.
- The deck opens with **Ctrl+Alt+D** (you can change it in Settings). Once you've done capture 14/15, you can make the Stream Deck button itself open it from the Lab tab, even before the rest is decoded.

All protocol work happens in one file: `src-tauri/src/device/corsair.rs` (the `TODO(protocol)` spots). Nothing else has to change.

## Running it

You need [Node 22+](https://nodejs.org) and [Rust](https://rustup.rs).

**Windows:** install the "Desktop development with C++" workload from the Visual Studio Build Tools. WebView2 is already part of Windows 10/11.

**Linux (Debian/Ubuntu):**

```bash
sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libudev-dev libxdo-dev build-essential
```

Then:

```bash
npm install
npm run tauri dev       # run with hot reload
npm run tauri build     # installers in src-tauri/target/release/bundle/
```

To work on the UI without Rust, use `npm run dev` and open http://localhost:1420. A simulated backend answers in the browser.

**Prefer not to install Rust?** Push the project to a GitHub repo and run the **Build** workflow from the Actions tab. It produces the Windows `.msi`/`.exe` and Linux `.deb`/`.rpm`/`.AppImage` installers.

### Linux notes

- **USB access:** the `.deb` and `.rpm` install a udev rule so Nightdeck can reach the mouse without root. For the AppImage or `tauri dev`, install it by hand:
  ```bash
  sudo cp packaging/70-nightdeck.rules /etc/udev/rules.d/
  sudo udevadm control --reload-rules && sudo udevadm trigger
  ```
- **Per-app switching** works on X11, KDE and Hyprland. Other Wayland desktops (such as GNOME) don't say which window is in front, so profiles won't switch by themselves there.
- **Wayland:** global shortcuts and simulated keystrokes are limited on Wayland by design. Everything works on X11. On Wayland the deck opens fine from the tray and from the Lab trigger, but keyboard-shortcut actions may need an X11 session.
- The overlay needs a compositor for transparency. Without one, the corners are square.

## Layout

```
src/                      Svelte UI
  App.svelte              sidebar + tabs
  views/                  Performance, Lighting, Buttons, Deck, Apps, Lab, Settings
  deck/DeckOverlay.svelte the overlay window
  lib/api.ts              calls into Rust, plus the in-browser stand-in
src-tauri/src/
  lib.rs                  commands, tray, overlay window, shortcut
  profiles.rs             data model and settings file
  actions.rs              what keys and buttons can do
  device/corsair.rs       the real mouse (protocol goes here)
  device/mock.rs          simulated mouse
  device/lab.rs           raw HID tools and the deck trigger
  foreground.rs           which program is in front (per-app profiles)
docs/CAPTURE_GUIDE.md     how to record the protocol
```

## Before you use it every day

Close Corsair Web Hub while Nightdeck is in charge of the mouse. Otherwise the two may overwrite each other's onboard settings. The Elgato Stream Deck app can stay installed, but it will also react to the Stream Deck button.
