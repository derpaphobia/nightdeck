# Nightsword v2 protocol notes

Decoded from Corsair Web Hub USB captures on 2026-11-20 and 2026-11-22 (capture 16: remaps and polling). Everything here was seen in the captures unless it's marked **unverified**.

## Devices and interfaces

| | VID:PID | Notes |
|---|---|---|
| SLIPSTREAM v2 receiver | `1b1c:2b1b` | What the PC sees in wireless mode |
| Nightsword v2 (wireless, behind receiver) | `1b1c:2b1c` | Reported by property `0x12` on target 1 |
| Nightsword v2 on its USB-C cable | `1b1c:2b1c` | Its own USB device, same interface layout as the receiver (probe, 2026-11-30) |

Receiver interfaces:

| Interface | Usage page / usage | Endpoints | Used for |
|---|---|---|---|
| 0 | `0x0001` / mouse | `0x81` IN | Movement and the five standard buttons (byte 0: 01 left, 02 right, 04 middle, 08 back, 10 forward) |
| 1 | `0xFF42` / `0x01` | `0x82` IN, `0x01` OUT | Commands and replies, 64-byte reports, no report ID |
| 2 | `0xFF42` / `0x02` | `0x83` IN | Events (property changes, Stream Deck button) |
| 3 | keyboard, report IDs 1–3 | `0x84` IN | Keystrokes the mouse sends for remapped buttons |

### Wired (USB-C cable)

Read-only probe on 2026-11-30 (no capture yet), mouse on the cable with the receiver also plugged in:

- Interface 1 is `0xFF42` / `0x01` (commands), interface 2 is `0xFF42` / `0x02` (events), same as the receiver.
- The mouse answers as **target `00`** with the usual handshake (`00 01 00 1b 01 [nonce]`, session id in byte 9). Target `01` is refused with status `06`.
- Target 0 then has the mouse's properties: `11` = `1b1c`, `12` = `2b1c`, `03` mode = 1 (onboard), `0f` battery = 1000 (100 %), `10` battery state = **3** (on the cable, full), `4f` DPI stage, `6e` active onboard profile.
- `01` on target 0 is **the cable's own polling rate**, separate from the receiver's (it read 1000 Hz while the receiver was at 8000). Web Hub offers 125–8000 Hz on the cable, the same values 1–7 as on the receiver. Capture 18 (1000 → 2000 → 8000 → 1000): host mode `01 03 00 02` twice, then `01 01 00 [value]`, answered OK. About 0.7 s later the mouse resets its USB connection: open reads are cancelled, Windows reads the descriptors and sets the configuration again, and it's back at the same address within a second. Movement only dipped. The session is gone afterwards (Web Hub's next command got status `03` and it handshook again).
- Files are the same as wirelessly: reads return status `03` unless the mouse is in host mode (`01 03 00 02`); in host mode `6eee` read `60 6d 00 00 69 6d 00 00`. Web Hub puts target 0 in host mode before its handshake and around each file change, and opens files with a handle byte (`0d 00|01|02 lo hi`); Nightdeck uses handle 0 throughout.
- Nightdeck's `Link::wired` sends both the receiver's and the mouse's commands to target 0, and doesn't put target 0 in host mode at the handshake (only around file changes).
- **Reports on the cable are 512 bytes, not 64** (capture 17, firmware 8.4.46). Same packet layout, just longer: a read reply carries up to 507 bytes of a file, and a write sends the whole file in one `06 00 [length u32] [data]` report (up to 503 bytes), with no `07` (write more). Web Hub's DPI change was: open `6d62`, write all 88 bytes, close, then the same for header `6d60` with a new time.
- Before this was known (2026-11-30), Nightdeck sent 64-byte reports, which Windows pads to 512 with zeros. A write's first report then held the whole file, zeros from byte 55 on, so the mouse stored it cut off and refused the `07` that followed (status `03`). That cut off header `6d60` (the end of its name) and DPI file `6d62` (stage 2–5 and sniper colours, key `49`); both were repaired over the receiver the same day from capture 16's bytes. Reads looked like files ending at byte 59 for the same reason.
- The firmware went from 8.1.33 to 8.4.46 the same day (Web Hub required it). Everything above about the cable was seen on both, apart from capture 17 itself.
- **Events over the cable only come in host mode.** In onboard mode interface 2 stays silent. In host mode it sends `00 00 00 01 0f …` / `00 00 00 01 10 …` (battery) and `00 00 00 02 [b4] [b5]` for every button, like the receiver's report but with `00` first: byte 4 `01` left, `02` right, `04` wheel, `20` and `40` the side buttons; byte 5 `01` / `02` the DPI buttons, `04` the Stream Deck button.
- **In host mode the mouse's lights go white** (seen over the cable, 2026-11-30: a one-second read in host mode flashed them white). Web Hub keeps each host-mode stretch to one file (capture 08 switches host mode on and off around every file). Nightdeck remembers the files it has read and only enters host mode to write what changed: a colour change is host mode, the effect file, the header, onboard mode. It asks prop `6e` outside host mode before each change (the receiver answers too, in about 15 ms) and reads everything again if the active onboard profile changed. Measured wirelessly (0.2.4 log): a colour change is 9 commands and about 0.2 s of host mode. The lights still stay white for about a second, and they do the same with Web Hub, so the rest is the mouse restarting its lighting. Avoiding it would need a live-colour command that doesn't save (not decoded; iCUE might use one).
- In host mode the mouse still moves and clicks, but **the DPI buttons stop changing the stage** (prop `4f` stayed put through several presses): they're only reported. So Nightdeck doesn't keep the mouse in host mode on the cable. It listens for the **F24** the Stream Deck button types instead, which doesn't reach Nightdeck while League is in front.

