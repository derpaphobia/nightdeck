<script lang="ts">
  import ActionEditor from "../components/ActionEditor.svelte";
  import DeckKeyFace from "../components/DeckKeyFace.svelte";
  import { api } from "../lib/api";
  import { describeAction } from "../lib/mouse";
  import { app } from "../lib/state.svelte";
  import type { DeckKey } from "../lib/types";

  const deck = $derived(app.profile!.deck);
  let pageIndex = $state(0);
  let selected = $state<number | null>(0);
  let dragFrom = $state<number | null>(null);
  let testError = $state("");

  const page = $derived(deck.pages[Math.min(pageIndex, deck.pages.length - 1)]);
  const key = $derived(selected === null ? null : page.keys[selected]);
  const shortcut = $derived(app.store!.settings.deckShortcut);

  function resize(cols: number, rows: number) {
    const n = cols * rows;
    for (const p of deck.pages) {
      // Keep keys in their row/column where they still fit.
      const next: (DeckKey | null)[] = Array(n).fill(null);
      p.keys.forEach((k, i) => {
        const r = Math.floor(i / deck.cols);
        const c = i % deck.cols;
        if (k && r < rows && c < cols) next[r * cols + c] = k;
      });
      p.keys = next;
    }
    deck.cols = cols;
    deck.rows = rows;
    if (selected !== null && selected >= n) selected = null;
    app.touch();
  }

  function fill(i: number) {
    page.keys[i] = { label: "New key", glyph: "★", color: "#3fa7ff", action: { type: "none" } };
    selected = i;
    app.touch();
  }

  function swap(a: number, b: number) {
    const k = page.keys;
    [k[a], k[b]] = [k[b], k[a]];
    selected = b;
    app.touch();
  }

  function addPage() {
    deck.pages.push({ name: `Page ${deck.pages.length + 1}`, keys: Array(deck.cols * deck.rows).fill(null) });
    pageIndex = deck.pages.length - 1;
    selected = null;
    app.touch();
  }

  function removePage() {
    deck.pages.splice(pageIndex, 1);
    pageIndex = Math.max(0, pageIndex - 1);
    selected = null;
    app.touch();
  }

  async function test() {
    if (!key) return;
    testError = "";
    try {
      await api.runAction($state.snapshot(key.action));
    } catch (e) {
      testError = String(e);
    }
  }
</script>

