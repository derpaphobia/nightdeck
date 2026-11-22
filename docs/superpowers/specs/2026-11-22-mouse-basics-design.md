# Mouse basics: saving, polling rate, button remaps

Date: 2026-11-22. Status: approved direction, written up for planning.

## Why

Nightdeck should replace Corsair Web Hub for the owner's Nightsword v2. Today
three basics don't work on the real mouse:

1. Saving settings fails with "the mouse refused command 0x01 (status 0x03)".
2. Polling rate can't be changed.
3. Button bindings are saved in Nightdeck but never reach the mouse. The
   owner wants to bind **any** button to **anything**, including "switch to the
   next Nightdeck profile" on the profile button (which must also send that
   profile to the mouse).

Get these working first. New features and the visual redesign come after,
as separate projects.

## Goals

- Every setting Nightdeck already shows (DPI stages, sniper DPI, lighting,
  brightness, lift-off, angle snap, polling rate) is written to the mouse and
  survives a Nightdeck restart and a mouse power cycle.
- Every button except left click (and the Stream Deck button, see below) can be
  bound to: a mouse button, a key or key combination, DPI up / down / cycle /
  sniper, the factory default, or a Nightdeck action (next profile, switch to a
  given profile, open deck, any deck action).
- Nightdeck recovers by itself from lost sessions and from the receiver
  resetting after a polling change.

## Non-goals

- Visual redesign (next project).
- Effect speed/direction, wired mode, motion sync and other extra Web Hub
  settings.
- Managing the mouse's two onboard profiles as such. Nightdeck has its own
  profiles; the mouse's onboard slots are an implementation detail.
- A "Disabled" binding: Web Hub doesn't offer one and its encoding is unknown.
  Hide it in the UI; keep the type so old saved profiles still load (treat as
  Default when sending).

## Anti-goals (a failure even if it "works")

- Writing a file built from scratch where an existing one can be patched, or
  writing unchanged files (flash wear). CLAUDE.md rule.
- Overwriting a file that belongs to the other onboard profile, or reusing a
  resource id that's already in use.
- Leaving the mouse in host mode (prop `03` = 2) after Nightdeck is done.
- Sending a new kind of write to the mouse without a unit test that compares
  bytes with a Web Hub capture.

## What the captures show (new since PROTOCOL.md)

