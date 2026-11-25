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
  const off = $derived(lighting.effect === "off");
  const glowOpacity = $derived(off ? 0 : 0.25 + (lighting.brightness / 100) * 0.75);

  // Traced from top-down photos of a Nightsword v2 (viewBox 240 × 400, front at the top).
  const BODY =
    "M62 42 C63 31 71 27 84 27 C120 25 170 25 200 29 C214 31 219 42 220 58 C223 110 230 170 233 225 C236 275 230 310 214 334 C200 356 180 371 160 372 C135 373 100 362 68 340 C38 320 12 300 8 268 C7 230 12 190 24 162 C30 150 40 143 54 140 C60 138 62 132 62 122 C62 100 61 70 62 42 Z";

  type Spot =
    | { id: string; kind: "zone"; d: string }
    | { id: string; kind: "key"; rect: [number, number, number, number, number]; rotate?: string }
    | { id: string; kind: "tilt"; d: string };

  // Clickable parts, in the order Tab walks through them.
  const spots: Spot[] = [
    { id: "left", kind: "zone", d: "M74 30 L129 28 L129 140 C110 139 88 140 70 141 Z" },
    { id: "right", kind: "zone", d: "M147 28 L200 29 C214 31 219 42 220 58 C221 90 221 120 221 145 C200 141 170 139 147 139 Z" },
    { id: "middle", kind: "key", rect: [131, 45, 15, 51, 7] },
    { id: "tiltLeft", kind: "tilt", d: "M127 62 L120 70 L127 78 Z" },
    { id: "tiltRight", kind: "tilt", d: "M149 62 L156 70 L149 78 Z" },
    { id: "profile", kind: "key", rect: [133, 106, 10, 24, 3] },
    { id: "dpiUp", kind: "key", rect: [110, 52, 11, 22, 4] },
    { id: "dpiDown", kind: "key", rect: [110, 78, 11, 22, 4] },
    { id: "forward", kind: "key", rect: [63, 44, 8, 36, 4] },
    { id: "back", kind: "key", rect: [63, 84, 8, 36, 4] },
    { id: "streamDeck", kind: "key", rect: [58, 162, 9, 36, 4.5], rotate: "rotate(8 62 180)" },
  ];

  const RIBS = [51, 56, 61, 66, 71, 76, 81, 86, 91];

  function activate(id: string) {
    onselect?.(id);
  }
</script>

<div
  class="mouse"
  class:off
  class:breathing={lighting.effect === "colorPulse"}
  class:rainbow={lighting.effect === "rainbow" || lighting.effect === "horizon" || lighting.effect === "colorShift"}
  class:shift={lighting.effect === "watercolor"}
  style:--glow={lighting.color}
  style:--glow2={lighting.color2}
  style:--dur={duration}
  style:--dpi={dpiColor}
  style:--spill={glowOpacity}
