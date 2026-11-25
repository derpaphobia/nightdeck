# Lit hardware redesign: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task by task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Restyle Nightdeck's main window in the "lit hardware" language from the mockup, then prepare release 0.2.0.

**Architecture:** Restyle in place.
- New tokens and shared control styles go in `src/styles.css`. The old token names stay as aliases, so the deck overlay and any views not yet restyled keep working.
- The `App.svelte` shell becomes a top bar plus a stage column plus the views. The profile menu and the readout cluster become their own components.
- `MouseDiagram.svelte` is redrawn from the traced outline in the mockup.
- Views change only their markup and CSS. State, API and backend code are not touched.

**Tech stack:** Svelte 5, Vite, Tauri 2. New dependencies: `@fontsource/chakra-petch`, and `vitest` as a dev dependency.

**Spec:** `docs/superpowers/specs/2026-11-25-lit-hardware-design.md`. Visual reference: `docs/mockups/lit-hardware.html`.

## Global constraints

- Palette:
  - `--obsidian #14181e`
  - `--housing #1b2028`
  - `--groove #10141a`
  - `--edge #2a313b`
  - `--etch #7f8896`
  - `--frost #e7eaee`
  - `--accent` stays the lighting colour (set at runtime, as now)
  - no other accent colours, except DPI stage colours where stages are shown
- Type: Chakra Petch for headings and big readouts, Familjen Grotesk for all other text.
- No Corsair logo or art. Use the diamond mark.
- Copy: plain sentence case. No ALL-CAPS, no `text-transform: uppercase`.
- Window: 1180×760, minimum 960×640. Nothing may be cut off at the minimum.
- Don't change `src/lib/api.ts`, `src/lib/state.svelte.ts`, `src/lib/types.ts` or anything in `src-tauri/src`.
- Keyboard focus must be visible everywhere. `prefers-reduced-motion` stops the breathing, rainbow and shift animations.
- Work on the branch `redesign`, not on `main`.
- Commands:
  - npx is blocked on this PC, so run tools through node:
    - `node node_modules/svelte-check/bin/svelte-check --tsconfig ./tsconfig.json`
    - `node node_modules/vitest/vitest.mjs run`
  - `npm run build` works.
- Commit identity: `git -c user.name=derpaphobia -c user.email=derpaphobia@users.noreply.github.com commit`. The message ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Visual check (used by several tasks)

1. Start `npm run dev` in the background. It serves http://localhost:1420 with the simulated backend.
2. Take screenshots:
   - `"/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe" --headless=new --hide-scrollbars --window-size=1180,760 --virtual-time-budget=8000 --screenshot="<scratchpad>\shot.png" http://localhost:1420`
   - Repeat with `--window-size=960,640`.
3. Read both images and compare them with the mockup. A pass means:
   - nothing overlaps or is clipped
   - the text is readable
   - the look matches the mockup's language
4. To screenshot a particular tab: the simulated store starts on Performance, so temporarily set `app.tab` in the browser stand-in. Undo that before committing.

## Review focus

1. **Long profile names** (40+ characters) in the switcher button and the menu should be cut off with an ellipsis, and the top bar must not wrap. Task 3 visual check.
2. **No battery data.** When the device is null or has no `battery` (cable or simulated), the cluster shows "–" for battery and doesn't throw. Task 4 check.
3. **Minimum window 960×640.** The stage column narrows, the cluster stays readable, and the views scroll instead of clipping. Checked in Tasks 4 to 7.
4. **Lighting off and rainbow on the new drawing.** "Off" hides the glow, rim and logo. Rainbow animates them, and reduced motion stops the animation. Task 5 check.
5. **The only profile left.** Delete is disabled with one profile. Deleting the active profile from the menu switches to another, as `app.deleteProfile` already does. Task 3 check.

---

### Task 1: Tokens, fonts and shared controls

**Files:**
- Modify: `src/styles.css`
- Modify: `src/components/Segmented.svelte` (CSS only)
- Modify: `package.json`, `package-lock.json` (new fonts dependency)

**Interfaces:**
- Produces:
  - CSS custom properties `--obsidian`, `--housing`, `--groove`, `--edge`, `--etch`, `--frost`, `--cut` (default 10px), `--font-display`
  - Utility classes:
    - `.chamfer`: the clip-path with the top-left and bottom-right corners cut by `--cut`
    - `.groove`: a recessed track
    - `.display`: Chakra Petch with tabular numbers
- Old names stay as aliases:
  - `--basalt: var(--obsidian)`
  - `--slate: var(--housing)`
  - `--slate-hi: #222833`
  - `--seam: var(--edge)`
  - `--fog: var(--etch)`
  - `--dim: #5c6470`

