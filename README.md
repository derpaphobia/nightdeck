# Nightdeck

Settings and a Stream Deck-style overlay for the Corsair Nightsword v2 Wireless SD, without Corsair Web Hub. Runs on Windows and Linux.

## What works now

- **Profiles:** create, rename, copy, delete and switch. Everything is saved to one JSON file.
- **Performance:** up to 5 DPI stages with indicator colours, sniper DPI, polling rate (125 Hz–8 kHz), lift-off distance and angle snapping.
- **Lighting:** solid, breathing, colour shift and rainbow effects, with brightness, speed and an option to turn lighting off on battery. The mouse picture previews the effect, and the app's accent colour follows it.
- **Buttons:** reassign every button except left click to a mouse button, a keyboard shortcut, DPI cycle, sniper, the deck, or any action.
- **Deck:** your own Stream Deck. A grid of up to 8×4 keys with multiple pages, drag to rearrange, and a test button for each key. It opens as an overlay on whichever monitor your cursor is on. Close it with Esc, arrow keys move around, Enter or 1–9 press a key.
- **Per-app profiles:** link games and programs to a profile in the Apps tab, and Nightdeck switches while one is running (alt-tabbing out keeps it). 20 seconds after the game closes it goes back to the profile you pick as "everything else". Choosing a profile by hand sticks until a linked program starts or closes. If two linked games run, the one started last wins. Linux games running through Wine or Proton are recognised by their `.exe` name.
- **Stream Deck button per profile:** the button follows the current profile, so it can open the deck in one game and run a shortcut or action in another.
- **Actions** (deck keys and buttons): keyboard shortcuts, media keys, open apps or websites, type text, run commands, OBS (scenes, recording, streaming, mute), switch profile, or several actions in a row.
- **Lab:** lists Corsair HID interfaces, shows raw reports live, can send reports for testing, and lets you pick a report as the deck trigger.
- **Tray:** closing the window keeps Nightdeck running in the tray.

## Talking to the mouse

The protocol was decoded from Corsair Web Hub captures. See [docs/PROTOCOL.md](docs/PROTOCOL.md) for the details.

**Sent to the mouse:** DPI stages (values, colours, on/off), sniper DPI, current stage, lift-off distance, angle snapping, lighting effect and colour, brightness. The battery level is read from the mouse.

**Read from the mouse:** the first time Nightdeck sees the mouse, it copies the mouse's current settings into the active profile, so nothing you set in Web Hub is overwritten.

**Stream Deck button:** works out of the box. Nightdeck listens for the button's own signal from the receiver, and the button then does whatever the current profile says.

**Not yet:**
- **Polling rate.** The set command wasn't in the capture. One more capture of 06 without an endpoint filter will fix it.
- **Onboard button remaps.** Partly decoded, but there's a checksum step that has to be understood first. Until then, remaps that run actions work in software while Nightdeck is running.
- **Effect speed** and **wired mode.**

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
- **Recently in front** (the Apps tab's list to link from) works on X11, KDE and Hyprland. Other Wayland desktops (such as GNOME) don't say which window is in front; add programs by name there.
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
  foreground.rs           which program is in front (recent apps to link)
  game_profile.rs         per-app profiles follow running programs
docs/CAPTURE_GUIDE.md     how to record the protocol
```

## Before you use it every day

Close Corsair Web Hub while Nightdeck is in charge of the mouse. Otherwise the two may overwrite each other's onboard settings. The Elgato Stream Deck app can stay installed, but it won't react to the Stream Deck button: Nightdeck makes the button type F24 instead of Ctrl+Alt+F12, which toggled things in games.

## Licence

Nightdeck is free software under the [GNU General Public License v3.0 or later](LICENSE): you may use, share and change it, and if you share a changed version, it has to stay under the GPL with its source available.

Nightdeck isn't made by, affiliated with or endorsed by Corsair or Elgato. Corsair, Nightsword and iCUE are trademarks of Corsair; Stream Deck is a trademark of Elgato.