>
  <div class="spill a" aria-hidden="true"></div>
  <div class="spill b" aria-hidden="true"></div>

  <svg viewBox="0 0 240 400" role="group" aria-label="Nightsword v2, top view">
    <defs>
      <clipPath id="md-body"><path d={BODY} /></clipPath>
      <filter id="md-lit" x="-100%" y="-100%" width="300%" height="300%">
        <feGaussianBlur stdDeviation="2.5" result="b" />
        <feMerge><feMergeNode in="b" /><feMergeNode in="SourceGraphic" /></feMerge>
      </filter>
      <filter id="md-soft" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="6" /></filter>
      <linearGradient id="md-shell" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color="#2a303a" /><stop offset="0.55" stop-color="#272d36" /><stop offset="1" stop-color="#1f242b" />
      </linearGradient>
      <radialGradient id="md-dome" cx="0.6" cy="0.62" r="0.5">
        <stop offset="0" stop-color="#fff" stop-opacity="0.09" /><stop offset="1" stop-color="#fff" stop-opacity="0" />
      </radialGradient>
      <linearGradient id="md-edge" x1="0" y1="0" x2="1" y2="0">
        <stop offset="0" stop-color="#000" stop-opacity="0.5" /><stop offset="0.22" stop-color="#000" stop-opacity="0" />
        <stop offset="0.8" stop-color="#000" stop-opacity="0" /><stop offset="1" stop-color="#000" stop-opacity="0.55" />
      </linearGradient>
      <pattern id="md-grip" width="3.2" height="3.2" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
        <rect width="3.2" height="3.2" fill="#1b1f25" /><rect width="1.1" height="3.2" fill="#14171c" />
      </pattern>
      <linearGradient id="md-wheel" x1="0" y1="0" x2="1" y2="0">
        <stop offset="0" stop-color="#15181d" /><stop offset="0.5" stop-color="#4a525e" /><stop offset="1" stop-color="#15181d" />
      </linearGradient>
      <linearGradient id="md-key" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color="#3a414c" /><stop offset="1" stop-color="#22272e" />
      </linearGradient>
      <linearGradient id="md-sidekey" x1="0" y1="0" x2="1" y2="0">
        <stop offset="0" stop-color="#1e2228" /><stop offset="1" stop-color="#3a414c" />
      </linearGradient>
    </defs>

    <!-- Shell -->
    <path d={BODY} fill="#000" opacity="0.7" transform="translate(3 9)" filter="url(#md-soft)" />
    <path d={BODY} fill="url(#md-shell)" />
    <g clip-path="url(#md-body)">
      <path d="M214 64 C219 120 225 180 227 230 C229 280 226 314 214 338 L240 380 L240 40 Z" fill="url(#md-grip)" />
      <path d="M0 0 L74 0 L74 30 C72 70 72 110 70 140 L0 140 Z" fill="#000" opacity="0.18" />
      <ellipse cx="150" cy="255" rx="46" ry="80" fill="#fff" opacity="0.05" filter="url(#md-soft)" />
      <path d="M62 146 C110 140 180 140 230 149 L230 128 L62 128 Z" fill="#000" opacity="0.12" />
    </g>
    <path d={BODY} fill="url(#md-dome)" />
    <path d={BODY} fill="url(#md-edge)" />

    <!-- Wheel channel, seams and creases -->
    <path d="M130 27 L146 27 L146 143 L130 143 Z" fill="#171a1f" />
    <g class="lines">
      <line x1="129.5" y1="27" x2="129.5" y2="143" class="dark" />
      <line x1="146.5" y1="27" x2="146.5" y2="143" class="dark" />
      <line x1="128" y1="30" x2="128" y2="142" class="catch" />
      <line x1="148" y1="30" x2="148" y2="142" class="catch" />
      <path d="M66 142 C110 137 180 137 221 145" class="dark" stroke-width="2.2" />
      <path d="M66 144.5 C110 139.5 180 139.5 221 147.5" class="catch" />
      <path d="M74 30 C72 70 72 110 70 140" class="dark" />
      <path d="M75.5 32 C73.5 70 73.5 110 71.5 138" class="catch" />
      <path d="M66 146 C50 180 42 225 48 270 C52 300 66 326 90 344" class="dark" stroke-width="1.2" stroke-opacity="0.6" />
      <path d="M214 64 C219 120 225 180 227 230 C229 280 224 312 208 332" class="dark" />
      <path d="M212 66 C217 120 223 180 225 230 C227 280 222 311 206 330" class="catch" />
    </g>

    <!-- A small round key the photos show on the thumb rest; Nightdeck doesn't know what it does. -->
    <circle cx="50" cy="152" r="6" fill="url(#md-key)" stroke="#0e1013" />

    <g class="lit">
      <rect x="129.5" y="43" width="17" height="55" rx="8.5" class="wheel-light" filter="url(#md-lit)" />
      <path d="M140 292 l13 13 l-13 13 l-13 -13 Z" class="logo" filter="url(#md-lit)" />
    </g>
    <path d="M140 299 l6 6 l-6 6 l-6 -6 Z" fill="#242a33" />

    {#each spots as s (s.id)}
      {@const isSel = selected === s.id}
      {#if s.kind === "zone" || s.kind === "tilt"}
        <path
          d={s.d}
          class="spot {s.kind}"
          class:sel={isSel}
          clip-path={s.kind === "zone" ? "url(#md-body)" : undefined}
          role="button"
          tabindex={onselect ? 0 : -1}
          aria-label={name(s.id)}
          aria-pressed={isSel}
          onclick={() => activate(s.id)}
          onkeydown={(e) => (e.key === "Enter" || e.key === " ") && activate(s.id)}
        ><title>{name(s.id)}</title></path>
      {:else}
        <rect
          x={s.rect[0]}
          y={s.rect[1]}
          width={s.rect[2]}
          height={s.rect[3]}
          rx={s.rect[4]}
          transform={s.rotate}
          class="spot key {s.id}"
          class:sel={isSel}
          filter={s.id === "profile" ? "url(#md-lit)" : undefined}
          role="button"
          tabindex={onselect ? 0 : -1}
          aria-label={name(s.id)}
          aria-pressed={isSel}
          onclick={() => activate(s.id)}
          onkeydown={(e) => (e.key === "Enter" || e.key === " ") && activate(s.id)}
        ><title>{name(s.id)}</title></rect>
      {/if}
    {/each}

    <!-- Wheel ribs sit on top of the wheel key and let clicks through. -->
    {#each RIBS as y (y)}
      <line x1="133.5" x2="142.5" y1={y} y2={y} class="rib" />
    {/each}

    <path d={BODY} class="rim lit" />
  </svg>
</div>

<style>
  .mouse {
    position: relative;
    height: 100%;
    max-height: 440px;
    aspect-ratio: 240 / 400;
    max-width: 100%;
  }

  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    overflow: visible;
  }

  .spill {
    position: absolute;
    inset: -10% -20%;
    opacity: calc(var(--spill) * 0.7);
    background: radial-gradient(closest-side, color-mix(in oklab, var(--glow) 60%, transparent), transparent 85%);
    pointer-events: none;
  }

  .spill.b {
    background: radial-gradient(closest-side, color-mix(in oklab, var(--glow2) 60%, transparent), transparent 85%);
    opacity: 0;
  }

  .lines .dark {
    fill: none;
    stroke: #0e1013;
    stroke-width: 1.6;
  }

  .lines .catch {
    fill: none;
    stroke: #fff;
    stroke-opacity: 0.06;
  }

  .wheel-light {
    fill: var(--glow);
  }

  .logo {
    fill: var(--glow);
  }

  .rim {
    fill: none;
    stroke: var(--glow);
    stroke-opacity: 0.55;
    stroke-width: 1;
    pointer-events: none;
  }

  .off .spill,
  .off .lit {
    visibility: hidden;
  }

  .rib {
    stroke: #14171c;
    stroke-width: 1.6;
    stroke-opacity: 0.85;
    pointer-events: none;
  }

  /* ---------- clickable parts ---------- */

  .spot {
    cursor: pointer;
    transition: fill 120ms;
    outline: none;
  }

  .spot.zone {
    fill: #fff;
    fill-opacity: 0;
  }

  .spot.zone:hover {
    fill-opacity: 0.04;
  }

  .spot.zone.sel {
    fill: var(--accent);
    fill-opacity: 0.22;
  }

  .spot.key {
    fill: url(#md-key);
    stroke: #0e1013;
  }

  .spot.forward,
  .spot.back,
  .spot.streamDeck {
    fill: url(#md-sidekey);
  }

  .spot.middle {
    fill: url(#md-wheel);
  }

  .spot.profile {
    fill: var(--dpi);
    stroke: none;
  }

  .spot.tilt {
    fill: #3a414c;
  }

  .spot.key:hover,
  .spot.tilt:hover {
    fill: #4a525e;
  }

  .spot.key.sel,
  .spot.tilt.sel {
    fill: var(--accent);
  }

  .spot.profile.sel {
    stroke: var(--frost);
    stroke-width: 1.5;
  }

  .spot:focus-visible {
    stroke: var(--accent);
    stroke-width: 2.5;
  }

  .spot.zone:focus-visible {
    fill: var(--accent);
    fill-opacity: 0.12;
  }

  /* ---------- effects ---------- */

  .breathing .spill.a,
  .breathing .lit {
    animation: breathe var(--dur) ease-in-out infinite;
  }

  .rainbow .spill,
  .rainbow .lit {
    animation: hue var(--dur) linear infinite;
  }

  .shift .spill.a {
    animation: fadeA var(--dur) ease-in-out infinite;
  }

  .shift .spill.b {
    animation: fadeB var(--dur) ease-in-out infinite;
  }

  @keyframes breathe {
    50% {
      opacity: 0.1;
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
      opacity: calc(var(--spill) * 0.7);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .spill,
    .lit {
      animation: none !important;
    }
  }
</style>
