<script lang="ts">
  import MouseDiagram from "./components/MouseDiagram.svelte";
  import { inTauri } from "./lib/api";
  import { app, type Tab } from "./lib/state.svelte";
  import Apps from "./views/Apps.svelte";
  import Buttons from "./views/Buttons.svelte";
  import Deck from "./views/Deck.svelte";
  import Lab from "./views/Lab.svelte";
  import Lighting from "./views/Lighting.svelte";
  import Performance from "./views/Performance.svelte";
  import Settings from "./views/Settings.svelte";

  const TABS: { id: Tab; label: string }[] = [
    { id: "performance", label: "Performance" },
    { id: "lighting", label: "Lighting" },
    { id: "buttons", label: "Buttons" },
    { id: "deck", label: "Deck" },
    { id: "apps", label: "Apps" },
    { id: "lab", label: "Lab" },
    { id: "settings", label: "Settings" },
  ];

  const CONNECTION = { simulated: "Simulated", receiver: "Wireless receiver", cable: "USB cable", bluetooth: "Bluetooth" };

  let loadError = $state("");
  let version = $state("");
  app.load().catch((e) => (loadError = String(e)));
  if (inTauri) {
    import("@tauri-apps/api/app").then(({ getVersion }) => getVersion()).then((v) => (version = v));
  }

  const profile = $derived(app.profile);
  const device = $derived(app.device);
  const stage = $derived(profile ? profile.performance.dpiStages[profile.performance.activeStage] : null);

  let renaming = $state(false);
  let nameDraft = $state("");

  async function newProfile() {
    const n = app.store!.profiles.length + 1;
    await app.createProfile(`Profile ${n}`, true);
    nameDraft = app.profile!.name;
    renaming = true;
  }

  function commitRename() {
    if (profile && nameDraft.trim()) {
      profile.name = nameDraft.trim();
      app.touch();
    }
    renaming = false;
  }

  function selectButton(id: string) {
    app.selectedButton = id;
    app.tab = "buttons";
  }
</script>

