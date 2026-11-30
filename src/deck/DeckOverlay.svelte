<script lang="ts">
  import DeckKeyFace from "../components/DeckKeyFace.svelte";
  import Segmented from "../components/Segmented.svelte";
  import { api, inTauri, on } from "../lib/api";
  import { accentFrom } from "../lib/mouse";
  import type { Profile } from "../lib/types";

  let profile = $state<Profile | null>(null);
  let pageIndex = $state(0);
  let focusIndex = $state(0);
  let error = $state("");
  let keyEls: HTMLButtonElement[] = $state([]);

  const deck = $derived(profile?.deck);
  const page = $derived(deck?.pages[Math.min(pageIndex, deck.pages.length - 1)]);
  const accent = $derived(profile ? accentFrom(profile.lighting.color).accent : undefined);

  async function load(attempt = 0) {
    let snap;
    try {
      snap = await api.snapshot();
    } catch {
      // The backend may still be starting.
      if (attempt < 20) setTimeout(() => load(attempt + 1), 250);
      return;
    }
    profile = snap.store.profiles.find((p) => p.id === snap.store.activeProfile) ?? snap.store.profiles[0];
    error = "";
    focusIndex = Math.max(0, page?.keys.findIndex(Boolean) ?? 0);
    requestAnimationFrame(() => keyEls[focusIndex]?.focus());
  }

  load();
  on("deck-opened", () => load());
  on("profile-changed", () => load());

  if (inTauri) {
    // Clicking anywhere else closes the deck.
    window.addEventListener("blur", () => api.hideDeck());
  }

  async function press(i: number) {
    if (!page?.keys[i]) return;
    try {
      await api.pressDeckKey(pageIndex, i);
    } catch (e) {
      error = String(e);
      // The deck was hidden before running the action; bring it back to show the error.
      api.toggleDeck();
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (!deck || !page) return;
    const n = page.keys.length;
    const move = (d: number) => {
      e.preventDefault();
      focusIndex = (focusIndex + d + n) % n;
      keyEls[focusIndex]?.focus();
    };
    switch (e.key) {
      case "Escape":
        api.hideDeck();
        break;
      case "ArrowRight":
        move(1);
        break;
      case "ArrowLeft":
        move(-1);
        break;
      case "ArrowDown":
        move(deck.cols);
        break;
      case "ArrowUp":
        move(-deck.cols);
        break;
      case "Tab":
        if (deck.pages.length > 1) {
          e.preventDefault();
          pageIndex = (pageIndex + (e.shiftKey ? -1 : 1) + deck.pages.length) % deck.pages.length;
        }
        break;
      default:
        if (/^[1-9]$/.test(e.key)) press(Number(e.key) - 1);
    }
  }
</script>

<svelte:window {onkeydown} />

{#if deck && page && profile}
  <div class="panel" style:--accent={accent}>
    <div class="inner">
      <header>
        <span class="mark" aria-hidden="true"></span>
        <span class="name display">{profile.name}</span>
        {#if deck.pages.length > 1}
          <Segmented
            label="Pages"
            options={deck.pages.map((p, i) => ({ value: i, label: p.name }))}
            value={pageIndex}
            onchange={(v) => (pageIndex = v)}
          />
        {/if}
        <span class="esc">1–9 press a key. Esc or a click outside closes.</span>
      </header>

      <div class="grid" style:--cols={deck.cols}>
        {#each page.keys as k, i (i)}
          <button
            type="button"
            class="keycap"
            class:empty={!k}
            disabled={!k}
            tabindex={k ? 0 : -1}
            aria-label={k?.label ?? "Empty"}
            bind:this={keyEls[i]}
            onfocus={() => (focusIndex = i)}
            onclick={() => press(i)}
          >
            <DeckKeyFace {k} />
            {#if k && i < 9}<span class="num" aria-hidden="true">{i + 1}</span>{/if}
          </button>
        {/each}
      </div>

      {#if error}<p class="err">{error}</p>{/if}
    </div>
  </div>
{/if}

<style>
  :global(html.deck-window),
  :global(html.deck-window body) {
    background: transparent;
    overflow: hidden;
  }

  /* A chamfered housing: the outer layer is the edge line, the inner one the
     panel, cut slightly smaller so the edge shows along the bevels too. */
  .panel {
    --cut: 18px;
    position: fixed;
    inset: 8px;
    padding: 1px;
    background: color-mix(in oklab, var(--accent) 22%, var(--edge));
    clip-path: polygon(var(--cut) 0, 100% 0, 100% calc(100% - var(--cut)), calc(100% - var(--cut)) 100%, 0 100%, 0 var(--cut));
    animation: open 140ms ease-out;
  }

  .inner {
    --cut: 17.5px;
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 12px 16px 16px;
    background:
      radial-gradient(90% 60% at 50% 0%, color-mix(in oklab, var(--accent) 7%, transparent), transparent 70%),
      rgb(27 32 40 / 0.97);
    clip-path: polygon(var(--cut) 0, 100% 0, 100% calc(100% - var(--cut)), calc(100% - var(--cut)) 100%, 0 100%, 0 var(--cut));
  }

  header {
    display: flex;
    align-items: center;
    gap: 14px;
    min-height: 34px;
  }

  /* Nightdeck's diamond, lit in the accent. */
  .mark {
    width: 9px;
    height: 9px;
    background: var(--accent);
    transform: rotate(45deg);
    box-shadow: 0 0 10px color-mix(in oklab, var(--accent) 60%, transparent);
  }

  .name {
    font-size: var(--t-lg);
    font-weight: 600;
  }

  .esc {
    margin-left: auto;
    color: var(--dim);
    font-size: var(--t-sm);
  }

  /* The keys sit in a recessed groove, like the segmented controls. */
  .grid {
    --cut: 12px;
    flex: 1;
    display: grid;
    grid-template-columns: repeat(var(--cols), minmax(0, 1fr));
    grid-auto-rows: 1fr;
    gap: 8px;
    padding: 8px;
    background: var(--groove);
    clip-path: polygon(var(--cut) 0, 100% 0, 100% calc(100% - var(--cut)), calc(100% - var(--cut)) 100%, 0 100%, 0 var(--cut));
  }

  .err {
    margin: 0;
    color: var(--danger);
    font-size: var(--t-sm);
  }

  @keyframes open {
    from {
      opacity: 0;
      transform: scale(0.98);
    }
  }
</style>
