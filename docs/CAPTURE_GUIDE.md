# Capturing the Nightsword v2 protocol

Corsair doesn't publish how Corsair Web Hub talks to the mouse, so we record it. Web Hub runs in Chrome or Edge and talks to the mouse over WebHID. You change one setting in Web Hub while Wireshark records the USB traffic, and I read the bytes and turn them into commands for Nightdeck.

Allow about 45 minutes. You only have to do this once.

## Before you start

- **Your keyboard is recorded too.** USBPcap records every device on the same USB controller. Don't type passwords while a capture is running, and when you save, export only the mouse's packets (step 6 below explains how).
- **Don't update firmware during a capture.** If Web Hub offers a firmware update, install it first, before any captures. Write down the firmware version Web Hub shows.
- Keep the Elgato Stream Deck app installed. We need it for the Stream Deck button captures.

## Windows setup

1. Install [Wireshark](https://www.wireshark.org/download.html). In the installer, tick **Install USBPcap** and reboot when it asks.
2. Open Wireshark as administrator. You'll see one or more interfaces named `USBPcap1`, `USBPcap2` and so on, one per USB controller.
3. Find the mouse's controller. Unplug the dongle, start a capture on `USBPcap1`, plug the dongle back in, and stop. If you see a burst of `GET DESCRIPTOR` packets, that's the right interface. If not, try the next one.
4. Find the device address. Click a `GET DESCRIPTOR Response DEVICE` packet. In the detail pane, check that `idVendor` is `Corsair (0x1b1c)` and note the `idProduct`. The **Source** column shows something like `1.7.0`, and the middle number (`7`) is the device address.
5. Filter to just the mouse. Type this into the display filter bar, using your address:

   ```
   usb.device_address == 7
   ```

6. Save only the mouse. Use **File → Export Specified Packets → All packets: Displayed**, as `.pcapng`.

> The dongle and the USB-C cable show up as different devices with different product IDs. Repeat step 4 for the cable when you get to the wired captures.

## Linux setup (optional)

Web Hub runs in Chrome on Linux too, so you can do every capture there. Chrome needs access to the device first: install `packaging/70-nightdeck.rules` (see the README).

```bash
sudo modprobe usbmon
lsusb -d 1b1c:                 # note the Bus number, e.g. Bus 003
sudo wireshark                 # capture on usbmon3 (matching the bus)
lsusb -v -d 1b1c: > lsusb.txt  # full descriptors, worth sending too
```


## The captures

> **The receiver reconnects when the polling rate changes.** That's normal: it re-registers with Windows at the new speed, and may get a new device address each time. For capture 06, check the address after each reconnect and include them all in the filter, e.g. `usb.device_address in {7 8 9}`.

Make **one file per row**. Before you start, wait 3 seconds with nothing happening. Then do the action, and wait 3 more seconds before you stop. Use the file names below so I know what's in each one.

Use exact, easy-to-spot values (like 800 → 1600 → 3200) so the numbers are easy to find in the bytes.

| File | What to do in Web Hub |
|---|---|
| `01-connect.pcapng` | Close every Web Hub tab. Start the capture, open Web Hub, connect the mouse in the browser's device prompt, wait until its settings show up, wait 10 s, stop. |
| `02-dpi-stage1.pcapng` | Set DPI stage 1 to 800, wait, 1600, wait, 3200. |
| `03-dpi-stage2.pcapng` | Set DPI stage 2 to 1000, then 2000. |
| `04-dpi-stage-color.pcapng` | Change the stage 1 indicator colour to pure red (#FF0000), then pure green (#00FF00). |
| `05-dpi-stage-count.pcapng` | Disable one DPI stage, then enable it again. |
| `06-polling.pcapng` | Polling rate 125 → 500 → 1000 → 2000 → 4000 → 8000 Hz, with 3 s between each. |
| `07-lift-off.pcapng` | Change the lift-off distance from low to high. Toggle angle snapping on and off. |
| `08-light-static.pcapng` | Static colour, all zones: pure red, then pure green, then pure blue. |
| `09-light-brightness.pcapng` | Brightness 100 % → 50 % → 0 % → 100 %. |
| `10-light-effects.pcapng` | Switch the hardware effect: static → rainbow → colour shift → breathing. Write down the order you used. |
| `11-remap-key.pcapng` | Remap the front side button to the keyboard key **A**, then restore it to default. |
| `12-remap-mouse.pcapng` | Remap the same button to **Middle click**, then to **DPI up**, then restore it. |
| `13-save-only.pcapng` | Press Save once without changing anything. Skip this if Save is greyed out. Web Hub always stores to the mouse, so the other captures already include the save. |
| `14-sd-button-elgato.pcapng` | With the Stream Deck app running: press the Stream Deck button 3 times, slowly. |
| `15-sd-button-noapps.pcapng` | Close Web Hub and quit the Stream Deck app. Press the Stream Deck button 3 times, then each other button once, in the order: left, right, middle, tilt L, tilt R, DPI, each side button front to back. Write down the order. |
| `16-battery-idle.pcapng` | Web Hub open, don't touch anything for 60 s. Note the battery % Web Hub shows. |
| `17-wired-dpi.pcapng` | Plug in the USB-C cable and repeat capture 02 over the cable. |
| `18-wired-polling.pcapng` | On the cable: polling 1000 → 2000 → 8000 → 1000 Hz, 5 s between each. |
| `19-two-combos.pcapng` | Put two buttons on Ctrl+ key combinations, then restore both. |
| `20-sleep-wake.pcapng` | Leave the mouse until it sleeps (or turn it off), then wake it. |

The Stream Deck captures (14 and 15) matter most. They tell us whether the button sends a normal key, which is easy to use, or a Corsair-specific report that only their software reads. Nightdeck can listen for that report.

## Use Nightdeck's Lab tab as well

Open Nightdeck → **Lab** with the mouse connected:

1. Click **Scan** and export the device list. It includes every Corsair interface with its usage page and product ID.
2. Click **Listen** on the vendor interface (usage page `0xFF42` or similar), press the Stream Deck button, and export the log.

On Windows, Lab can only see vendor-defined interfaces, because Windows locks the plain mouse interface. That's fine, since those are the ones we need.

## What to send me

Zip it all up:

- the `.pcapng` files
- `notes.txt` containing: firmware version, dongle and cable product IDs, the button order you used in capture 15, and the battery % from capture 16
- the Lab exports
- `lsusb.txt`, if you did the Linux part
