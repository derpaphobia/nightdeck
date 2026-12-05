<script lang="ts">
  import KeyCapture from "../components/KeyCapture.svelte";
  import { api, inTauri } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import { checkForUpdates, installUpdate, updates } from "../lib/updates.svelte";
  import type { BackupInfo, Settings } from "../lib/types";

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

  // Copies of the files on the mouse, newest first. The oldest is from
  // before Nightdeck first changed anything.
  let backups = $state<BackupInfo[]>([]);
  let chosen = $state("");
  let confirming = $state(false);
  let busy = $state(false);
  let backupMsg = $state("");
  let backupErr = $state("");
  const when = (made: string) => made.replace("Z", " UTC");

  async function loadBackups() {
    try {
      backups = await api.mouseBackups();
      if (!backups.some((b) => b.file === chosen)) chosen = backups.filter((b) => b.restorable).at(-1)?.file ?? "";
    } catch {
      backups = [];
    }
  }
  loadBackups();

  async function run(task: () => Promise<string>) {
    busy = true;
    backupMsg = backupErr = "";
    try {
      backupMsg = await task();
    } catch (e) {
      backupErr = String(e).replace(/^Error: /, "");
    }
    busy = false;
    confirming = false;
    await loadBackups();
  }

  const backUp = () => run(async () => `Backed up ${(await api.backUpMouse()).files} files.`);
  const restore = () =>
    run(async () => {
      const n = await api.restoreMouse(chosen);
      return n === 0
        ? "The mouse already matched the backup. Nothing was written."
        : `Restored ${n} ${n === 1 ? "file" : "files"}. The active profile now shows what's on the mouse.`;
    });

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
    <span class="label"
      >Mouse backup<span class="sub"
        >Copies of the settings stored on the mouse. The first was made before Nightdeck changed anything.</span
      ></span
    >
    <div class="stack">
      {#if backups.length}
        <select aria-label="Backup" bind:value={chosen} disabled={busy}>
          {#each backups as b, i (b.file)}
            <option value={b.file} disabled={!b.restorable}
              >{when(b.made)}{i === backups.length - 1 ? " (before Nightdeck)" : ""}{b.restorable
                ? ""
                : " (taken after a reset, can't be restored)"}</option
            >
          {/each}
        </select>
      {:else}
        <span class="muted">No backup yet. One is made when Nightdeck first connects to the mouse.</span>
      {/if}
      <div class="row">
        <button type="button" class="btn" disabled={busy} onclick={backUp}>Back up now</button>
        {#if backups.length && !confirming}
          <button type="button" class="btn" disabled={busy} onclick={() => (confirming = true)}>Restore…</button>
        {/if}
      </div>
      {#if confirming}
        <p class="hint">
          Put the mouse back the way it was on {when(backups.find((b) => b.file === chosen)?.made ?? "")}? Nightdeck backs
          up the mouse as it is now first, so this can be undone.
        </p>
        <div class="row">
          <button type="button" class="btn primary" disabled={busy} onclick={restore}>Restore the mouse</button>
          <button type="button" class="btn" disabled={busy} onclick={() => (confirming = false)}>Cancel</button>
        </div>
      {/if}
      {#if busy}<span class="muted">Working…</span>{/if}
      {#if backupMsg}<span class="muted">{backupMsg}</span>{/if}
      {#if backupErr}<span class="err">{backupErr}</span>{/if}
    </div>
  </div>

  <div class="field">
    <span class="label">Settings file</span>
    <code class="path">{app.configPath}</code>
  </div>

  {#if version}
    <div class="field">
      <span class="label">Version<span class="sub">Nightdeck checks for a new version when it starts</span></span>
      <div class="row">
        <span class="muted"
          >Nightdeck {version}{#if app.device?.firmware}, mouse firmware {app.device.firmware}{/if}</span
        >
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

  .stack {
    display: grid;
    gap: 10px;
    justify-items: start;
  }
</style>
