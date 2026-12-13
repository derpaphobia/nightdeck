# Changelog

What changed in each version of Nightdeck, newest first. Each version's section becomes the text of its GitHub release.

## 0.2.14

0.2.9 to 0.2.13 were published without notes; what changed in them is here too.

- **Fixed:** in a game, the deck could open squeezed into a small box with its labels cut off. It now sizes itself for the monitor's current scaling every time it opens, and if it still comes out too narrow it shrinks evenly instead of squeezing.
- **Quiet in games:** Nightdeck no longer asks the mouse anything while you play. The DPI stage and battery are only read while Nightdeck's window or the deck is open (and the DPI stage once before a profile switch).
- **Safer polling changes:** after a polling change Nightdeck waits until the mouse is back and answering, then sends nothing for 30 seconds, and reads the rate back if the receiver drops off before it answers. A save sent too early could make the mouse reset itself to factory settings.
- **Factory reset warning:** if the mouse comes back reset, Nightdeck says so (with a notification) and offers to restore a backup, without writing anything to it.
- **Better log:** when the mouse drops out or a save fails, the log gets the last 60 commands with their answers.

## 0.2.8

0.2.7 was built but never published; everything from it is here.

- **Deck overlay:** restyled to match the app: a chamfered panel, keys as keycaps in a recessed groove, and keys 1–9 numbered. The Deck tab's keys look the same. Many pages wrap onto extra rows, and the overlay grows to fit them instead of shrinking the keys.
- **Fixed:** the deck's keyboard keys (1–9, arrows, Enter, Tab, Esc) did nothing on Windows, because the deck never takes focus from the game. While it's open, Nightdeck now takes those keys and gives them back the moment it closes.
- **Sleep:** Performance → "Sleep when not used" sets whether and after how many minutes the mouse sleeps (Web Hub's Sleep Time; 15 minutes from the factory).
- **Power saving** (Lighting): turns the lights off and makes the mouse sleep sooner, with its own time (1 minute from the factory). This is Web Hub's Power saving mode; in 0.2.7 it was wrongly called "lights off on battery".
- **Lights off while moving** (Lighting): Web Hub's Motion sense power saving.
- **Faster button saves:** changing a button no longer reads the mouse's button files again, so the lights flash white for less time.
- **Key combinations:** any number of buttons can now have a Ctrl, Shift or Alt combination, on the mouse itself, the Stream Deck button included (so combinations can be held there too).
- **Lighting:** speed (slow, medium, fast) for every moving effect, random or two alternating colours for colour shift and colour pulse, and the direction for Horizon.
- **Asleep or switched off:** Nightdeck notices when the mouse sleeps, shows it, stops asking the mouse things in the meantime, and sends anything you changed as soon as it wakes. A polling change waits for it too.

## 0.2.6

- **Firmware:** Settings shows the mouse's firmware version. If it's a version Nightdeck hasn't been tested with, a notice says so, and Nightdeck backs up the mouse's settings again when the firmware changes.
- **Fixed:** buttons bound to DPI up and DPI down did the opposite. They're corrected the next time Nightdeck sends the profile to the mouse.
- When the update check can't reach GitHub, the message says so plainly.
- The Lighting view's "Off on battery" switch is hidden for now: it was never sent to the mouse. It comes back once it works.
- The README is rewritten for people installing Nightdeck, and the project has a changelog.

## 0.2.5

- **Mouse backup:** the first time Nightdeck connects to a mouse, before it changes anything, it saves a copy of all the settings stored on the mouse. Settings → Mouse backup can make another copy or put the mouse back the way a copy has it; a restore backs up the current state first, so it can be undone.
- **Auto-update:** Nightdeck checks for a new version when it starts and offers to install it. Settings → Version can check by hand.
- **Licence:** Nightdeck is free software under the GPL-3.0 (or later).
- The log records how long each save keeps the mouse busy.

## 0.2.4

- **Shorter white flash when saving:** the mouse's lights turn white while settings are written. Nightdeck now remembers what it read from the mouse and only sends what changed, so the mouse is busy for about 0.2 s instead of a second or more. The lights still stay white for about a second afterwards wirelessly; Corsair Web Hub does the same, so that part is the mouse.
- **Å, Ä and Ö** can be bound to mouse buttons (at their places on a Nordic keyboard), and are held for as long as the button is.

## 0.2.3

- **Wired mode:** with the USB-C cable plugged in, settings and the polling rate go to the mouse over the cable. The cable keeps its own polling rate, and changing it only pauses the mouse for a moment.
- **Fixed:** in 0.2.1 and 0.2.2, settings sent over the cable were cut off partway (the cable uses bigger reports than the receiver). Repair a mouse affected by this with a backup, or by saving the settings again over the receiver.

## 0.2.2

- Switching between the cable and the receiver is picked up within a second, also while Nightdeck is in the tray.
- The Stream Deck button works on the cable too (in most games; not while League of Legends is in front).
- Nightdeck stopped sending settings over the cable until that was fixed in 0.2.3.

## 0.2.1

- **Fixed:** the mouse could stop working in the middle of a game that has its own polling rate, until Nightdeck was closed ([#1](https://github.com/derpaphobia/nightdeck/issues/1)). A failed check no longer resets the receiver, a failed change is retried after 30 seconds, 2 and 10 minutes and then left alone, and there's never more than one reset per 30 seconds.
- Nightdeck shows a notification when it changes the polling rate by itself, and keeps a log, `nightdeck.log` next to `nightdeck.json`.
- **Stream Deck button:** it can now have the same bindings as the other buttons, including sniper and DPI, and a single key is held for as long as you hold the button.
- First support for the USB-C cable: Nightdeck finds the mouse on it.

## 0.2.0

- **New look:** a darker design around a drawing of the real mouse, with a readout of DPI, polling rate and battery, and a profile switcher with search and groups.
- **Per-app profiles** follow the games that are running instead of the window in front, so alt-tabbing out keeps the game's profile.
- Keyboard focus is visible everywhere, and errors are easier to read.
