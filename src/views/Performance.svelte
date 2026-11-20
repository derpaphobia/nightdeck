<script lang="ts">
  import Segmented from "../components/Segmented.svelte";
  import { app } from "../lib/state.svelte";
  import type { LiftOff } from "../lib/types";

  const perf = $derived(app.profile!.performance);
  const real = $derived(app.device?.connection !== "simulated");

  const MIN = 100;
  const MAX = 33000;
  const pos = (dpi: number) => (Math.log(dpi / MIN) / Math.log(MAX / MIN)) * 100;
  const TICKS = [400, 800, 1600, 3200, 6400, 12800, 26000];
  const POLLING = [125, 250, 500, 1000, 2000, 4000, 8000];

  const clampDpi = (n: number) => Math.round(Math.min(MAX, Math.max(MIN, n || MIN)) / 50) * 50;

  function setDpi(i: number, value: number) {
    perf.dpiStages[i].dpi = clampDpi(value);
    app.touch();
  }

  function addStage() {
    const last = perf.dpiStages.at(-1)?.dpi ?? 800;
    perf.dpiStages.push({ dpi: clampDpi(last * 2), color: "#ffffff", enabled: true });
    app.touch();
  }

  function removeStage(i: number) {
    perf.dpiStages.splice(i, 1);
    if (perf.activeStage >= perf.dpiStages.length) perf.activeStage = perf.dpiStages.length - 1;
    app.touch();
  }
</script>