## Packet format

Host → device (interface 1, 64 bytes, zero padded):

```
[target] 01 [session] [cmd] [args…]
```

- `target`: `00` = receiver, `01` = the mouse (forwarded over radio)
- `session`: `00` for the handshake, then the id the handshake reply gave. The receiver and the mouse each have their own session (Web Hub saw ids 01, 02, 03)

Device → host:

```
[target] 00 01 [cmd] [status] [data…]
```

`status` `00` is OK. `05` is an error (e.g. "property not supported"). `03` means "no valid session": handshake that target again and repeat the command (Web Hub does exactly this, capture 16). This was the "refused command 0x01 (status 0x03)" error in 0.1.1.

## Commands

| cmd | Args | Meaning |
|---|---|---|
| `1b` | `01` + 4 random bytes | Session handshake, per target. The reply echoes the bytes and adds the session id (reply byte 9) |
| `01` | `prop 00 value(LE)` | Set property |
| `02` | `prop` | Get property → `status value(LE)` |
| `0d` | `handle res_lo res_hi` | Open file (resource id). **Outside host mode (prop `03` = 1) the open succeeds but every file reports size 0**, so read only in host mode (seen on the owner's mouse, 2026-11-22) |
| `09` | `handle` | File size → size is at reply byte 7 |
| `08` | `handle` | Read next chunk (59 bytes from reply byte 5) |
| `06` | `handle len(u32 LE) data…` | Write first chunk (55 data bytes) |
| `07` | `handle data…` | Write next chunk (59 data bytes) |
| `05` | `01 handle` | Close file |
| `0c` | `res_lo res_hi` | Delete file (seen when restoring a button) |
| `12` | | Keep-alive, every ~10 s |

## Properties (target 1 unless noted)

| Prop | Values |
|---|---|
| `03` (target 0) | Receiver control mode. Web Hub sets it to 2 before the receiver handshake and again right after, and before a polling change. Nightdeck sets it back to 1 on quit |
| `03` | Control mode: `1` = mouse runs on its own (onboard), `2` = host is changing things. Web Hub sets 2 before a change and 1 after |
| `02` | Brightness, 0–1000 |
| `06` | Lift-off distance: 2 = Low, 4 = High (capture 07). Medium is **assumed** to be 3 |
| `07` | Angle snapping, 0/1 |
| `0f` | Battery, per mille (730 = 73.0 %). Also pushed as an event |
| `10` | Battery state (2 seen while running on battery) |
| `11` / `12` | VID / PID |
| `06` | Lift-off: `02` low, `03` medium, `04` high (capture 23) |
| `0b` | **Power saving mode** (Web Hub, Device Settings): lights off, and the mouse sleeps after `37` instead of `0e`. 0 off, 1 on (captures 22, 25) |
| `0d` | **Sleep Time** on/off (capture 24) |
| `0e` | Sleep Time in ms: 900000 = 15 min (factory), 300000 = 5 min. Web Hub writes `0d` then `0e` (capture 24) |
| `37` | Sleep time in ms **while power saving mode is on**: 60000 = 1 min, which Web Hub shows when power saving is turned on (captures 22, 25). Why the mouse slept after a minute in capture 20 |
| `d7` | **Motion sense power saving**: lights off while the mouse moves, 0/1 (capture 25) |
| `13` | Firmware version `00 [major] [minor] [patch]`. Capture 01: mouse `00 08 01 21` = 8.1.33, receiver (target 0) `00 08 01 23` = 8.1.35. The mouse was updated to 8.4.46 on 2026-11-30. **On the cable** the reply has no leading `00`: `08 04 2e 00` (2026-12-05) |
| `4f` | Current DPI stage (0-based) |
| `01` (target 0) | Polling rate: 1 = 125, 2 = 250, 3 = 500, 4 = 1000, 5 = 2000, 6 = 4000, 7 = 8000 Hz (1, 3, 4, 5 seen in capture 16). Web Hub sets mouse host mode, receiver host mode, then this. The receiver answers OK, drops off USB and comes back ~5 s later with both sessions gone. Sometimes it drops off before its answer is read ("The device is not connected", 2026-12-01, 1000 → 8000 Hz) and the rate has still changed, so Nightdeck reads it back instead of trusting the answer. Capture 06 missed the command because it was filtered by device address |
| `6e` | Active onboard profile, 0-based index into file `6eee` (read 0 on 2026-11-20, 1 on 2026-11-22). **Very likely**; not seen changing in a capture |
| `36` (target 0) | Link state, pushed as an event (2 = mouse connected) |

## Files

File ids are **not fixed**: they hang off the active onboard profile. Resolve them every time (`src-tauri/src/device/corsair/files.rs`, `ProfileTree`): prop `6e` → index into `6eee` → that profile's header → its files.

| Resource | Contents |
|---|---|
| `6eee` | Onboard profile list. One entry per profile: `[header id u16] [count u16]` then `count` file ids. Seen: `60 6d 00 00 69 6d 00 00` (profiles `6d60`, `6d69`). With a key combination (Ctrl+B) on a button of profile `6d69` it became `60 6d 00 00 69 6d 01 00 6a 6d`, and went back on the next remap. With two (capture 19: Ctrl+A on the front side button, Ctrl+B on the back, profile `6d60`): `60 6d 02 00 73 6d 74 6d 69 6d 00 00`. So the list holds **every** key-combination action file of the profile. Web Hub's "Reset to default" deletes them (`0c`) and writes the list back with count 0 |
| Header (`6d60`, `6d69`) | `1e f1 [u32 unix time] [buttons file] [DPI file] 00 00 [lighting index] [flags file] …zeros… [name length u16 at byte 30] [name]`. Web Hub rewrites the time after every change |
| DPI file (`6d62`, `6d72`) | DPI and stage colours, see below |
| Lighting index (`6d63`, `6d6f`) | `69 6c [count u16]`, then per entry `08 00 [effect file id]`. Profile 0: `69 6c 01 00 08 00 6e 6d`. Profile `6d69` (made by Web Hub) had `69 6c 00 00`, no effect file at all; Nightdeck then creates one with a new id and writes the index in profile 0's shape |
| Lighting effect (`6d6e`, …) | See below |
| Buttons file (`6d61`, `6d70`) | `3d ac 00 00`, then 8-byte entries `[button] 01 00 00 [action file u16] [flag] 00`. Flag meaning unknown; Web Hub writes `41` for a single key, `61` for mouse buttons, key combinations and custom DPI actions, `01` for the factory DPI/profile actions |
| Flags file (`6d64`, `6d71`) | `af 0b`, then one byte per button id 0–10: `01` = native function, `00` = has an entry in the buttons file |
| Action files (`6d65`–`6d68`, `6d6a`–`6d6d`, new ones like `6d73`) | See "Button actions" |

Profile `6d60` uses `6d61`/`6d62`/`6d63`/`6d64` and actions `6d65`–`6d68`; profile `6d69` uses `6d70`/`6d72`/`6d6f`/`6d71` and actions `6d6a`–`6d6d`. A new action file gets the lowest id nothing in either tree uses (Web Hub picked `6d73`, then `6d74`).

### `6d62`: DPI

`3d d4 0e 00`, then 6-byte entries `[key u16 LE][value u32 LE]`:

| Key | Value |
|---|---|
| `1f` | Enabled stages bitmask (bit 0 = stage 1) plus a high flag `0x80000000` |
| `18`–`1c` | Stage 1–5 DPI |
| `1d` | Sniper DPI |
| `2f`–`33` | Stage 1–5 indicator colour, bytes `B G R 00` |
| `34` | Sniper colour |
| `49` | Unknown colour (white by default), kept as is |

### `6d6e`: lighting effect

`[effect u16 LE] [colour mode] [speed] [direction] 00 [colour count] [count × ff B G R] 03 00 01 02` (the last four bytes are the three LED zones). Decoded from capture 21 (2026-11-30):

- **Colour mode:** `02` = Random, `01` = Alternating (the colours follow), `01` with one colour for Static. Watercolor uses `03` with its overlay colour; its Random/Alternating wasn't recorded.
- **Speed:** `03` slow, `04` medium, `05` fast.
- **Direction** (Horizon): `02` up, `04` right (Web Hub's default), `05` left (capture 21; Web Hub showed Right when Horizon was chosen, then left, right, up). Down wasn't recorded (the capture ended): `03`, confirmed on the mouse with Nightdeck on 2026-12-01.
- **Colours:** Web Hub's colour 2 comes first, colour 1 second (capture 22: colour 1 set to red changed the second entry).

Example, Color pulse, Alternating, fast: `4f ad 01 05 00 00 02 ff ff 4b 3c ff 00 26 ff 03 00 01 02`.

| Effect | Bytes |
|---|---|
| Static | `7e 20 01 00 00 00 01 ff B G R 03 00 01 02` |
| Rainbow | `02 a4 02 03 00 00 00 03 00 01 02` |
| Colour shift | `fa a5 02 03 00 00 00 03 00 01 02` |
| Colour pulse | `4f ad 02 03 00 00 00 03 00 01 02` |
| Watercolor | `22 00 03 03 00 00 01 ff B G R 03 00 01 02` |
| Horizon | `65 00 02 04 04 00 00 03 00 01 02` |

Web Hub sometimes also writes a second effect file and lists both in the lighting index (`69 6c 02 00 08 00 73 6d 08 00 6e 6d`, capture 21 at 30 s), with zones `03 02 00 01`; probably a per-zone effect. Nightdeck only uses one.

## Mouse asleep or switched off

The receiver says when the mouse comes and goes, as an event on interface 2: `00 00 00 01 36 00 [state]`, prop `36` on the receiver: `00` = the mouse is asleep or off, `02` = it's there (capture 20: asleep after a minute untouched, awake when moved, then switched off and on). The mouse doesn't answer commands while it's away; the receiver still does.

After a receiver reset (polling change) the receiver is back on USB about 2 s later, but the mouse takes longer to find it. On 2026-12-01 a save went out in that gap: 6 reads, then no answer, and the mouse stayed away from the receiver until it was plugged in by cable. It came back **reset to factory settings**: `6eee` read as empty (in host mode), one profile `6d60` named "Default Profile 1" with a zero timestamp, a rainbow lighting file at `6d69`, and the Stream Deck button on Ctrl+Alt+F12 again. The reset also **cleared the pairing**: the mouse had to be paired with the receiver again before it worked wirelessly. It happened again the same day (ARAM start) even though Nightdeck first waited for prop `36` and a read to be answered: the mouse answered in the same second the receiver came back, then dropped 6 reads into the save. Training grounds the same day worked, with the mouse answering 2 s later. So an answer isn't proof it has settled. Nightdeck now saves nothing (and stops reading the DPI stage) for 30 s after a polling change, then sends the profile; it also treats an empty `6eee` as "reset, restore a backup" without writing anything.

A third reset came on 2026-12-05 mid-game, **with no save near it**: the last write was 27 min earlier (after the 30 s hold). Nightdeck was only reading (receiver `36` and mouse `4f` about once a second, battery `0f`/`10` every 30 s). Battery read 93% (`0f` = 930), then `10` got no answer 13 ms later. The mouse came back for 5 s with `6e` = 0 and the DPI stage changed from 1 to 2, then left the receiver for good. On the cable `6eee` was empty. So the resets don't need a write in progress. Unlike 2026-12-01, the pairing survived this time. All three came after the firmware update to 8.4.46. A reset also puts the Stream Deck button back on Ctrl+Alt+F12, which locks the keyboard and edge scrolling in League until pressed again. Since then Nightdeck reads the DPI stage and battery only while its window has focus or the deck is open (and the stage once before a profile switch), so during a game it sends the mouse nothing, and it warns (notification and a restore button) when it finds the profile list empty. If the mouse resets again while Nightdeck is silent, the firmware is to blame.

## Buttons

Button ids: `05` = front side button (captures 11/12), `07` = profile, `08` = DPI up, `09` = DPI down, `0a` = Stream Deck button. `00` = left, `01` = right, `02` = wheel click, `03` = wheel tilt left, `04` = wheel tilt right, `06` = back side button (`01`–`04` and `06` confirmed on the mouse 2026-11-24 by binding each to a letter).

### Button actions

Action file: `6e 07 [type] [sub] 00 00 00 00 [data]` (capture 16, profile button set to each in turn).

| Type sub | Data | Meaning |
|---|---|---|
| `02 00` | `01`–`05` | Mouse button: left, right, middle, back, forward |
| `01 00` | `[count] [HID usages…]` | Keys, modifiers first as `e0`–`e7`. B = `01 05`, Ctrl+B = `02 e0 05`, Ctrl+Alt+F12 = `03 e0 e2 45` |
| `04 00` | `01` / `02` / `06` / `03` | DPI up / down / cycle / sniper. Up and down were checked on the mouse (2026-11-30): `01` raises the stage, `02` lowers it (the reverse of Web Hub's list order) |
| `04 01` | `08` | Factory profile button: switch onboard profile |
| `04 01` | `01` / `02` | Factory DPI buttons (ids 8 / 9) |

Web Hub has no "off" action.

### Writing a remap

Inside mouse host mode, Web Hub writes: the action file, `6eee`, the flags file, the buttons file, then the header with a new time. Restoring a native button also deletes its action file (`0c lo hi`); in capture 11 the delete was answered by a fresh mouse handshake and repeated. Nightdeck writes only the files that changed and deletes last.

### Nightdeck actions

Buttons bound to a Nightdeck action (next profile, open deck, deck actions) are written to type F13–F21 (HID `68`–`70`), one key per button: right F13, middle F14, tilt left F15, tilt right F16, side front F17, side back F18, profile F19, DPI up F20, DPI down F21. Nightdeck registers those keys as global shortcuts. A button set to Off types F22 (`71`): Web Hub has no off action, and nothing listens for F22. Keys typed by the mouse don't reach Nightdeck while League is in front (seen 2026-11-24), so Nightdeck actions on buttons don't work there.

The Stream Deck button does two things when pressed:

1. Sends `01 00 00 02 00 04` on interface 2 (and `01 00 00 02 00 00` on release). The report carries every button's state as bits: left click is `01` in byte 4, the profile button `80` in byte 4, the Stream Deck button `04` in byte 5. Any button letting go sends the all-clear report, so Nightdeck opens the deck only when the Stream Deck bit goes from set to clear.
2. Types **Ctrl + Alt + F12** on the keyboard interface (its onboard action, file `6d68`/`6d6d`, entry flag `61`). That's what Elgato's software listens for. In games it toggles things (in League it locked the keyboard and edge scrolling until pressed again), so Nightdeck rewrites it to type plain **F24** (`01 73`, flag `41`), which nothing listens for. Whether the event in step 1 survives that is to be confirmed on the mouse.

Since 0.2.1 the Stream Deck button (id 10) is written like any other button when its binding can live on the mouse: a single key, a mouse button, DPI up/down/cycle, sniper or off. The mouse then holds the key (or the sniper DPI) for as long as the button is held. Nightdeck's own actions, key combinations with Ctrl, Shift or Alt (the profile's one combination slot goes to the other buttons) and keys the mouse can't type keep F24, and Nightdeck runs them from the event in step 1 when the button is let go.
