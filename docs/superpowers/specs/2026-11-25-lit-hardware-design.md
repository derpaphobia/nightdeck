# Lit hardware: Nightdeck's visual redesign

Mockup: `docs/mockups/lit-hardware.html` (open it in a browser). It is the reference for everything below.

## Why

The current UI works but looks like any generated app: plain grey panels, default type, nothing of its own. The owner wants it to look professional and distinct, still sleek and dark. It should be ready for a first release that the owner tries out over a few days of games.

## Goals

- The mouse is the hero. A drawing traced from photos of the owner's Nightsword v2 sits on the left, lit by its real lighting colour. The DPI key shows the current stage colour.
- Big readouts under the mouse, like an instrument cluster: DPI with its stage, polling rate and battery.
- A profile switcher that copes with many profiles: a dropdown with search, "Your profiles" and "Follow a game" groups, and New, Duplicate, Rename and Delete.
- Every view (Performance, Lighting, Buttons, Deck, Apps, Settings, Lab) restyled in the same language.

## Non-goals

- No change to what the app does: the backend, protocol, commands and saved data stay as they are.
- The deck overlay window keeps its current look for now. Only the shared colour and font tokens reach it.
- No light theme.

## Anti-goals

- No Corsair logo or artwork in the app. We use our own diamond mark.
- No new accent colours. The one accent still follows the lighting colour.
- No ALL-CAPS labels. Copy stays plain and in sentence case.

## Design language (from the mockup)

- **Palette:**
  - obsidian `#14181e` (window)
  - housing `#1b2028` (panels)
  - groove `#10141a` (recessed tracks)
  - edge `#2a313b` (lines)
  - etch `#7f8896` (secondary text)
  - frost `#e7eaee` (text)
  - `--accent`: the lighting colour, as now
  - the stage colour, only where DPI stages are shown
- **Type:**
  - Chakra Petch (new `@fontsource/chakra-petch` package) for headings and the big readouts.
  - Familjen Grotesk stays for all other UI text.
- **Shapes:**
  - Panels and selected controls get chamfered corners: a clip-path with `--cut`.
  - Segmented controls are detents sitting in a recessed groove, and the selected one lights in the accent.
  - The current tab gets a small diamond.
- **Layout:**
  - A top bar with the wordmark, the profile switcher, a note about auto-switching, and the connection status on the right.
  - Below it, the stage column on the left (about 440 px: mouse plus cluster), and the tabs and current view on the right.
  - The window stays 1180×760, minimum 960×640. The stage column narrows at the minimum width.

## Approaches

1. **Restyle in place (picked).** Swap the tokens in `styles.css` and rebuild the `App.svelte` shell. Redraw `MouseDiagram.svelte` with the traced outline, keeping its clickable button areas and lighting effects. Then restyle each view's markup and CSS. Behaviour and state code stay untouched.
2. **Port the mockup's HTML wholesale.** It would match the mockup faster, but the mockup's static controls would have to be wired back to the real state, which risks breaking working features.
3. **Add a component library.** It would bring in someone else's look, which works against the goal.

## Decided details

- `MouseDiagram` keeps its props: `lighting`, `dpiColor`, `selected` and `onselect`.
  - Clicking a button on the drawing still opens it in the Buttons tab.
  - The hit areas move to match the new drawing: left, right, wheel, tilt, profile key, DPI up/down, forward/back, the thumb (Stream Deck) button.
  - The effect classes stay: breathing, rainbow and shift.
- Status messages ("Saving…", "Switched to …", errors) move to the top bar's right side, next to the connection status. The version moves to Settings.
- Lab stays a tab, placed last and quieter.
- Release: bump the version to 0.2.0. Then tag `v0.2.0` so the existing GitHub Actions workflow builds the installers into a draft release. The owner confirms before the tag is pushed.

## Left to the builder

- The exact spacing and sizes in each view, following the mockup's rhythm.
- How each existing control (number inputs, switches, colour pickers, the action editor) is restyled in the new language.
- The reduced-motion and keyboard focus styles. Both must work.
