# Nightdeck

Settings and a Stream Deck-style overlay for the **Corsair Nightsword v2 Wireless SD**, without Corsair Web Hub or iCUE. Windows; Linux is in beta.

## Installing

Download `Nightdeck_<version>_x64-setup.exe` from the [latest release](https://github.com/derpaphobia/nightdeck/releases/latest) and run it.

- **"Windows protected your PC":** the installer isn't code-signed, so SmartScreen warns the first time. Click **More info → Run anyway**. Nightdeck's updates are signed, and the app only installs updates signed with the project's key.
- **Updates:** Nightdeck checks for a new version when it starts and offers to install it. Settings → Version can check by hand.
- **Close Corsair Web Hub and iCUE** while Nightdeck runs. Both would write to the mouse too and overwrite each other's settings.

The first time Nightdeck connects to your mouse, it copies the settings already on it (from Web Hub or the factory) into the active profile, and saves a backup of everything stored on the mouse before changing anything. Settings → Mouse backup can put the mouse back the way it was.

## What it does

- **Profiles:** create, rename, copy, delete and switch. Everything is saved in one file, `nightdeck.json`.
- **Performance:** up to 5 DPI stages with indicator colours, sniper DPI, polling rate (125 Hz–8 kHz), lift-off distance, angle snapping, and when the mouse goes to sleep.
- **Lighting:** static, rainbow, colour shift, colour pulse, watercolour and horizon effects, or off, with brightness, speed, random or two alternating colours, and Horizon's direction. Power saving (lights off, and the mouse sleeps sooner) and lights off while moving. The mouse picture previews the effect, and the app's accent colour follows it.
- **Buttons:** every button except left click can be a mouse button, a key or key combination, DPI up/down/cycle, sniper, off, the deck, the next profile, or any action. Bindings are stored on the mouse, so they work without Nightdeck running (Nightdeck's own actions need it running).
- **Stream Deck button:** has the same choices as the other buttons, per profile, so it can open the deck in one game and be a held key in another.
- **Deck:** your own Stream Deck. A grid of up to 8×4 keys on several pages, drag to rearrange, a test button for each key. It opens as an overlay on whichever monitor the cursor is on, without taking focus from the game. While it's open, 1–9 or the arrow keys and Enter press a key, Tab changes the page, and Esc closes it; those keys go back to the game as soon as it closes.
- **Per-app profiles:** link games and programs to a profile in the Apps tab. Nightdeck switches while one runs (alt-tabbing out keeps it) and goes back 20 seconds after it closes. A profile can also have its own polling rate while its game runs.
- **Actions** (deck keys and buttons): keyboard shortcuts, media keys, open apps or websites, type text, run commands, OBS (scenes, recording, streaming, mute), switch profile, or several in a row.
- **Wireless or cable:** works through the receiver and over the USB-C cable, and follows you when you plug the cable in or out.
- **Tray:** closing the window keeps Nightdeck running in the tray.

## Good to know

- **Saving makes the lights flash white** for about a second. The mouse does that whenever its settings are written; Web Hub does the same.
- **Polling rate changes pause the mouse:** about 5 seconds on the receiver (it restarts), a moment on the cable. Per-game rates therefore change when the game starts and closes, never while you play.
- **Nightdeck's own actions** on mouse buttons (open the deck, next profile, deck actions) are triggered by keys the mouse types (F13–F24). Some games with kernel anti-cheat, such as League of Legends, keep those keys from reaching Nightdeck while they're in front. Wirelessly, the Stream Deck button doesn't depend on that.
- **Firmware:** tested with mouse firmware 8.1.33 and 8.4.46 (shown in Settings). On other versions Nightdeck shows a notice.
- **Something wrong?** `nightdeck.log` next to `nightdeck.json` (Settings shows where) records polling changes, reconnects and saves. Attach it to an [issue](https://github.com/derpaphobia/nightdeck/issues).

## How it talks to the mouse

The protocol was decoded from USB captures of Corsair Web Hub; [docs/PROTOCOL.md](docs/PROTOCOL.md) has everything known so far, and [docs/CAPTURE_GUIDE.md](docs/CAPTURE_GUIDE.md) how the captures were made. Settings are files on the mouse: Nightdeck reads them, changes only what it needs to, and only writes what changed.

**Not yet:** Watercolor's random/alternating colours, and Bluetooth.

## Linux (beta)

Nightdeck builds and runs on Linux, but hasn't been tested with the mouse there yet. Reports are welcome.

- **USB access:** the `.deb` and `.rpm` install a udev rule so Nightdeck can reach the mouse without root. For the AppImage, install it by hand:
  ```bash
  sudo cp packaging/70-nightdeck.rules /etc/udev/rules.d/
  sudo udevadm control --reload-rules && sudo udevadm trigger
  ```
- **Recently in front** (the Apps tab's list to link from) works on X11, KDE and Hyprland. Other Wayland desktops (such as GNOME) don't say which window is in front; add programs by name there. Games through Wine or Proton are recognised by their `.exe` name.
- **Wayland** limits global shortcuts and simulated keystrokes by design. Everything works on X11; on Wayland the deck opens from the tray, but keyboard-shortcut actions may need an X11 session.
- The overlay needs a compositor for transparency. Without one, the corners are square.

## Building it yourself

You need [Node 22+](https://nodejs.org) and [Rust](https://rustup.rs).

- **Windows:** the "Desktop development with C++" workload from the Visual Studio Build Tools. WebView2 is part of Windows 10/11.
- **Linux (Debian/Ubuntu):**
  ```bash
  sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libudev-dev libxdo-dev build-essential
  ```

Then:

```bash
npm install
npm run tauri dev          # run with hot reload
cd src-tauri && cargo test # protocol tests against bytes from real captures
```

To work on the UI without Rust, run `npm run dev` and open http://localhost:1420; a simulated mouse answers in the browser.

Release installers are built by GitHub Actions (`.github/workflows/build.yml`) when a `v*` tag is pushed, and signed there for the updater. A local `npm run tauri build` needs the updater signing key (`TAURI_SIGNING_PRIVATE_KEY`) set; without it, build on GitHub.

## Layout

```
src/                         Svelte UI
  App.svelte                 top bar, mouse picture, tabs
  views/                     Performance, Lighting, Buttons, Deck, Apps, Settings, Lab
  deck/DeckOverlay.svelte    the overlay window
  lib/api.ts                 calls into Rust, plus the in-browser stand-in
src-tauri/src/
  lib.rs                     commands, tray, overlay window, shortcuts, device watcher
  profiles.rs                data model and settings file
  actions.rs                 what keys and buttons can do
  polling.rs                 polling rate per running game
  backup.rs                  backups of the mouse's files
  log.rs                     nightdeck.log
  device/corsair/            the mouse protocol (transport, files, codec, buttons, a fake mouse for tests)
  device/mock.rs             simulated mouse
  device/lab.rs              raw HID tools and the Stream Deck button's event
docs/                        protocol notes and the capture guide
```

## Licence

Nightdeck is free software under the [GNU General Public License v3.0 or later](LICENSE): you may use, share and change it, and if you share a changed version, it has to stay under the GPL with its source available.

Nightdeck isn't made by, affiliated with or endorsed by Corsair or Elgato. Corsair, Nightsword and iCUE are trademarks of Corsair; Stream Deck is a trademark of Elgato.