- [ ] **Step 1:** `git switch -c redesign`, then `npm install @fontsource/chakra-petch`.
- [ ] **Step 2:** In `styles.css`:
  - import `@fontsource/chakra-petch/500.css` and `/600.css`
  - add the tokens and utilities above, and point the old names at them
  - set `h1`, `h2` and `h3` to `--font-display`
  - restyle the shared controls (`.btn`, `.btn.quiet`, inputs, selects, `.switch`) after the mockup:
    - `.btn` is a housing surface with an edge border and a chamfered clip
    - focused inputs get an accent border
  - copy the values from the mockup's `<style>` block
- [ ] **Step 3:** Restyle `Segmented.svelte` as detents in a groove:
  - the container is `.groove`
  - buttons are transparent with etch text
  - the `aria-pressed="true"` button gets a housing background, frost text and a 2px accent underline, like the mockup's polling detents
- [ ] **Step 4:** Check: run svelte-check, expect `0 errors`. Then `npm run build` must succeed. Then the visual check: the old layout is still there with the new colours and fonts, and nothing is broken.
- [ ] **Step 5:** Commit "New colour and type tokens, detent-style segmented control".

### Task 2: Profile grouping and search (pure logic, test-first)

**Files:**
- Create: `src/lib/profileMenu.ts`
- Test: `src/lib/profileMenu.test.ts`
- Modify: `package.json` (devDependency `vitest`, script `"test": "vitest run"`)

**Interfaces:**
- Produces: `profileGroups(profiles: Profile[], query: string): { own: Profile[]; games: Profile[] }`
  - `games` = profiles with at least one linked app
  - `own` = the rest
  - both keep their input order

- [ ] **Step 1:** `npm install -D vitest`, then write the tests. Use a helper `p(name, apps = [])` that builds a minimal `Profile`, casting the parts the tests don't need.

```ts
test("splits profiles by whether a game is linked", () => {
  const r = profileGroups([p("Everyday"), p("League", ["League of Legends.exe"])], "");
  expect(r.own.map((x) => x.name)).toEqual(["Everyday"]);
  expect(r.games.map((x) => x.name)).toEqual(["League"]);
});
test("matches the name, ignoring case", () => {
  expect(profileGroups([p("Everyday"), p("Work")], "every").own.map((x) => x.name)).toEqual(["Everyday"]);
});
test("matches a linked program name", () => {
  expect(profileGroups([p("Shooter", ["Warframe.x64.exe"])], "warframe").games).toHaveLength(1);
});
test("a blank query keeps everything", () => {
  const r = profileGroups([p("A"), p("B", ["b.exe"])], "   ");
  expect(r.own.length + r.games.length).toBe(2);
});
test("no match leaves both groups empty", () => {
  expect(profileGroups([p("A")], "zzz")).toEqual({ own: [], games: [] });
});
```

- [ ] **Step 2:** `node node_modules/vitest/vitest.mjs run` must FAIL with a module or function not found error.
- [ ] **Step 3:** Implement `profileGroups`: trim, lowercase, substring match on the name or on any app.
- [ ] **Step 4:** Run it again: 5 tests pass.
- [ ] **Step 5:** Commit "Profile menu grouping and search".

### Task 3: Profile switcher

**Files:**
- Create: `src/components/ProfileSwitcher.svelte`

**Interfaces:**
- Consumes:
  - `profileGroups` (Task 2)
  - `app.store.profiles`, `app.store.activeProfile`
  - `app.switchProfile(id)`, `app.createProfile(name, copyActive)`, `app.deleteProfile(id)`, `app.touch()`
- Produces: `<ProfileSwitcher />` with no props.

- [ ] **Step 1:** Build the component after the mockup's `.pswitch`, `#pmenu`:
  - **Trigger button:**
    - shows a chip in the accent colour, the active profile name and a caret
    - has `aria-haspopup="listbox"` and `aria-expanded`
  - **Menu:**
    - a search input that gets focus when the menu opens
    - a "Your profiles" group and a "Follow a game" group; each game profile's row has a second line "When {apps[0]} runs" (add " and N more" if there are more)
    - the active row shows "On"
    - an empty search shows "No profile matches"
  - **Footer:**
    - New profile: `createProfile("Profile N", false)`, then start renaming
    - Duplicate: `createProfile("{name} copy", true)`
    - Rename: an inline input. Enter saves through `profile.name = …; app.touch()`, Escape cancels.
    - Delete: disabled when there is one profile
  - **Closing:** the menu closes on Escape (focus goes back to the trigger), on a click outside, and after a profile is picked.
  - **Keyboard:** ArrowUp and ArrowDown move through the rows, Enter picks one.
  - Long names: the button and rows use `overflow: hidden; text-overflow: ellipsis; white-space: nowrap`, and the button has `max-width: 260px`.
