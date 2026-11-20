<script lang="ts">
  import type { DeckKey } from "../lib/types";

  let { k }: { k: DeckKey | null } = $props();
</script>

{#if k}
  <span class="face" style:--c={k.color}>
    <span class="glyph">{k.glyph || k.label.slice(0, 2)}</span>
    <span class="label">{k.label}</span>
  </span>
{/if}

<style>
  .face {
    position: absolute;
    inset: 0;
    display: grid;
    grid-template-rows: 1fr auto;
    justify-items: center;
    align-items: center;
    padding: 10px 8px 9px;
    border-radius: inherit;
    background: radial-gradient(120% 90% at 50% 0%, color-mix(in oklab, var(--c) 20%, transparent), transparent 70%);
    box-shadow: inset 0 -3px 0 color-mix(in oklab, var(--c) 80%, transparent);
  }

  .glyph {
    font-size: 1.75rem;
    line-height: 1;
    color: var(--c);
  }

  .label {
    font-size: var(--t-sm);
    color: var(--frost);
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
