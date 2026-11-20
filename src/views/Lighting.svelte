<script lang="ts">
  import Segmented from "../components/Segmented.svelte";
  import { app } from "../lib/state.svelte";
  import type { Effect } from "../lib/types";

  const light = $derived(app.profile!.lighting);

  const EFFECTS: { value: Effect; label: string }[] = [
    { value: "static", label: "Solid" },
    { value: "breathing", label: "Breathing" },
    { value: "colorShift", label: "Colour shift" },
    { value: "rainbow", label: "Rainbow" },
    { value: "off", label: "Off" },
  ];

  const PRESETS = ["#3fa7ff", "#5ce1e6", "#59e08a", "#ffc23d", "#ff8a3d", "#ff5b4f", "#ff5bc8", "#9b7bff", "#ffffff"];

  const needsColor = $derived(light.effect === "static" || light.effect === "breathing" || light.effect === "colorShift");
  const needsSpeed = $derived(light.effect !== "static" && light.effect !== "off");
</script>

<section>
  <header class="head">
    <h2>Lighting</h2>
    <p class="muted">The mouse on the left previews it, and the app picks up the colour too.</p>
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
      <span class="label">{light.effect === "colorShift" ? "First colour" : "Colour"}</span>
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

  {#if light.effect === "colorShift"}
    <div class="field">
      <span class="label">Second colour</span>
      <label class="custom">
        <input
          type="color"
          value={light.color2}
          oninput={(e) => {
            light.color2 = e.currentTarget.value;
            app.touch();
          }}
        />
        <span>{light.color2.toUpperCase()}</span>
      </label>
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
</section>

<style>
  .head {
    display: grid;
    gap: 4px;
    margin-bottom: 28px;
  }

  .chip {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: 2px solid var(--basalt);
    background: var(--c);
    box-shadow: 0 0 0 1px var(--seam);
    cursor: pointer;
    padding: 0;
  }

  .chip[aria-pressed="true"] {
    box-shadow: 0 0 0 2px var(--frost);
  }

  .custom {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    margin-left: 8px;
    color: var(--fog);
    cursor: pointer;
  }

  .custom input {
    width: 34px;
    height: 28px;
    border: 1px solid var(--seam);
    border-radius: 6px;
    background: var(--basalt);
    padding: 2px;
    cursor: pointer;
  }

  .val {
    color: var(--fog);
    min-width: 60px;
  }
</style>
