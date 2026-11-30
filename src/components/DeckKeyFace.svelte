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
    padding: 12px 8px 12px;
    background: radial-gradient(110% 80% at 50% 0%, color-mix(in oklab, var(--c) 18%, transparent), transparent 70%);
  }

  /* The key's own colour, lit like an LED strip along the bottom edge. */
  .face::after {
    content: "";
    position: absolute;
    left: 22%;
    right: 22%;
    bottom: 5px;
    height: 3px;
    background: var(--c);
    box-shadow: 0 0 10px color-mix(in oklab, var(--c) 70%, transparent);
  }

  .glyph {
    font-size: 1.75rem;
    line-height: 1;
    color: var(--c);
    filter: drop-shadow(0 0 8px color-mix(in oklab, var(--c) 45%, transparent));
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
