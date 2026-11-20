<script lang="ts">
  import { BUTTONS } from "../lib/mouse";
  import type { Lighting } from "../lib/types";

  interface Props {
    lighting: Lighting;
    dpiColor: string;
    selected?: string | null;
    onselect?: (id: string) => void;
  }

  let { lighting, dpiColor, selected = null, onselect }: Props = $props();

  const name = (id: string) => BUTTONS.find((b) => b.id === id)?.name ?? id;

  // Breathing / shifting speed: 0 → slow (9 s), 100 → fast (1.5 s)
  const duration = $derived(`${(9 - lighting.speed * 0.075).toFixed(2)}s`);
  const glowOpacity = $derived(lighting.effect === "off" ? 0 : 0.25 + (lighting.brightness / 100) * 0.75);

  const BODY =
    "M70 40 C90 15 170 12 192 40 C212 70 218 140 214 210 C210 280 196 340 150 362 C120 374 90 368 72 350 C58 336 52 316 40 300 C22 280 20 250 34 236 C48 224 56 210 56 180 C56 120 52 70 70 40 Z";

  type Spot = { id: string; d?: string; rect?: [number, number, number, number, number]; circle?: [number, number, number] };

  const spots: Spot[] = [
    { id: "left", d: "M70 40 C85 20 112 14 127 15 L127 150 C100 151 74 155 58 160 C56 110 56 70 70 40 Z" },
    { id: "right", d: "M133 15 C160 15 182 22 192 40 C204 62 210 110 211 150 C185 152 155 150 133 150 Z" },
    { id: "middle", rect: [121, 50, 18, 52, 9] },
    { id: "tiltLeft", d: "M114 66 L104 76 L114 86 Z" },
    { id: "tiltRight", d: "M146 66 L156 76 L146 86 Z" },
    { id: "profile", rect: [122, 112, 16, 24, 5] },
    { id: "dpiUp", rect: [97, 58, 13, 20, 5] },
    { id: "dpiDown", rect: [97, 82, 13, 20, 5] },
    { id: "forward", rect: [44, 168, 13, 28, 5] },
    { id: "back", rect: [44, 200, 13, 28, 5] },
    { id: "streamDeck", circle: [48, 268, 12] },
  ];

  function activate(id: string) {
    onselect?.(id);
  }
</script>

<svg
  viewBox="0 0 240 390"
  class="mouse"
  class:breathing={lighting.effect === "colorPulse"}
  class:rainbow={lighting.effect === "rainbow" || lighting.effect === "horizon" || lighting.effect === "colorShift"}
  class:shift={lighting.effect === "watercolor"}
  style:--glow={lighting.color}
  style:--glow2={lighting.color2}
  style:--dur={duration}
  role="group"
  aria-label="Nightsword v2, top view"
