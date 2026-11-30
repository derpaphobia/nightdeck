<script lang="ts">
  import Segmented from "../components/Segmented.svelte";
  import { app } from "../lib/state.svelte";
  import type { ColorMode, Direction, Effect } from "../lib/types";

  const light = $derived(app.profile!.lighting);

  // The mouse's built-in effects, named as in Corsair Web Hub.
  const EFFECTS: { value: Effect; label: string }[] = [
    { value: "static", label: "Static" },
    { value: "rainbow", label: "Rainbow" },
    { value: "colorShift", label: "Color shift" },
    { value: "colorPulse", label: "Color pulse" },
    { value: "watercolor", label: "Watercolor" },
    { value: "horizon", label: "Horizon" },
    { value: "off", label: "Off" },
  ];

  const PRESETS = ["#3fa7ff", "#5ce1e6", "#59e08a", "#ffc23d", "#ff8a3d", "#ff5b4f", "#ff5bc8", "#9b7bff", "#ffffff"];

  // What each effect lets you set, as in Web Hub (capture 21).
  const hasModes = $derived(light.effect === "colorShift" || light.effect === "colorPulse");
  const twoColors = $derived(hasModes && light.colorMode === "alternating");
  const needsColor = $derived(light.effect === "static" || light.effect === "watercolor" || twoColors);
  const needsSpeed = $derived(!["static", "off"].includes(light.effect));

  // The mouse has three speeds; the profile keeps 0–100.
  type Speed = "slow" | "medium" | "fast";
  const SPEEDS: { value: Speed; label: string; at: number }[] = [
    { value: "slow", label: "Slow", at: 20 },
    { value: "medium", label: "Medium", at: 50 },
    { value: "fast", label: "Fast", at: 85 },
  ];
  const speed = $derived<Speed>(light.speed < 34 ? "slow" : light.speed < 67 ? "medium" : "fast");

  const MODES: { value: ColorMode; label: string }[] = [
    { value: "random", label: "Random" },
    { value: "alternating", label: "Alternating" },
  ];
  const DIRECTIONS: { value: Direction; label: string }[] = [
    { value: "left", label: "Left" },
    { value: "right", label: "Right" },
    { value: "up", label: "Up" },
    { value: "down", label: "Down" },
  ];
</script>

