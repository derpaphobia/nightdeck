# Nightsword v2 protocol notes

Decoded from Corsair Web Hub USB captures on 2026-11-20 (receiver firmware as shipped). Everything here was seen in the captures unless it's marked **unverified**.

## Devices and interfaces

| | VID:PID | Notes |
|---|---|---|
| SLIPSTREAM v2 receiver | `1b1c:2b1b` | What the PC sees in wireless mode |
| Nightsword v2 (wireless, behind receiver) | `1b1c:2b1c` | Reported by property `0x12` on target 1 |

Receiver interfaces:

| Interface | Usage page / usage | Endpoints | Used for |
|---|---|---|---|
| 0 | `0x0001` / mouse | `0x81` IN | Movement and the five standard buttons (byte 0: 01 left, 02 right, 04 middle, 08 back, 10 forward) |
| 1 | `0xFF42` / `0x01` | `0x82` IN, `0x01` OUT | Commands and replies, 64-byte reports, no report ID |
| 2 | `0xFF42` / `0x02` | `0x83` IN | Events (property changes, Stream Deck button) |
| 3 | keyboard, report IDs 1–3 | `0x84` IN | Keystrokes the mouse sends for remapped buttons |

## Packet format

Host → device (interface 1, 64 bytes, zero padded):

```
[target] 01 [session] [cmd] [args…]
```

- `target`: `00` = receiver, `01` = the mouse (forwarded over radio)
- `session`: `00` only for the very first handshake, `01` afterwards

Device → host:

```
[target] 00 01 [cmd] [status] [data…]
```

`status` `00` is OK. `05` is an error (e.g. "property not supported").

## Commands

| cmd | Args | Meaning |
|---|---|---|
| `1b` | `01` + 4 random bytes | Session handshake (echoed back with a trailing `01`) |
| `01` | `prop 00 value(LE)` | Set property |
| `02` | `prop` | Get property → `status value(LE)` |
| `0d` | `handle res_lo res_hi` | Open file (resource id) |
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
| `03` (target 0) | Receiver control mode. Web Hub sets it to 2 before the session handshake and again right after, and leaves it there. Without it the mouse answers settings with status `03` |
| `03` | Control mode: `1` = mouse runs on its own (onboard), `2` = host is changing things. Web Hub sets 2 before a change and 1 after |
| `02` | Brightness, 0–1000 |
| `06` | Lift-off distance: 2 = Low, 4 = High (capture 07). Medium is **assumed** to be 3 |
| `07` | Angle snapping, 0/1 |
| `0f` | Battery, per mille (730 = 73.0 %). Also pushed as an event |
| `10` | Battery state (2 seen while running on battery) |
| `11` / `12` | VID / PID |
| `4f` | Current DPI stage (0-based) |
| `01` (target 0) | Polling rate. Reads 4 at 1000 Hz. **Set command not captured yet** (capture 06 only had events) |
| `36` (target 0) | Link state, pushed as an event (2 = mouse connected) |

## Files

| Resource | Contents |
|---|---|
| `6d60` | Profile header: `1e f1`, u32 unix time of last change, list of resource ids, name length, name ("NIGHTSWORD v2 WRL Default Profile 1"). Web Hub rewrites the timestamp after every change |
| `6d62` | DPI and stage colours, see below |
| `6d63` | Lighting index: `69 6c 01 00 08 00 6e 6d` (points to `6d6e`) |
| `6d6e` | Lighting effect, see below |
| `6d61` | Button map: `3d ac 00 00`, then 8-byte entries `[button] 01 00 00 [action res u16] [flags] 00` |
| `6d64`, `6eee`, `6d65`–`6d68`, `6d73`, `6d74` | Button actions. **Not implemented yet** |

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

`[effect u16 LE] …params… [colours] 03 00 01 02` (the last four bytes are the three LED zones).

| Effect | Bytes |
|---|---|
| Static | `7e 20 01 00 00 00 01 ff B G R 03 00 01 02` |
| Rainbow | `02 a4 02 03 00 00 00 03 00 01 02` |
| Colour shift | `fa a5 02 03 00 00 00 03 00 01 02` |
| Colour pulse | `4f ad 02 03 00 00 00 03 00 01 02` |
| Watercolor | `22 00 03 03 00 00 01 ff B G R 03 00 01 02` |
| Horizon | `65 00 02 04 04 00 00 03 00 01 02` |

Speed and direction are probably in the bytes after the effect id. **Unverified.**

## Buttons

Button ids in `6d61`: `05` = front side button (seen in remap captures), `07`, `08`, `09` = profile / DPI up / DPI down (DPI-type actions), `0a` = Stream Deck button.

The Stream Deck button does two things when pressed:

1. Sends `01 00 00 02 00 04` on interface 2 (and `01 00 00 02 00 00` on release). Nightdeck uses this to open the deck.
2. Types **Ctrl + Alt + F12** on the keyboard interface (its onboard action, file `6d68`). That's what Elgato's software listens for.
