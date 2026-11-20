<script lang="ts">
  import ActionEditor from "../components/ActionEditor.svelte";
  import KeyCapture from "../components/KeyCapture.svelte";
  import { BUTTONS, FACTORY, MOUSE_BUTTONS, describeBinding } from "../lib/mouse";
  import { app } from "../lib/state.svelte";
  import type { Binding } from "../lib/types";

  const profile = $derived(app.profile!);
  const def = $derived(BUTTONS.find((b) => b.id === app.selectedButton) ?? BUTTONS[0]);
  const binding = $derived<Binding>(profile.buttons[def.id] ?? { type: "default" });

  const KINDS: { value: Binding["type"]; label: string }[] = [
    { value: "default", label: "Factory default" },
    { value: "mouse", label: "Mouse button" },
    { value: "hotkey", label: "Keyboard shortcut" },
    { value: "dpiCycle", label: "Next DPI stage" },
    { value: "dpiShift", label: "Sniper (hold for lower DPI)" },
    { value: "openDeck", label: "Open deck" },
    { value: "action", label: "Run an action" },
    { value: "disabled", label: "Off" },
  ];

  function fresh(type: Binding["type"]): Binding {
    switch (type) {
      case "mouse":
        return { type, button: "middle" };
      case "hotkey":
        return { type, keys: [] };
      case "dpiShift":
        return { type, dpi: profile.performance.sniperDpi };
      case "action":
        return { type, action: { type: "media", key: "playPause" } };
      default:
        return { type } as Binding;
    }
  }

  function set(b: Binding) {
    if (b.type === "default") delete profile.buttons[def.id];
    else profile.buttons[def.id] = b;
    app.touch();
  }
</script>

<section class="wrap">
  <div>
    <header class="head">
      <h2>Buttons</h2>
      <p class="muted">Pick a button here or on the mouse.</p>
    </header>
    <ul class="list">
      {#each BUTTONS as b (b.id)}
        <li>
          <button type="button" aria-pressed={b.id === def.id} onclick={() => (app.selectedButton = b.id)}>
            <span>{b.name}</span>
            <span class="what" class:changed={!!profile.buttons[b.id] && b.id !== "streamDeck"}>
              {describeBinding(b.id, profile.buttons[b.id], app.store!.profiles)}
            </span>
          </button>
        </li>
      {/each}
    </ul>
  </div>

  <div class="panel">
    <h3>{def.name}</h3>
    <p class="muted">Factory default: {FACTORY[def.id]}</p>

    {#if def.locked}
      <p class="note">Left click always stays left click, so you can't lock yourself out of the mouse.</p>
    {:else}
      <div class="stack">
        <select
          aria-label="Assignment"
          value={binding.type}
          onchange={(e) => set(fresh(e.currentTarget.value as Binding["type"]))}
        >
          {#each KINDS as k (k.value)}
            <option value={k.value}>{k.label}</option>
          {/each}
        </select>

        {#if binding.type === "mouse"}
          <select aria-label="Mouse button" value={binding.button} onchange={(e) => set({ type: "mouse", button: e.currentTarget.value })}>
            {#each MOUSE_BUTTONS as m}
              <option value={m}>{m[0].toUpperCase() + m.slice(1)}</option>
            {/each}
          </select>
        {:else if binding.type === "hotkey"}
          <KeyCapture keys={binding.keys} onchange={(keys) => set({ type: "hotkey", keys })} />
        {:else if binding.type === "dpiShift"}
          <label class="row">
            <input
              type="number"
              min="100"
              max="33000"
              step="50"
              style="width: 110px"
              value={binding.dpi}
              onchange={(e) => set({ type: "dpiShift", dpi: Number(e.currentTarget.value) })}
            />
            <span class="muted">DPI while held</span>
          </label>
        {:else if binding.type === "action"}
          <ActionEditor
            action={binding.action}
            profiles={app.store!.profiles}
            onchange={(action) => set({ type: "action", action })}
          />
          <p class="hint">Actions run in Nightdeck, so it needs to be running (it can sit in the tray).</p>
        {/if}
        {#if def.id === "streamDeck" && (binding.type === "dpiCycle" || binding.type === "dpiShift")}
          <p class="hint">DPI changes from this button start working once the mouse's protocol is decoded.</p>
        {/if}
        {#if binding.type === "openDeck"}
          <p class="hint">Opens the deck overlay with the keys from the Deck tab.</p>
        {/if}
      </div>
    {/if}
  </div>
</section>

<style>
  .wrap {
    display: grid;
    grid-template-columns: minmax(280px, 340px) 1fr;
    gap: 40px;
    align-items: start;
  }

  .head {
    display: grid;
    gap: 4px;
    margin-bottom: 20px;
  }

  .list {
    list-style: none;
    padding: 0;
    margin: 0;
  }

  .list button {
    width: 100%;
    display: flex;
    justify-content: space-between;
    gap: 12px;
    padding: 9px 12px;
    border: 0;
    border-radius: var(--r-control);
    background: transparent;
    cursor: pointer;
    text-align: left;
  }

  .list button:hover {
    background: var(--slate);
  }

  .list button[aria-pressed="true"] {
    background: var(--slate-hi);
    box-shadow: inset 3px 0 0 var(--accent);
  }

  .what {
    color: var(--dim);
    text-align: right;
  }

  .what.changed {
    color: var(--accent);
  }

  .panel {
    padding-top: 6px;
    display: grid;
    gap: 6px;
    align-content: start;
  }

  .stack {
    display: grid;
    gap: 12px;
    margin-top: 18px;
  }

  .stack > select {
    justify-self: start;
    min-width: 260px;
  }

  .note {
    margin-top: 18px;
    color: var(--fog);
    max-width: 50ch;
  }
</style>