Source: `16-remap-types-polling.pcapng` (2026-11-22), plus 11, 12, 01. All
captures are in `C:\Users\krake\OneDrive\Dokument\Nightdeck\`. Steps in 16:
profile button set to Left, Right, Middle, Back, Forward, key B, Ctrl+B, DPI up,
DPI down, DPI cycle, Sniper, Restore default (in that order, ~5 s apart); then
polling 1000 → 500 → 125 → 2000 → 1000 Hz.

### Packet byte 2 is a session id, and there are two sessions

`[target] 01 [session] [cmd] …`. The receiver (target 0) and the mouse
(target 1) each have their own session. The handshake is `1b 01 <4 random
bytes>` sent with session byte `00`; the reply echoes the bytes and adds one
byte: the **session id to use from now on** (seen 01, 02, 03). Commands then
carry that id.

Status `03` in a reply means "no valid session". Web Hub's reaction (capture
16, frames 71787–71801 and 75745–75753): handshake that target, then repeat the
command. Nightdeck currently only handshakes the receiver and hard-codes
session 01 — the cause of the reported save failure.

### Polling rate

Set prop `01` on target 0: `00 01 [s] 01 01 00 [v]`, v = 1 125 Hz, 2 250,
3 500, 4 1000, 5 2000, 6 4000, 7 8000 (1, 3, 4, 5 seen; the others follow the
pattern and Web Hub lists exactly these seven rates). Web Hub's order: mouse
host mode, receiver host mode (`00 01 [s] 01 03 00 02`), then the set. The
receiver replies OK, then drops off USB and re-enumerates about 5 s later.
After that both sessions are gone (status 03) and must be re-opened. Polling
is stored by the receiver; it isn't part of a profile file.

### Two onboard profiles; file ids are not fixed

- File `6eee` lists the profiles: `60 6d 00 00 69 6d 00 00` → profiles `6d60`
  and `6d69` (u16 resource id + u16 per entry; see the `6eee` note below).
- Prop `0x6e` on the mouse is (very likely) the active profile index: it read 0
  on 2026-11-20 and 1 on 2026-11-22. Web Hub then opened `6d69`.
- A profile header (`6d60`, `6d69`) is `1e f1 [u32 time] [u16 buttons file]
  [u16 DPI file] [u16 0] [u16 lighting index] [u16 button-flags file] … [u16
  name length] [name]`. Profile `6d69` points to `6d70` / `6d72` / `6d6f` /
  `6d71`; profile `6d60` to `6d61` / `6d62` / `6d63` / `6d64`.
- The lighting index (`69 6c 01 00 08 00 6e 6d` for profile 0) points to the
  lighting effect file.

So every file id must be resolved from the active profile's header, never
hard-coded. Nightdeck today hard-codes profile 0's files, so on the owner's
mouse (now on profile 1) it edits the wrong profile.

### Button map, flags, actions

- Buttons file (`6d61` / `6d70`): `3d ac 00 00`, then 8-byte entries
  `[button id] 01 00 00 [action file u16] [flag] 00`.
- Button-flags file (`6d64` / `6d71`), 13 bytes: `af 0b`, then one byte per
  button id 0–10: `01` = the button's native function, `00` = it has an entry
  in the buttons file. Factory: ids 0–6 `01`, 7–10 `00`.
- Action file: `6e 07 [type] [sub] 00 00 00 00 [data]`.

| Binding | type sub | data | flag in buttons entry |
|---|---|---|---|
| Mouse left / right / middle / back / forward | `02 00` | `01`…`05` | `61` |
| One key, e.g. B | `01 00` | `01 05` (count, HID usage) | `41` |
| Key with modifiers, e.g. Ctrl+B | `01 00` | `02 e0 05` (modifiers as HID `e0`–`e7`) | `61` |
| DPI (custom) | `04 00` | `01`, `02`, `06` cycle, `03` sniper | `61` |
| Factory profile button | `04 01` | `08` (switches onboard profile) | `01` |
| Factory DPI buttons (ids 8, 9) | `04 01` | `01`, `02` | `01` |
| Factory Stream Deck button | `01 00` | `03 e0 e2 45` (Ctrl+Alt+F12) | `61` |

DPI up/down: in capture 16 the owner picked "DPI up" then "DPI down", and Web
Hub wrote `04 00 02` then `04 00 01`. The factory files have `04 01 01` on id 8
and `04 01 02` on id 9. Which value is "up" must be checked on the mouse (see
Verification).

The flag byte's meaning is unknown; copy the table exactly. For a binding type
not in the table, use `61`.

### Write sequence for a remap (Web Hub, captures 11, 12, 16)

All inside mouse host mode, each file open → write → close:

1. Write the action file. A button that already has an entry reuses its action
   file id; a button without one gets a new, unused id (Web Hub used `6d73`,
   then `6d74`).
2. Write `6eee` (unchanged, except the key-combination case below).
3. Write the button-flags file (set the button's byte to `00`, or `01` when
   restoring a native button).
4. Write the buttons file (add, update or drop the entry).
5. Write the profile header with a new timestamp (Nightdeck already has
   `touch_profile`).

Restoring a native button (capture 11 end): also delete its action file
(`0c lo hi`), then Web Hub re-handshakes the mouse and deletes again. Treat the
second delete as "retry after the new session".

`6eee` note: when Ctrl+B was written, `6eee` became `60 6d 00 00 69 6d 01 00
6a 6d` (10 bytes; the active profile's entry got count 1 and the action file
id). It went back to 8 bytes on the next binding. Reproduce this for key
bindings with modifiers; nothing else changes `6eee`.

### Button ids

Known: `05` side front (captures 11/12), `07` profile, `08` / `09` DPI
buttons, `0a` Stream Deck. Ids 0–4 and 6 (left, right, middle, side back, two
tilts) are **not confirmed**.

## Approach

There's one sensible way, so no alternatives were offered:

- **Onboard bindings** (mouse button, key, DPI, default): written to the mouse
  as action files, exactly as Web Hub does. They work without Nightdeck
  running.
- **Nightdeck bindings** (next profile, switch to a profile, open deck, deck
  actions): written as an onboard key action that types a reserved **single
  key, F13–F24**, one per button (HID usages `68`–`73`, flag `41`). Single
  keys keep `6eee` untouched (see the `6eee` note). Nightdeck registers those
  as global shortcuts and runs the action. Only works while Nightdeck runs;
  the UI says so. This is how the Stream Deck button already reaches Elgato
  (Ctrl+Alt+F12).
- **User key combinations with modifiers** are allowed on one button per
  profile until a capture with two such buttons shows how `6eee` lists more
  than one. The UI explains the limit. That capture is a task in the plan
  (Web Hub, two buttons on Ctrl+ combinations, then restore).

## Polling rate follows running games

The owner wants 8000 Hz normally and lower rates for games that can't handle
it. Every change costs a ~5 s mouse dropout, so the rate must never change
mid-game or on Alt+Tab.

- App-wide setting **"Polling rate"** (the normal rate) in Settings, shown in
  the Performance tab. Default 1000 Hz until the owner picks one.
- Per profile: **"Polling rate while this game runs"**: "Same as normal" or a
  rate. Replaces `Performance.polling_hz` (`Option<u32>`, `None` = same as
  normal). Migration: the app-wide rate takes the active profile's current
  `polling_hz`; every profile's override becomes `None`, except profiles whose
  stored rate differs from it, which keep it as their override.
- The rate is decided by **running processes**, not the window in front:
  - A linked program starts → set that profile's rate (if it has one) right
    away, during its loading.
  - It keeps running → rate stays, whatever is in front.
  - It exits → back to the normal rate, unless another linked game with an
    override is still running.
  - Several running → the most recently started wins.
- Lighting, DPI and buttons keep following the window in front (instant, as
  now).
- Manual profile switches and the "next profile" button never change polling.
- Polling is only sent when it differs from what the receiver reports.
- The UI says, next to the setting: changing the polling rate makes the mouse
  pause for about 5 seconds.
- Needs a process watcher (Windows: process snapshot; Linux: /proc), polled
  about once a second like the foreground watcher.

Rejected: detecting button presses in software. The profile and DPI buttons
send nothing but an empty mouse report (capture 15), so they can't be told
apart.

## Decisions made with the owner

- Bind anything to any button; "next profile" is just one option.
- "Profile change" switches the Nightdeck profile **and** sends it to the mouse.
- Basics first, features later; redesign is its own project.
- Polling rate per game, following running games, normal rate app-wide.

## Calls made by Claude (owner can override)

- Nightdeck always writes into whichever onboard profile is active (read prop
  `0x6e`, then `6eee`, then that header). It doesn't change the active slot.
  It re-reads `0x6e` before every apply and drops its "last written" caches if
  the slot changed (the factory profile button can flip it).
- `Binding::Default` means "the factory action": it is written only when the
  mouse currently has something else. On first connect, `import` reads the
  bindings on the mouse into the active Nightdeck profile (no longer
  optional), so nothing set in Web Hub is undone by surprise.
- `Binding::DpiShift { dpi }` becomes the sniper action (`04 00 03`); its `dpi`
  is the profile's sniper DPI (the mouse has one). Saved profiles migrate.
- On quit (tray quit, window close), set receiver prop `03` back to 1 and the
  mouse to onboard mode. Web Hub leaves the receiver in host mode, but it's a
  browser tab; returning it is the safer default.
- New Nightdeck profiles bind the profile button to "next Nightdeck profile".
  Existing profiles keep what they have.
- "Next profile" cycles through Nightdeck profiles in list order and applies
  the new one like a manual switch (same code path as the app watcher).
- The Stream Deck button keeps its current software path (event on the event
  interface) and its onboard Ctrl+Alt+F12 stays untouched, so Elgato keeps
  working. Its binding is not written to the mouse.
- Left click stays locked.
- Reserved shortcuts are registered alongside the user's deck shortcut;
  `register_deck_shortcut` currently calls `unregister_all`, which must change.
- Polling rate: see "Polling rate follows running games" (decided with the
  owner).

## Session and reconnect handling

- One session id per target, from the handshake reply.
- On status `03` from a target: handshake that target, retry the command once.
- Receiver mode: host mode on target 0 is set once per receiver session (as
  now). Mouse host mode stays per change (`with_host_mode`).
- After a polling set, expect the HID device to disappear. Drop the handle,
  wait for the receiver to come back (poll `detect` for up to ~10 s), reopen,
  re-handshake. The UI shows "Reconnecting…" meanwhile, then the new rate.

## Left to the builder

- Module layout inside `corsair.rs` (file-system layer vs. settings layer).
- How to pick a new unused resource id (suggested: collect every id
  referenced by `6eee`, both headers, their lighting indexes and buttons files,
  then take the lowest free id above `6d60`; never touch ids outside that tree).
- Whether `import` should also read bindings back from the mouse (nice to have).
- Key name ↔ HID usage table for the existing key capture component.

## Verification

- Unit tests: every action file in the table above, the buttons-file and
  flags-file patches, the header parse for both profiles, polling packet, and
  session-id parsing, compared with bytes from captures 11, 12 and 16.
- On the real mouse, with Web Hub closed, in this order:
  1. Change DPI stage 1 and brightness; Web Hub (opened afterwards) shows them.
  2. Polling 1000 → 500 → 1000; Nightdeck reconnects by itself both times.
     Link a program with an override; starting it changes the rate, Alt+Tab
     doesn't, closing it changes it back.
  3. Bind the profile button to key B; pressing it types "b".
  4. Bind it to Right click, then DPI up, then "next profile"; each works.
     Confirm which DPI value is "up".
  5. Bind each unconfirmed button (ids 0–4, 6) to a different key, press each,
     record the ids in PROTOCOL.md.
  6. Restore defaults; the profile button goes back to `04 01 08`.
- Update docs/PROTOCOL.md and CLAUDE.md's open-work list with what's confirmed.
