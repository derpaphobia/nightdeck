<script lang="ts">
  import ActionEditor from "../components/ActionEditor.svelte";
  import KeyCapture from "../components/KeyCapture.svelte";
  import { BUTTONS, FACTORY, MOUSE_BUTTONS, describeBinding } from "../lib/mouse";
  import { app } from "../lib/state.svelte";
  import type { Binding } from "../lib/types";

  const profile = $derived(app.profile!);
  const def = $derived(BUTTONS.find((b) => b.id === app.selectedButton) ?? BUTTONS[0]);
  const binding = $derived<Binding>(profile.buttons[def.id] ?? { type: "default" });

  const KINDS: { value: Binding["type"]; label: string; onMouse?: boolean }[] = [
    { value: "default", label: "Factory default" },
    { value: "disabled", label: "Off (does nothing)" },
    { value: "mouse", label: "Mouse button" },
    { value: "hotkey", label: "Keyboard key or shortcut" },
    { value: "dpiUp", label: "DPI up", onMouse: true },
    { value: "dpiDown", label: "DPI down", onMouse: true },
    { value: "dpiCycle", label: "Next DPI stage", onMouse: true },
    { value: "dpiShift", label: "Sniper (hold for lower DPI)", onMouse: true },
    { value: "nextProfile", label: "Next Nightdeck profile" },
    { value: "openDeck", label: "Open deck" },
    { value: "action", label: "Run an action" },
  ];
  // The Stream Deck button runs in Nightdeck, so it can't change the mouse's DPI.
  const kinds = $derived(KINDS.filter((k) => !(k.onMouse && def.id === "streamDeck")));

  const NIGHTDECK_KINDS: Binding["type"][] = ["nextProfile", "openDeck", "action"];
  const isCombo = (b: Binding | undefined) =>
    b?.type === "hotkey" && b.keys.some((k) => ["Ctrl", "Shift", "Alt", "Meta"].includes(k)) && b.keys.length > 1;
  const otherCombo = $derived(
    Object.entries(profile.buttons).some(([id, b]) => id !== def.id && id !== "streamDeck" && isCombo(b)),
  );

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
          {#each kinds as k (k.value)}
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
          {#if otherCombo && def.id !== "streamDeck"}
            <p class="hint">Only one button per profile can use Ctrl, Shift or Alt for now. Single keys work on every button.</p>
          {/if}
        {:else if binding.type === "dpiShift"}
          <label class="row">
            <input
              type="number"
              min="100"
              max="33000"
              step="50"
              style="width: 110px"
              value={profile.performance.sniperDpi}
              aria-label="Sniper DPI"
              onchange={(e) => {
                const dpi = Math.round(Math.min(33000, Math.max(100, Number(e.currentTarget.value) || 100)) / 50) * 50;
                profile.performance.sniperDpi = dpi;
                set({ type: "dpiShift", dpi });
              }}
            />
            <span class="muted">DPI while held. Every sniper button in this profile uses it.</span>
          </label>
        {:else if binding.type === "action"}
          <ActionEditor
            action={binding.action}
            profiles={app.store!.profiles}
            onchange={(action) => set({ type: "action", action })}
          />
        {/if}
        {#if NIGHTDECK_KINDS.includes(binding.type) && def.id !== "streamDeck"}
          <p class="hint">Works while Nightdeck is running. The button types F13–F21, which Nightdeck listens for.</p>
        {:else if binding.type === "action"}
          <p class="hint">Actions run in Nightdeck, so it needs to be running (it can sit in the tray).</p>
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
    grid-template-columns: minmax(240px, 340px) minmax(0, 1fr);
    gap: clamp(24px, 4cqi, 40px);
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
    min-width: min(260px, 100%);
    max-width: 100%;
  }

  .note {
    margin-top: 18px;
    color: var(--fog);
    max-width: 50ch;
  }
</style>