{#if loadError}
  <main class="fatal">
    <h2>Nightdeck couldn't start</h2>
    <p class="muted">{loadError}</p>
    {#if version}<p class="muted">Version {version}</p>{/if}
  </main>
{:else if !app.store}
  <main class="fatal">
    <p class="muted">Starting Nightdeck…</p>
  </main>
{:else if app.store && profile}
  <div class="shell" style:--accent={app.accent.accent} style:--on-accent={app.accent.onAccent}>
    <aside class="rail">
      <div class="profiles">
        <p class="plabel" id="profile-label">Active profile</p>
        {#if renaming}
          <!-- svelte-ignore a11y_autofocus -->
          <input
            class="rename"
            aria-label="Profile name"
            bind:value={nameDraft}
            autofocus
            onkeydown={(e) => {
              if (e.key === "Enter") commitRename();
              if (e.key === "Escape") renaming = false;
            }}
            onblur={commitRename}
          />
        {:else}
          <select
            class="picker"
            aria-labelledby="profile-label"
            value={app.store.activeProfile}
            onchange={(e) => app.switchProfile(e.currentTarget.value)}
          >
            {#each app.store.profiles as p (p.id)}
              <option value={p.id}>{p.name}</option>
            {/each}
          </select>
        {/if}
        <div class="pactions">
          <button type="button" class="btn quiet" onclick={newProfile}>New</button>
          <button
            type="button"
            class="btn quiet"
            onclick={() => {
              nameDraft = profile.name;
              renaming = true;
            }}>Rename</button
          >
          <button
            type="button"
            class="btn quiet"
            disabled={app.store.profiles.length < 2}
            onclick={() => app.deleteProfile(profile.id)}>Delete</button
          >
        </div>
        <button type="button" class="linked" onclick={() => (app.tab = "apps")}>
          {profile.apps.length
            ? `Switches on ${profile.apps[0]}${profile.apps.length > 1 ? ` and ${profile.apps.length - 1} more` : ""}`
            : "Not linked to any app"}
        </button>
      </div>

      <div class="figure">
        <MouseDiagram
          lighting={profile.lighting}
          dpiColor={stage?.color ?? "#ffffff"}
          selected={app.tab === "buttons" ? app.selectedButton : null}
          onselect={selectButton}
        />
      </div>

      <dl class="readout">
        <div>
          <dt>DPI</dt>
          <dd class="dpi"><span class="dot" style:background={stage?.color}></span>{stage?.dpi ?? "–"}</dd>
        </div>
        <div>
          <dt>Polling</dt>
          <dd>{device?.pollingHz ?? app.store.settings.pollingHz} Hz</dd>
        </div>
        {#if device?.battery}
          <div>
            <dt>Battery</dt>
            <dd class="batt">
              <span class="meter" style:--p="{device.battery.percent}%" class:low={device.battery.percent <= 15}></span>
              {device.battery.percent} %{device.battery.charging ? ", charging" : ""}
            </dd>
          </div>
        {/if}
      </dl>

      <div class="device">
        <p>{app.reconnecting ? "Reconnecting…" : (device?.name ?? "Looking for the mouse")}</p>
        <p class="muted">{device ? CONNECTION[device.connection] : ""}</p>
        {#if device && !device.protocolReady}
          <p class="notice">
            Connected. Settings are kept in Nightdeck until the USB captures are decoded, then they're sent to the mouse.
          </p>
        {/if}
      </div>

      {#if version}<p class="version">Nightdeck {version}</p>{/if}
      <p class="status" aria-live="polite">
        {#if app.switched}
          Switched to {app.switched}
        {:else if app.save.kind === "saving"}
          Saving…
        {:else if app.save.kind === "saved"}
          {app.save.pending ? "Saved in Nightdeck" : device?.connection === "simulated" ? "Saved" : "Saved to the mouse"}
        {:else if app.save.kind === "error"}
          <span class="err">{app.save.message}</span>
        {/if}
      </p>
    </aside>

    <div class="main">
      <nav class="tabs" aria-label="Sections">
        {#each TABS as t (t.id)}
          <button type="button" aria-current={app.tab === t.id ? "page" : undefined} onclick={() => (app.tab = t.id)}>
            {t.label}
          </button>
        {/each}
      </nav>

      <main class="view">
        {#key profile.id}
          {#if app.tab === "performance"}
            <Performance />
          {:else if app.tab === "lighting"}
            <Lighting />
          {:else if app.tab === "buttons"}
            <Buttons />
          {:else if app.tab === "deck"}
            <Deck />
          {:else if app.tab === "apps"}
            <Apps />
          {:else if app.tab === "lab"}
            <Lab />
          {:else}
            <Settings />
          {/if}
        {/key}
      </main>
    </div>
  </div>
{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: 320px 1fr;
    height: 100vh;
  }

  .rail {
    background: var(--slate);
    border-right: 1px solid var(--seam);
    padding: 20px 24px;
    display: flex;
    flex-direction: column;
    gap: 18px;
    overflow: auto;
  }

  .profiles {
    display: grid;
    gap: 4px;
  }

  .plabel {
    font-size: var(--t-sm);
    color: var(--fog);
  }

  .picker,
  .rename {
    font-size: var(--t-lg);
    font-weight: 600;
    background: transparent;
    border-color: transparent;
    padding: 6px 8px;
    margin-left: -8px;
    cursor: pointer;
  }

  .picker:hover {
    border-color: var(--seam);
  }

  .rename {
    border-color: var(--accent);
    cursor: text;
  }

  .linked {
    justify-self: start;
    border: 0;
    background: none;
    padding: 2px 0;
    color: var(--fog);
    font-size: var(--t-sm);
    cursor: pointer;
    text-align: left;
  }

  .linked:hover {
    color: var(--frost);
  }

  .pactions {
    display: flex;
    margin-left: -14px;
  }

  .pactions .btn {
    padding: 3px 14px;
    font-size: var(--t-sm);
  }

  .figure {
    display: grid;
    place-items: center;
    padding: 14px 0 6px;
  }

  .readout {
    margin: 0;
    display: grid;
    gap: 0;
  }

  .readout > div {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    padding: 9px 0;
    border-top: 1px solid var(--seam);
  }

  dt {
    color: var(--fog);
  }

  dd {
    margin: 0;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .dpi {
    font-size: var(--t-xl);
    font-weight: 600;
    letter-spacing: -0.02em;
  }

  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
  }

  .meter {
    width: 34px;
    height: 12px;
    border-radius: 3px;
    border: 1px solid var(--fog);
    background: linear-gradient(to right, var(--frost) var(--p), transparent var(--p));
    background-clip: content-box;
    padding: 1px;
  }

  .meter.low {
    background-image: linear-gradient(to right, var(--danger) var(--p), transparent var(--p));
  }

  .device {
    display: grid;
    gap: 2px;
  }

  .notice {
    margin-top: 10px;
    font-size: var(--t-sm);
    color: var(--fog);
    border-left: 2px solid var(--accent);
    padding-left: 10px;
  }

  .version {
    margin-top: auto;
    font-size: var(--t-sm);
    color: var(--dim);
  }

  .status {
    font-size: var(--t-sm);
    color: var(--fog);
    min-height: 1.4em;
  }

  .err {
    color: var(--danger);
  }

  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .tabs {
    display: flex;
    gap: 4px;
    padding: 14px 32px 0;
    border-bottom: 1px solid var(--seam);
  }

  .tabs button {
    border: 0;
    background: transparent;
    color: var(--fog);
    padding: 10px 14px 12px;
    cursor: pointer;
    position: relative;
  }

  .tabs button:hover {
    color: var(--frost);
  }

  .tabs button[aria-current="page"] {
    color: var(--frost);
  }

  .tabs button[aria-current="page"]::after {
    content: "";
    position: absolute;
    left: 14px;
    right: 14px;
    bottom: -1px;
    height: 2px;
    background: var(--accent);
    border-radius: 2px;
  }

  .tabs button:last-child {
    margin-left: auto;
  }

  .view {
    flex: 1;
    overflow: auto;
    padding: 32px 40px 48px;
  }

  .view > :global(section) {
    max-width: 900px;
  }

  .fatal {
    padding: 48px;
    display: grid;
    gap: 8px;
  }
</style>
