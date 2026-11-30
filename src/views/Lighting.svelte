<script lang="ts">
  import Segmented from "../components/Segmented.svelte";
  import { app } from "../lib/state.svelte";
  import type { Effect } from "../lib/types";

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

  const needsColor = $derived(light.effect === "static" || light.effect === "watercolor");
  // Speed isn't decoded yet; the mouse uses Web Hub's default speed for now.
  const needsSpeed = false;
  // "Off on battery" isn't sent to the mouse yet (#19).
  const batterySetting = false;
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

  {#if needsColor}
    <div class="field">
      <span class="label">Colour</span>
      <div class="row">
        {#each PRESETS as c}
          <button
            type="button"
            class="chip"
            style:--c={c}
            aria-label="Use {c}"
            aria-pressed={light.color.toLowerCase() === c}
            onclick={() => {
              light.color = c;
              app.touch();
            }}
          ></button>
        {/each}
        <label class="custom">
          <input
            type="color"
            value={light.color}
            oninput={(e) => {
              light.color = e.currentTarget.value;
              app.touch();
            }}
          />
          <span>{light.color.toUpperCase()}</span>
        </label>
      </div>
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

  {#if needsSpeed}
    <div class="field">
      <label for="speed">Speed</label>
      <div class="row">
        <input
          id="speed"
          type="range"
          min="0"
          max="100"
          value={light.speed}
          style:--fill="{light.speed}%"
          style="width: 280px"
          oninput={(e) => {
            light.speed = Number(e.currentTarget.value);
            app.touch();
          }}
        />
        <span class="val">{light.speed < 34 ? "Slow" : light.speed < 67 ? "Medium" : "Fast"}</span>
      </div>
    </div>
  {/if}

  {#if batterySetting}
  <div class="field">
    <label for="batt">Off on battery<span class="sub">Lighting roughly halves battery life</span></label>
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
  </div>
  {/if}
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