>
  <defs>
    <filter id="soft" x="-40%" y="-40%" width="180%" height="180%">
      <feGaussianBlur stdDeviation="9" />
    </filter>
  </defs>

  <!-- Lighting glow -->
  <g class="glow" opacity={glowOpacity}>
    <path d={BODY} class="halo a" filter="url(#soft)" />
    <path d={BODY} class="halo b" filter="url(#soft)" />
  </g>

  <path d={BODY} class="body" />
  <path d={BODY} class="rim" />
  <!-- Logo zone -->
  <path d="M138 286 l12 -20 l12 20 l-12 8 Z" class="logo" opacity={glowOpacity} />

  {#each spots as s (s.id)}
    {@const isSel = selected === s.id}
    {#if s.d}
      <path
        d={s.d}
        class="spot"
        class:sel={isSel}
        role="button"
        tabindex={onselect ? 0 : -1}
        aria-label={name(s.id)}
        aria-pressed={isSel}
        onclick={() => activate(s.id)}
        onkeydown={(e) => (e.key === "Enter" || e.key === " ") && activate(s.id)}
      ><title>{name(s.id)}</title></path>
    {:else if s.rect}
      <rect
        x={s.rect[0]}
        y={s.rect[1]}
        width={s.rect[2]}
        height={s.rect[3]}
        rx={s.rect[4]}
        class="spot key"
        class:sel={isSel}
        class:dpi={s.id === "profile"}
        style:--dpi={dpiColor}
        role="button"
        tabindex={onselect ? 0 : -1}
        aria-label={name(s.id)}
        aria-pressed={isSel}
        onclick={() => activate(s.id)}
        onkeydown={(e) => (e.key === "Enter" || e.key === " ") && activate(s.id)}
      ><title>{name(s.id)}</title></rect>
    {:else if s.circle}
      <g
        class="spot-group"
        role="button"
        tabindex={onselect ? 0 : -1}
        aria-label={name(s.id)}
        aria-pressed={isSel}
        onclick={() => activate(s.id)}
        onkeydown={(e) => (e.key === "Enter" || e.key === " ") && activate(s.id)}
      >
        <title>{name(s.id)}</title>
        <circle cx={s.circle[0]} cy={s.circle[1]} r={s.circle[2]} class="spot key sd" class:sel={isSel} />
        <!-- 2×2 key glyph -->
        {#each [[-4, -4], [1, -4], [-4, 1], [1, 1]] as [dx, dy]}
          <rect x={s.circle[0] + dx} y={s.circle[1] + dy} width="3.2" height="3.2" rx="0.8" class="sd-glyph" />
        {/each}
      </g>
    {/if}
  {/each}

  <!-- Seam between the main buttons -->
  <line x1="130" y1="14" x2="130" y2="48" class="seam" />
  <line x1="130" y1="104" x2="130" y2="110" class="seam" />
</svg>

<style>
  .mouse {
    width: 100%;
    max-width: 210px;
    height: auto;
    overflow: visible;
    display: block;
  }

  .halo {
    fill: none;
    stroke-width: 14;
  }

  .halo.a {
    stroke: var(--glow);
  }

  .halo.b {
    stroke: var(--glow2);
    opacity: 0;
  }

  .body {
    fill: #2b313a;
  }

  .rim {
    fill: none;
    stroke: var(--glow);
    stroke-opacity: 0.55;
    stroke-width: 1.2;
  }

  .logo {
    fill: var(--glow);
  }

  .seam {
    stroke: var(--basalt);
    stroke-width: 2;
  }

  .spot {
    fill: #333a45;
    stroke: var(--basalt);
    stroke-width: 1.5;
    cursor: pointer;
    transition: fill 120ms;
  }

  .spot:hover,
  .spot-group:hover .spot {
    fill: #3f4754;
  }

  .spot.sel {
    fill: var(--accent);
  }

  .spot.dpi:not(.sel) {
    fill: color-mix(in oklab, var(--dpi) 70%, #333a45);
  }

  .spot-group {
    cursor: pointer;
  }

  .spot-group:focus-visible,
  .spot:focus-visible {
    outline: none;
  }

  .spot:focus-visible,
  .spot-group:focus-visible .spot {
    stroke: var(--accent);
    stroke-width: 2.5;
  }

  .sd-glyph {
    fill: var(--fog);
    pointer-events: none;
  }

  .spot.sel + .sd-glyph,
  .spot-group[aria-pressed="true"] .sd-glyph {
    fill: var(--on-accent);
  }

  .breathing .glow {
    animation: breathe var(--dur) ease-in-out infinite;
  }

  .rainbow .glow,
  .rainbow .logo,
  .rainbow .rim {
    animation: hue var(--dur) linear infinite;
  }

  .shift .halo.a {
    animation: fadeA var(--dur) ease-in-out infinite;
  }

  .shift .halo.b {
    animation: fadeB var(--dur) ease-in-out infinite;
  }

  @keyframes breathe {
    50% {
      opacity: 0.08;
    }
  }

  @keyframes hue {
    to {
      filter: hue-rotate(360deg);
    }
  }

  @keyframes fadeA {
    50% {
      opacity: 0;
    }
  }

  @keyframes fadeB {
    50% {
      opacity: 1;
    }
  }
</style>
