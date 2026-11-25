<script lang="ts">
  interface Props {
    dpi: number | null;
    stageIndex: number;
    stageCount: number;
    stageColor: string;
    pollingHz: number;
    battery: { percent: number; charging: boolean } | null;
  }

  let { dpi, stageIndex, stageCount, stageColor, pollingHz, battery }: Props = $props();

  const cells = $derived(battery ? Math.ceil(battery.percent / 20) : 0);
  const low = $derived(!!battery && battery.percent <= 15);
</script>

<div class="cluster" style:--stage={stageColor}>
  <div class="gauge dpi">
    <span class="value display">{dpi ?? "–"}<small>dpi</small></span>
    <span class="what">Stage {stageIndex + 1} of {stageCount}</span>
    <div class="pips" aria-hidden="true">
      {#each { length: stageCount } as _, i (i)}
        <span class:on={i === stageIndex}></span>
      {/each}
    </div>
  </div>
  <div class="gauge">
    <span class="value display">{pollingHz}<small>Hz</small></span>
    <span class="what">Polling</span>
  </div>
  <div class="gauge">
    {#if battery}
      <span class="value display" class:low>{battery.percent}<small>%</small></span>
      <span class="what">Battery{battery.charging ? ", charging" : ""}</span>
      <div class="cells" class:low aria-hidden="true">
        {#each { length: 5 } as _, i (i)}
          <span class:on={i < cells}></span>
        {/each}
      </div>
    {:else}
      <span class="value display">–</span>
      <span class="what">Battery</span>
    {/if}
  </div>
</div>

<style>
  .cluster {
    --cut: 14px;
    background: var(--groove);
    display: grid;
    grid-template-columns: 1.5fr 1.2fr 1fr;
    white-space: nowrap;
    box-shadow:
      inset 0 1px 0 #0a0d11,
      inset 0 -1px 0 var(--edge);
    clip-path: polygon(var(--cut) 0, 100% 0, 100% calc(100% - var(--cut)), calc(100% - var(--cut)) 100%, 0 100%, 0 var(--cut));
  }

  .gauge {
    padding: 16px 14px 14px;
    display: grid;
    gap: 2px;
    align-content: start;
    min-width: 0;
  }

  .gauge + .gauge {
    border-left: 1px solid #1c222a;
  }

  .value {
    font-size: clamp(26px, 2.9vw, 38px);
    font-weight: 500;
    line-height: 1;
    letter-spacing: -0.01em;
  }

  .value small {
    font-size: 15px;
    color: var(--etch);
    margin-left: 4px;
    letter-spacing: 0;
  }

  .value.low {
    color: var(--danger);
  }

  .what {
    color: var(--etch);
    font-size: var(--t-sm);
  }

  .dpi .value {
    text-shadow: 0 0 18px color-mix(in oklab, var(--stage) 45%, transparent);
  }

  .pips,
  .cells {
    display: flex;
    gap: 4px;
    margin-top: 6px;
  }

  .pips span {
    width: 18px;
    height: 4px;
    background: #252c35;
  }

  .pips span.on {
    background: var(--stage);
    box-shadow: 0 0 6px var(--stage);
  }

  .cells {
    gap: 3px;
  }

  .cells span {
    width: 9px;
    height: 10px;
    background: #252c35;
  }

  .cells span.on {
    background: var(--frost);
  }

  .cells.low span.on {
    background: var(--danger);
  }
</style>