<section>
  <header class="head">
    <h2>Performance</h2>
    <p class="muted">DPI stages are what the DPI button cycles through.</p>
  </header>

  <div class="rail" aria-hidden="true">
    {#each TICKS as t}
      <span class="tick" style:left="{pos(t)}%">{t >= 1000 ? `${t / 1000}k` : t}</span>
    {/each}
    {#each perf.dpiStages as s, i}
      {#if s.enabled}
        <span class="marker" class:active={i === perf.activeStage} style:left="{pos(s.dpi)}%" style:--c={s.color}></span>
      {/if}
    {/each}
  </div>

  <ol class="stages">
    {#each perf.dpiStages as s, i (i)}
      <li class:off={!s.enabled} class:active={i === perf.activeStage}>
        <input
          type="color"
          class="swatch"
          value={s.color}
          aria-label="Stage {i + 1} indicator colour"
          oninput={(e) => {
            s.color = e.currentTarget.value;
            app.touch();
          }}
        />
        <span class="n">Stage {i + 1}</span>
        <input
          type="range"
          min="0"
          max="100"
          step="0.1"
          aria-label="Stage {i + 1} DPI"
          value={pos(s.dpi)}
          style:--fill="{pos(s.dpi)}%"
          oninput={(e) => setDpi(i, MIN * Math.pow(MAX / MIN, Number(e.currentTarget.value) / 100))}
        />
        <input
          type="number"
          class="num"
          min={MIN}
          max={MAX}
          step="50"
          value={s.dpi}
          aria-label="Stage {i + 1} DPI value"
          onchange={(e) => setDpi(i, Number(e.currentTarget.value))}
        />
        <button
          type="button"
          class="btn quiet"
          aria-pressed={i === perf.activeStage}
          disabled={!s.enabled}
          onclick={() => {
            perf.activeStage = i;
            app.touch();
          }}>{i === perf.activeStage ? "Current" : "Make current"}</button
        >
        <input
          type="checkbox"
          class="switch"
          checked={s.enabled}
          aria-label="Stage {i + 1} on"
          disabled={i === perf.activeStage}
          onchange={(e) => {
            s.enabled = e.currentTarget.checked;
            app.touch();
          }}
        />
        <button type="button" class="btn quiet" disabled={perf.dpiStages.length <= 1} onclick={() => removeStage(i)} aria-label="Remove stage {i + 1}">Remove</button>
      </li>
    {/each}
  </ol>
  {#if perf.dpiStages.length < 5}
    <button type="button" class="btn" onclick={addStage}>Add stage</button>
  {/if}

  <div class="fields">
    <div class="field">
      <label for="sniper">Sniper DPI<span class="sub">While a sniper button is held</span></label>
      <input
        id="sniper"
        type="number"
        min={MIN}
        max={MAX}
        step="50"
        style="width: 120px"
        value={perf.sniperDpi}
        onchange={(e) => {
          perf.sniperDpi = clampDpi(Number(e.currentTarget.value));
          app.touch();
        }}
      />
    </div>

    <div class="field">
      <span class="label">Polling rate<span class="sub">Reports per second</span></span>
      <div>
        <Segmented
          label="Polling rate"
          options={POLLING.map((p) => ({ value: p, label: p >= 1000 ? `${p / 1000}k` : String(p) }))}
          value={perf.pollingHz}
          onchange={(v) => {
            perf.pollingHz = v;
            app.touch();
          }}
        />
        {#if real}
          <p class="hint" style="margin-top: 8px">Saved in Nightdeck. Sending it to the mouse needs one more capture.</p>
        {/if}
        {#if perf.pollingHz >= 4000}
          <p class="hint" style="margin-top: 8px">
            High polling costs battery. Corsair rates 8k at about 47 hours with lighting off and about 25 with it on.
          </p>
        {/if}
      </div>
    </div>

    <div class="field">
      <span class="label">Lift-off distance<span class="sub">How high before tracking stops</span></span>
      <div>
      <Segmented
        label="Lift-off distance"
        options={[
          { value: "low" as LiftOff, label: "Low" },
          { value: "medium" as LiftOff, label: "Medium" },
          { value: "high" as LiftOff, label: "High" },
        ]}
        value={perf.liftOff}
        onchange={(v) => {
          perf.liftOff = v;
          app.touch();
        }}
      />
        {#if real}
          <p class="hint" style="margin-top: 8px">Saved in Nightdeck. Sending it to the mouse is waiting on which setting is which.</p>
        {/if}
      </div>
    </div>

    <div class="field">
      <label for="snap">Angle snapping<span class="sub">Straightens shaky lines</span></label>
      <input
        id="snap"
        type="checkbox"
        class="switch"
        checked={perf.angleSnap}
        onchange={(e) => {
          perf.angleSnap = e.currentTarget.checked;
          app.touch();
        }}
      />
    </div>
  </div>
</section>

<style>
  .head {
    display: grid;
    gap: 4px;
    margin-bottom: 28px;
  }

  .rail {
    position: relative;
    height: 44px;
    margin: 0 8px 18px;
    border-bottom: 1px solid var(--seam);
  }

  .tick {
    position: absolute;
    bottom: -22px;
    transform: translateX(-50%);
    font-size: var(--t-sm);
    color: var(--dim);
  }

  .tick::before {
    content: "";
    position: absolute;
    left: 50%;
    top: -6px;
    height: 5px;
    border-left: 1px solid var(--seam);
  }

  .marker {
    position: absolute;
    bottom: 8px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--c);
    transform: translateX(-50%);
    box-shadow: 0 0 0 3px var(--basalt);
    transition: left 80ms;
  }

  .marker.active {
    width: 20px;
    height: 20px;
    bottom: 4px;
    box-shadow:
      0 0 0 3px var(--basalt),
      0 0 0 5px var(--accent);
  }

  .stages {
    list-style: none;
    margin: 28px 0 14px;
    padding: 0;
    display: grid;
    gap: 4px;
  }

  .stages li {
    display: grid;
    grid-template-columns: 30px 70px 1fr 96px 120px 38px 80px;
    align-items: center;
    gap: 12px;
    padding: 6px 8px;
    border-radius: var(--r-control);
  }

  .stages li.active {
    background: var(--slate);
  }

  .stages li.off > :not(.switch):not(.btn) {
    opacity: 0.4;
  }

  .stages .n {
    color: var(--fog);
  }

  .stages li.active .n {
    color: var(--frost);
  }

  .stages input[type="range"] {
    width: 100%;
  }

  .num {
    width: 96px;
    text-align: right;
  }

  .swatch {
    appearance: none;
    width: 26px;
    height: 26px;
    border: 2px solid var(--seam);
    border-radius: 50%;
    padding: 0;
    background: none;
    cursor: pointer;
  }

  .swatch::-webkit-color-swatch-wrapper {
    padding: 0;
  }

  .swatch::-webkit-color-swatch {
    border: 0;
    border-radius: 50%;
  }

  .swatch::-moz-color-swatch {
    border: 0;
    border-radius: 50%;
  }

  .fields {
    margin-top: 36px;
  }
</style>