<section>
  <header class="head">
    <div>
      <h2>Deck</h2>
      <p class="muted">
        Your own Stream Deck. The Stream Deck button opens it, or press
        {#each shortcut.split("+") as k, i}{#if i > 0}+{/if}<kbd>{k}</kbd>{/each}.
      </p>
    </div>
    <button type="button" class="btn" onclick={() => api.toggleDeck()}>Show deck</button>
  </header>

  <div class="bar">
    <div class="seg" role="group" aria-label="Pages">
      {#each deck.pages as p, i}
        <button
          type="button"
          aria-pressed={i === pageIndex}
          onclick={() => {
            pageIndex = i;
            selected = null;
          }}>{p.name}</button
        >
      {/each}
    </div>
    <button type="button" class="btn quiet" onclick={addPage}>Add page</button>
    <span class="spacer"></span>
    <label class="row muted">
      Grid
      <select value={deck.cols} onchange={(e) => resize(Number(e.currentTarget.value), deck.rows)} aria-label="Columns">
        {#each [3, 4, 5, 6, 7, 8] as c}<option value={c}>{c} wide</option>{/each}
      </select>
      <select value={deck.rows} onchange={(e) => resize(deck.cols, Number(e.currentTarget.value))} aria-label="Rows">
        {#each [2, 3, 4] as r}<option value={r}>{r} high</option>{/each}
      </select>
    </label>
  </div>

  <div class="grid" style:--cols={deck.cols}>
    {#each page.keys as k, i (i)}
      <button
        type="button"
        class="key"
        class:empty={!k}
        class:sel={selected === i}
        class:over={dragFrom !== null && dragFrom !== i}
        draggable={!!k}
        aria-label={k ? `${k.label}: ${describeAction(k.action, app.store!.profiles)}` : "Empty key, click to add"}
        onclick={() => (k ? (selected = i) : fill(i))}
        ondragstart={() => (dragFrom = i)}
        ondragend={() => (dragFrom = null)}
        ondragover={(e) => e.preventDefault()}
        ondrop={(e) => {
          e.preventDefault();
          if (dragFrom !== null && dragFrom !== i) swap(dragFrom, i);
          dragFrom = null;
        }}
      >
        {#if k}<DeckKeyFace {k} />{:else}<span class="plus">+</span>{/if}
      </button>
    {/each}
  </div>
  <p class="hint">Drag keys to rearrange them.</p>

  {#if key && selected !== null}
    {@const i = selected}
    <div class="editor">
      <div class="looks">
        <label class="lbl">
          Label
          <input
            value={key.label}
            maxlength="24"
            oninput={(e) => {
              key.label = e.currentTarget.value;
              app.touch();
            }}
          />
        </label>
        <label class="lbl glyph">
          Symbol
          <input
            value={key.glyph}
            maxlength="4"
            oninput={(e) => {
              key.glyph = e.currentTarget.value;
              app.touch();
            }}
          />
        </label>
        <label class="lbl">
          Colour
          <input
            type="color"
            class="color"
            value={key.color}
            oninput={(e) => {
              key.color = e.currentTarget.value;
              app.touch();
            }}
          />
        </label>
      </div>
      <p class="hint">For the symbol, use an emoji or one or two letters. Press Win + . for the emoji picker on Windows.</p>

      <div class="lbl">
        When pressed
        <ActionEditor
          action={key.action}
          profiles={app.store!.profiles}
          onchange={(a) => {
            key.action = a;
            app.touch();
          }}
        />
      </div>

      <div class="row actions">
        <button type="button" class="btn" onclick={test}>Test</button>
        <button
          type="button"
          class="btn quiet danger"
          onclick={() => {
            page.keys[i] = null;
            selected = null;
            app.touch();
          }}>Clear key</button
        >
        {#if testError}<span class="err">{testError}</span>{/if}
      </div>
    </div>
  {/if}

  {#if deck.pages.length > 1}
    <div class="pagefoot">
      <label class="row muted">
        Page name
        <input
          value={page.name}
          oninput={(e) => {
            page.name = e.currentTarget.value;
            app.touch();
          }}
        />
      </label>
      <button type="button" class="btn quiet danger" onclick={removePage}>Delete page</button>
    </div>
  {/if}
</section>

<style>
  .head {
    display: flex;
    justify-content: space-between;
    align-items: start;
    gap: 20px;
    margin-bottom: 24px;
  }

  .head > div {
    display: grid;
    gap: 4px;
  }

  .bar {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 14px;
    flex-wrap: wrap;
  }

  .spacer {
    flex: 1;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(var(--cols), minmax(0, 1fr));
    gap: 10px;
    max-width: calc(var(--cols) * 112px);
    padding: 14px;
    background: var(--groove);
    --cut: 14px;
    clip-path: polygon(var(--cut) 0, 100% 0, 100% calc(100% - var(--cut)), calc(100% - var(--cut)) 100%, 0 100%, 0 var(--cut));
  }

  .key {
    position: relative;
    aspect-ratio: 1;
    border-radius: var(--r-key);
    border: 1px solid var(--seam);
    background: var(--slate-hi);
    cursor: pointer;
    padding: 0;
  }

  .key.empty {
    background: transparent;
    border-style: dashed;
  }

  .key.sel {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent);
  }

  .key.over:hover {
    border-color: var(--fog);
  }

  .plus {
    color: var(--dim);
    font-size: 1.4rem;
  }

  .key.empty:hover .plus {
    color: var(--frost);
  }

  .editor {
    margin-top: 28px;
    padding-top: 22px;
    border-top: 1px solid var(--seam);
    display: grid;
    gap: 16px;
    max-width: 640px;
  }

  .looks {
    display: flex;
    gap: 14px;
    flex-wrap: wrap;
    align-items: end;
  }

  .lbl {
    display: grid;
    gap: 6px;
    color: var(--fog);
    font-size: var(--t-sm);
  }

  .lbl input {
    font-size: var(--t-md);
  }

  .glyph input {
    width: 80px;
    text-align: center;
  }

  .color {
    width: 50px;
    height: 37px;
    padding: 3px;
    border: 1px solid var(--seam);
    border-radius: var(--r-control);
    background: var(--basalt);
  }

  .actions {
    margin-top: 4px;
  }

  .err {
    color: var(--danger);
  }

  .pagefoot {
    margin-top: 28px;
    display: flex;
    gap: 12px;
    align-items: center;
  }
</style>
