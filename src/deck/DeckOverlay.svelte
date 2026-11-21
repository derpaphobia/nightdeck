<script lang="ts">
  import DeckKeyFace from "../components/DeckKeyFace.svelte";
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
    <header>
      <span class="name">{profile.name}</span>
      {#if deck.pages.length > 1}
        <nav class="pages" aria-label="Pages">
          {#each deck.pages as p, i}
            <button type="button" aria-current={i === pageIndex ? "page" : undefined} onclick={() => (pageIndex = i)}>{p.name}</button>
          {/each}
        </nav>
      {/if}
      <span class="esc"><kbd>Esc</kbd> to close</span>
    </header>

    <div class="grid" style:--cols={deck.cols}>
      {#each page.keys as k, i (i)}
        <button
          type="button"
          class="key"
          class:empty={!k}
          disabled={!k}
          tabindex={k ? 0 : -1}
          aria-label={k?.label ?? "Empty"}
          bind:this={keyEls[i]}
          onfocus={() => (focusIndex = i)}
          onclick={() => press(i)}
        >
          <DeckKeyFace {k} />
        </button>
      {/each}
    </div>

    {#if error}<p class="err">{error}</p>{/if}
  </div>
{/if}

<style>
  :global(html.deck-window),
  :global(html.deck-window body) {
    background: transparent;
    overflow: hidden;
  }

  .panel {
    position: fixed;
    inset: 10px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px 18px 18px;
    border-radius: 24px;
    background: rgb(30 34 41 / 0.94);
    border: 1px solid var(--seam);
    backdrop-filter: blur(24px);
    animation: open 140ms ease-out;
  }

  header {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .name {
    font-weight: 600;
  }

  .pages {
    display: flex;
    gap: 2px;
  }

  .pages button {
    border: 0;
    background: transparent;
    color: var(--fog);
    padding: 3px 10px;
    border-radius: 6px;
    cursor: pointer;
  }

  .pages button[aria-current="page"] {
    background: var(--slate-hi);
    color: var(--frost);
  }

  .esc {
    margin-left: auto;
    color: var(--dim);
    font-size: var(--t-sm);
  }

  .grid {
    flex: 1;
    display: grid;
    grid-template-columns: repeat(var(--cols), minmax(0, 1fr));
    grid-auto-rows: 1fr;
    gap: 10px;
  }

  .key {
    position: relative;
    border-radius: var(--r-key);
    border: 1px solid var(--seam);
    background: var(--slate-hi);
    cursor: pointer;
    padding: 0;
    transition: transform 80ms, border-color 80ms;
  }

  .key:hover,
  .key:focus-visible {
    border-color: var(--accent);
    outline: none;
  }

  .key:active {
    transform: scale(0.96);
  }

  .key.empty {
    background: transparent;
    border-style: dashed;
    border-color: color-mix(in oklab, var(--seam) 60%, transparent);
    cursor: default;
  }

  .err {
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