- [ ] **Step 2:** Check: svelte-check reports 0 errors and vitest is green. Mount the component temporarily in `App.svelte`, then do the visual check with the menu open. To open it, temporarily default `open = true`, and undo that afterwards. Rename the simulated profile to 40 characters and check the ellipsis.
- [ ] **Step 3:** Commit "Profile switcher with search and groups".

### Task 4: App shell, top bar and readout cluster

**Files:**
- Modify: `src/App.svelte` (markup and styles)
- Create: `src/components/Cluster.svelte`
- Modify: `src/views/Settings.svelte` (show `Nightdeck {version}` at the bottom; get the version the way App does now)

**Interfaces:**
- Consumes: `ProfileSwitcher` (Task 3), `MouseDiagram` (props unchanged)
- Produces: `Cluster` props `{ dpi: number | null; stageIndex: number; stageCount: number; stageColor: string; pollingHz: number; battery: { percent: number; charging: boolean } | null }`

- [ ] **Step 1:** `Cluster.svelte`, from the mockup's `.cluster`:
  - **Three chamfered cells:**
    - DPI: a large `.display` number with the unit "dpi", "Stage {i+1} of {n}", and pips with the active one in the stage colour
    - Polling: the number with "Hz", "Polling"
    - Battery: the percent, "Battery" (", charging" when charging), and 5 cells
  - **Missing values:**
    - `battery === null` shows "–" and no cells
    - `dpi === null` shows "–"
  - **Low battery:** at 15 % or less the cells use `--danger`. That is the existing low-battery colour, not a new accent.
- [ ] **Step 2:** Rebuild the `App.svelte` layout:
  - **Grid:** `grid-template-rows: auto 1fr` and `grid-template-columns: minmax(340px, 440px) 1fr`.
  - **Top bar** (spans both columns):
    - the wordmark (a glowing diamond SVG plus "Nightdeck" in `.display`)
    - `<ProfileSwitcher/>`
    - the note "Nightdeck switches profile by itself when a linked game runs"; hide it under 1100px
    - on the right, the status line (the existing switched, saving, saved and error messages, unchanged), then the connection text and a dot: the device name with `CONNECTION[...]`, or "Reconnecting…", or "Looking for the mouse"
  - **Stage** (left column):
    - a radial glow in `--accent`
    - `MouseDiagram` (same props as now)
    - `Cluster` at the bottom
    - the `protocolReady` notice, unchanged, under the cluster
  - **Right column:**
    - the tabs: the current tab has a small accent diamond before its label instead of the underline, and Lab sits on the right with `--dim` text
    - the view, which scrolls
  - **Removed from App:** the old rail profile controls and the version line. Settings shows the version now.
- [ ] **Step 3:** Check:
  - svelte-check reports 0 errors.
  - Visual check at both sizes.
  - With `device = null` in the browser stand-in (temporarily), the cluster shows "–" and nothing throws. Undo afterwards.
- [ ] **Step 4:** Commit "Top bar, stage and readout cluster".

### Task 5: Mouse drawing

**Files:**
- Modify: `src/components/MouseDiagram.svelte`

**Interfaces:**
- Consumes/produces: the props stay exactly as they are: `lighting`, `dpiColor`, `selected`, `onselect`. The `spots` ids are the same 11 as in `BUTTONS`.

- [ ] **Step 1:** Replace the drawing with the mockup's face SVG:
  - `viewBox="0 0 240 400"`
  - copy the `BODY` path, the gradients, the grip strip, the strip, the creases, the wheel, the keys, the diamond logo and the rim verbatim from `docs/mockups/lit-hardware.html` (`buildModel`)
  - rename the SVG ids with a `md-` prefix so they can't collide
  - the lit parts use `var(--glow)` (lighting colour). The DPI key uses `dpiColor`.
  - put the `.spill` glow behind the SVG, as in the mockup
- [ ] **Step 2:** Move the hit areas onto the new drawing (viewBox units):

