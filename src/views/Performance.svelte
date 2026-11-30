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

<section class="perf">
  <header class="head">
    <h2>Performance</h2>
    <p class="muted">The DPI buttons cycle through these stages. The light on the mouse shows which one you're on.</p>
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
      <li class:off={!s.enabled} class:active={i === perf.activeStage} style:--c={s.color}>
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
          class="slide"
          oninput={(e) => setDpi(i, MIN * Math.pow(MAX / MIN, Number(e.currentTarget.value) / 100))}
        />
        <input
          type="number"
          class="num display"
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
      <span class="label">Polling rate<span class="sub">Reports per second. Changing it pauses the mouse: about 5 seconds wireless, a moment on the cable.</span></span>
      <div>
        <Segmented
          label="Polling rate"
          options={POLLING.map((p) => ({ value: p, label: p >= 1000 ? `${p / 1000}k` : String(p) }))}
          value={app.store!.settings.pollingHz}
          onchange={(v) => app.saveSettings({ ...$state.snapshot(app.store!.settings), pollingHz: Number(v) })}
        />
        <p class="hint" style="margin-top: 8px">Games linked in the Apps tab can use their own rate while they run.</p>
        {#if app.store!.settings.pollingHz >= 4000}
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

    <div class="field">
      <label for="sleep">Sleep when not used<span class="sub">Saves battery. Moving the mouse wakes it</span></label>
      <div class="row">
        <input
          id="sleep"
          type="checkbox"
          class="switch"
          checked={perf.sleepAfter !== null}
          onchange={(e) => {
            perf.sleepAfter = e.currentTarget.checked ? 15 : null;
            app.touch();
          }}
        />
        {#if perf.sleepAfter !== null}
          <label class="row muted">
            after
            <input
              type="number"
              min="1"
              max="120"
              style="width: 70px"
              aria-label="Minutes before the mouse sleeps"
              value={perf.sleepAfter}
              onchange={(e) => {
                perf.sleepAfter = Math.min(120, Math.max(1, Math.round(Number(e.currentTarget.value) || 1)));
                app.touch();
              }}
            />
            min
          </label>
        {/if}
      </div>
    </div>
  </div>
</section>

<style>
  .head {
    display: grid;
    gap: 4px;
    margin-bottom: 26px;
  }

  .head .muted {
    max-width: 58ch;
  }

  .rail {
    position: relative;
    height: 40px;
    margin: 0 10px 18px;
    border-bottom: 1px solid var(--edge);
  }

  .tick {
    position: absolute;
    bottom: -22px;
    transform: translateX(-50%);
    font-size: 12px;
    color: var(--dim);
    font-family: var(--font-display);
  }

  .tick::before {
    content: "";
    position: absolute;
    left: 50%;
    top: -6px;
    height: 5px;
    border-left: 1px solid #3a424e;
  }

  /* Each stage is a diamond on a log scale, lit when it's the current one. */
  .marker {
    position: absolute;
    bottom: 9px;
    width: 12px;
    height: 12px;
    background: var(--groove);
    border: 2px solid var(--c);
    transform: translateX(-50%) rotate(45deg);
    transition: left 80ms;
  }

  .marker.active {
    background: var(--c);
    box-shadow: 0 0 10px var(--c);
  }

  .stages {
    --cut: 12px;
    list-style: none;
    margin: 30px 0 14px;
    padding: 6px;
    display: grid;
    gap: 4px;
    background: var(--groove);
    clip-path: polygon(var(--cut) 0, 100% 0, 100% calc(100% - var(--cut)), calc(100% - var(--cut)) 100%, 0 100%, 0 var(--cut));
  }

  .stages li {
    --cut: 8px;
    display: grid;
    grid-template-columns: 22px 64px minmax(0, 1fr) 104px 112px 38px 76px;
    grid-template-areas: "sw n slide num cur on rm";
    align-items: center;
    gap: 6px 12px;
    padding: 8px 10px;
    position: relative;
  }

  .stages li.active {
    background: var(--housing);
    clip-path: polygon(var(--cut) 0, 100% 0, 100% calc(100% - var(--cut)), calc(100% - var(--cut)) 100%, 0 100%, 0 var(--cut));
    box-shadow: inset 2px 0 0 var(--c);
  }

  .stages li.off > :not(.switch):not(.btn) {
    opacity: 0.4;
  }

  .stages .n {
    color: var(--etch);
    font-size: var(--t-sm);
  }

  .stages li.active .n {
    color: var(--frost);
  }

  .swatch {
    grid-area: sw;
  }

  .stages .n {
    grid-area: n;
  }

  .stages li > button:first-of-type {
    grid-area: cur;
  }

  .stages li > .switch {
    grid-area: on;
  }

  .stages li > button:last-of-type {
    grid-area: rm;
  }

  .slide {
    grid-area: slide;
    width: 100%;
  }

  .stages .slide::-webkit-slider-runnable-track {
    background: linear-gradient(to right, var(--c) var(--fill, 50%), var(--edge) var(--fill, 50%));
  }

  .stages .slide::-moz-range-progress {
    background: var(--c);
  }

  .num {
    grid-area: num;
    width: 104px;
    text-align: right;
    font-size: 20px;
    font-weight: 500;
    padding: 4px 10px;
  }

  .stages li.active .num {
    text-shadow: 0 0 14px color-mix(in oklab, var(--c) 50%, transparent);
  }

  .swatch {
    appearance: none;
    width: 18px;
    height: 18px;
    border: 0;
    padding: 0;
    background: none;
    cursor: pointer;
    clip-path: polygon(5px 0, 100% 0, 100% calc(100% - 5px), calc(100% - 5px) 100%, 0 100%, 0 5px);
  }

  .swatch:focus-visible {
    box-shadow: none;
    outline: 2px solid var(--frost);
    outline-offset: -2px;
  }

  .swatch::-webkit-color-swatch-wrapper {
    padding: 0;
  }

  .swatch::-webkit-color-swatch {
    border: 0;
  }

  .swatch::-moz-color-swatch {
    border: 0;
  }

  .fields {
    margin-top: 36px;
  }

  /* Narrow windows: the slider gets its own line under the numbers. */
  @container (max-width: 640px) {
    .stages li {
      grid-template-columns: 22px 64px 1fr 104px 112px 38px 76px;
      grid-template-areas:
        "sw n . num cur on rm"
        "slide slide slide slide slide slide slide";
    }
  }
</style>
