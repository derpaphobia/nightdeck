<script lang="ts">
  import KeyCapture from "../components/KeyCapture.svelte";
  import { inTauri } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import { checkForUpdates, installUpdate, updates } from "../lib/updates.svelte";
  import type { Settings } from "../lib/types";

  let draft = $state<Settings>($state.snapshot(app.store!.settings));
  let error = $state("");
  let saved = $state(false);
  let version = $state("");
  if (inTauri) {
    import("@tauri-apps/api/app").then(({ getVersion }) => getVersion()).then((v) => (version = v));
  }

  // The global-shortcut library names the Windows/Super key "Super".
  const toShortcut = (keys: string[]) => keys.map((k) => (k === "Meta" ? "Super" : k)).join("+");
  const fromShortcut = (s: string) => (s ? s.split("+").map((k) => (k === "Super" ? "Meta" : k)) : []);

  async function save() {
    error = (await app.saveSettings($state.snapshot(draft))) ?? "";
    saved = !error;
    if (saved) setTimeout(() => (saved = false), 1500);
  }
</script>

<section>
  <header class="head">
    <h2>Settings</h2>
    <p class="muted">How Nightdeck runs on this PC. These apply to every profile.</p>
  </header>

  <div class="field">
    <span class="label">Deck shortcut<span class="sub">Works anywhere, even in games</span></span>
    <KeyCapture keys={fromShortcut(draft.deckShortcut)} onchange={(k) => (draft.deckShortcut = toShortcut(k))} />
  </div>

  <div class="field">
    <label for="tray">Keep running in the tray<span class="sub">Closing the window hides it instead of quitting</span></label>
    <input id="tray" type="checkbox" class="switch" bind:checked={draft.closeToTray} />
  </div>

  <div class="field">
    <span class="label">OBS<span class="sub">OBS → Tools → WebSocket Server Settings</span></span>
    <div class="row">
      <input aria-label="OBS host" bind:value={draft.obs.host} style="width: 150px" />
      <input aria-label="OBS port" type="number" bind:value={draft.obs.port} style="width: 90px" />
      <input aria-label="OBS password" type="password" placeholder="Password" bind:value={draft.obs.password} style="width: 180px" />
    </div>
  </div>

  <div class="field">
    <label for="mock">Use the simulated mouse<span class="sub">Ignore the real one, for trying things out</span></label>
    <input id="mock" type="checkbox" class="switch" bind:checked={draft.forceMock} />
  </div>

  <div class="field">
    <span class="label">Settings file</span>
    <code class="path">{app.configPath}</code>
  </div>

  {#if version}
    <div class="field">
      <span class="label">Version<span class="sub">Nightdeck checks for a new version when it starts</span></span>
      <div class="row">
        <span class="muted">Nightdeck {version}</span>
        {#if updates.available}
          <button type="button" class="btn primary" disabled={updates.installing} onclick={installUpdate}>
            {updates.installing ? "Installing…" : `Install ${updates.available.version} and restart`}
          </button>
        {:else}
          <button type="button" class="btn" disabled={updates.checking} onclick={() => checkForUpdates()}>
            {updates.checking ? "Checking…" : "Check for updates"}
          </button>
        {/if}
        {#if updates.message}<span class="muted">{updates.message}</span>{/if}
      </div>
    </div>
  {/if}

  <div class="row foot">
    <button type="button" class="btn primary" onclick={save}>Save settings</button>
    {#if saved}<span class="muted">Saved</span>{/if}
    {#if error}<span class="err">{error}</span>{/if}
  </div>
</section>

<style>
  .head {
    display: grid;
    gap: 4px;
    margin-bottom: 26px;
  }

  .path {
    font-family: ui-monospace, "Cascadia Mono", monospace;
    font-size: var(--t-sm);
    color: var(--fog);
    user-select: text;
    word-break: break-all;
  }

  .foot {
    margin-top: 24px;
  }

  .err {
    color: var(--danger);
  }
</style>