| id | shape |
|---|---|
| left | path `M74 30 L129 28 L129 140 C110 139 88 140 70 141 Z` |
| right | path `M147 28 L200 29 C214 31 219 42 220 58 C221 90 221 120 221 145 C200 141 170 139 147 139 Z` |
| middle | rect 131,45,15,51 r7 |
| tiltLeft | triangle `M127 62 L120 70 L127 78 Z` |
| tiltRight | triangle `M149 62 L156 70 L149 78 Z` |
| profile | rect 133,106,10,24 r3 (the lit key) |
| dpiUp | rect 110,52,11,22 r4 |
| dpiDown | rect 110,78,11,22 r4 |
| forward | rect 63,44,8,36 r4 |
| back | rect 63,84,8,36 r4 |
| streamDeck | the long thumb key, rect 58,162,9,36 r4.5 rotated 8° about (62,180) |

  The small round key at (50,152) is decorative. Mark it as a question for the owner in the final message, because the photos don't say which key is which.

  Keep the existing hover, selected (`.sel`) and focus styles, and the `role="button"`, `tabindex` and Enter/Space handling.
- [ ] **Step 3:** Keep the effect classes: `breathing` (colorPulse), `rainbow` (rainbow, horizon, colorShift) and `shift` (watercolor). Also:
  - when `lighting.effect === "off"`, hide the spill, rim, logo and wheel light
  - brightness sets the spill opacity, using the existing `glowOpacity` formula
  - under `prefers-reduced-motion: reduce` there is no animation
- [ ] **Step 4:** Check:
  - svelte-check reports 0 errors.
  - Visual check on the Buttons tab: click each spot in `npm run dev`, or check it through a screenshot with `selected` set, and confirm the right button is highlighted.
  - Switch the effect to Off and to Rainbow on the Lighting tab, and screenshot both.
- [ ] **Step 5:** Commit "Mouse drawing traced from the real Nightsword v2".

### Task 6: Performance and Lighting views

**Files:**
- Modify: `src/views/Performance.svelte`, `src/views/Lighting.svelte` (markup and CSS only; the script blocks stay unchanged except for imports)

- [ ] **Step 1:** Performance, after the mockup:
  - the header is an `h2` with a short `.muted` line
  - DPI stages are a row of chamfered detent cells: the number in `.display`, "Stage N", and a bar in the stage colour; the active stage is raised
  - editing (number input, colour, enable switch, Remove) stays inside each cell
  - the log rail keeps its markers, drawn as diamonds in the stage colour
  - sniper DPI, polling rate, lift-off and angle snapping are field rows with the label on the left and the control on the right
  - polling uses `Segmented`; its option labels change to 125, 250, 500, 1k, 2k, 4k, 8k
- [ ] **Step 2:** Lighting:
  - the colour swatches are chamfered tiles
  - the effect choice uses `Segmented`
  - brightness and speed are sliders with an accent track
  - the second colour stays wherever it shows today
- [ ] **Step 3:** Check: svelte-check reports 0 errors. Do the visual check of both tabs at both sizes. Change a DPI value and the colour in the dev build and confirm "Saved" appears in the top bar.
- [ ] **Step 4:** Commit "Performance and Lighting in the new style".

### Task 7: Buttons, Deck, Apps, Settings, Lab

**Files:**
- Modify: `src/views/Buttons.svelte`, `Deck.svelte`, `Apps.svelte`, `Settings.svelte`, `Lab.svelte`
- Modify: `src/components/ActionEditor.svelte`, `KeyCapture.svelte`, `DeckKeyFace.svelte` (CSS only)

- [ ] **Step 1:** Apply the same language to each view:
  - an `h2` header with a `.muted` line
  - lists and cards become housing panels with chamfered corners and edge lines
  - selected rows get an accent edge on the left
  - code and hex stay monospace only in Lab, where they are raw bytes
  - no logic changes
- [ ] **Step 2:** Check: svelte-check reports 0 errors. Do the visual check of each tab at 1180×760, and of Buttons and Deck at 960×640.
- [ ] **Step 3:** Commit "Remaining views in the new style".

### Task 8: Release prep

**Files:**
- Modify: `package.json`, `package-lock.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json` (version 0.2.0)
- Modify: `CLAUDE.md` (in "Open work", mark item 3, the visual redesign, as done. In "Conventions", update the visual design line to name the new palette and the two fonts.)

- [ ] **Step 1:** Set the version to 0.2.0 in the three manifests. Run `cd src-tauri && cargo test` so the lock file updates and the tests pass. Run `npm run build` and expect success. Run vitest: green.
- [ ] **Step 2:** Commit "Nightdeck 0.2.0".
- [ ] **Step 3:** Stop and ask the owner before merging `redesign` into `main`, pushing, and tagging `v0.2.0`. The tag starts the GitHub Actions release build.