<section>
  <header class="head">
    <h2>Lighting</h2>
    <p class="muted">The mouse on the left shows it, and Nightdeck takes on the colour too.</p>
  </header>

  <div class="field">
    <span class="label">Effect</span>
    <Segmented
      label="Effect"
      options={EFFECTS}
      value={light.effect}
      onchange={(v) => {
        light.effect = v;
        app.touch();
      }}
    />
  </div>

  {#snippet colorRow(label: string, value: string, set: (c: string) => void)}
    <div class="field">
      <span class="label">{label}</span>
      <div class="row">
        {#each PRESETS as c}
          <button
            type="button"
            class="chip"
            style:--c={c}
            aria-label="{label}: use {c}"
            aria-pressed={value.toLowerCase() === c}
            onclick={() => {
              set(c);
              app.touch();
            }}
          ></button>
        {/each}
        <label class="custom">
          <input
            type="color"
            aria-label="{label}: pick any colour"
            {value}
            oninput={(e) => {
              set(e.currentTarget.value);
              app.touch();
            }}
          />
          <span>{value.toUpperCase()}</span>
        </label>
      </div>
    </div>
  {/snippet}

  {#if hasModes}
    <div class="field">
      <span class="label">Colours</span>
      <Segmented
        label="Colours"
        options={MODES}
        value={light.colorMode}
        onchange={(v) => {
          light.colorMode = v;
          app.touch();
        }}
      />
    </div>
  {/if}

  {#if needsColor}
    {@render colorRow(twoColors ? "Colour 1" : "Colour", light.color, (c) => (light.color = c))}
  {/if}
  {#if twoColors}
    {@render colorRow("Colour 2", light.color2, (c) => (light.color2 = c))}
  {/if}

  {#if needsSpeed}
    <div class="field">
      <span class="label">Speed</span>
      <Segmented
        label="Speed"
        options={SPEEDS}
        value={speed}
        onchange={(v) => {
          light.speed = SPEEDS.find((s) => s.value === v)!.at;
          app.touch();
        }}
      />
    </div>
  {/if}

  {#if light.effect === "horizon"}
    <div class="field">
      <span class="label">Direction</span>
      <Segmented
        label="Direction"
        options={DIRECTIONS}
        value={light.direction}
        onchange={(v) => {
          light.direction = v;
          app.touch();
        }}
      />
    </div>
  {/if}

  {#if light.effect !== "off"}
    <div class="field">
      <label for="bright">Brightness</label>
      <div class="row">
        <input
          id="bright"
          type="range"
          min="0"
          max="100"
          value={light.brightness}
          style:--fill="{light.brightness}%"
          style="width: 280px"
          oninput={(e) => {
            light.brightness = Number(e.currentTarget.value);
            app.touch();
          }}
        />
        <span class="val">{light.brightness} %</span>
      </div>
    </div>
  {/if}

  <div class="field">
    <label for="batt"
      >Power saving<span class="sub">Turns the lights off, and the mouse sleeps sooner. Web Hub calls it Power saving mode</span
      ></label
    >
    <div class="row">
      <input
        id="batt"
        type="checkbox"
        class="switch"
        checked={light.offOnBattery}
        onchange={(e) => {
          light.offOnBattery = e.currentTarget.checked;
          app.touch();
        }}
      />
      {#if light.offOnBattery}
        <label class="row muted">
          sleeps after
          <input
            type="number"
            min="1"
            max="120"
            style="width: 70px"
            aria-label="Minutes before the mouse sleeps while power saving"
            value={light.powerSavingSleep}
            onchange={(e) => {
              light.powerSavingSleep = Math.min(120, Math.max(1, Math.round(Number(e.currentTarget.value) || 1)));
              app.touch();
            }}
          />
          min
        </label>
      {/if}
    </div>
  </div>

  <div class="field">
    <label for="motion">Lights off while moving<span class="sub">Web Hub calls it Motion sense power saving</span></label>
    <input
      id="motion"
      type="checkbox"
      class="switch"
      checked={light.motionSense}
      onchange={(e) => {
        light.motionSense = e.currentTarget.checked;
        app.touch();
      }}
    />
  </div>
</section>

<style>
  .head {
    display: grid;
    gap: 4px;
    margin-bottom: 26px;
  }

  .chip {
    --cut: 9px;
    width: 40px;
    height: 40px;
    border: 0;
    background: var(--c);
    cursor: pointer;
    padding: 0;
    opacity: 0.85;
    clip-path: polygon(var(--cut) 0, 100% 0, 100% calc(100% - var(--cut)), calc(100% - var(--cut)) 100%, 0 100%, 0 var(--cut));
    transition: opacity 120ms;
  }

  .chip:hover {
    opacity: 1;
  }

  /* The picked colour gets a dark inner ring, since the chamfer clips anything drawn outside. */
  .chip[aria-pressed="true"] {
    opacity: 1;
    box-shadow:
      inset 0 0 0 3px var(--obsidian),
      inset 0 0 0 5px color-mix(in oklab, var(--c) 60%, white);
  }

  .chip:focus-visible {
    outline: none;
    box-shadow:
      inset 0 0 0 3px var(--obsidian),
      inset 0 0 0 5px var(--frost);
  }

  .custom {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    margin-left: 8px;
    color: var(--etch);
    cursor: pointer;
    font-family: var(--font-display);
  }

  .custom input {
    width: 40px;
    height: 40px;
    border: 1px solid var(--edge);
    border-radius: 0;
    background: var(--groove);
    padding: 3px;
    cursor: pointer;
  }

  .val {
    color: var(--etch);
    min-width: 60px;
    font-family: var(--font-display);
  }
</style>
