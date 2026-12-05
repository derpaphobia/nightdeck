<script lang="ts">
  import Cluster from "./components/Cluster.svelte";
  import MouseDiagram from "./components/MouseDiagram.svelte";
  import ProfileSwitcher from "./components/ProfileSwitcher.svelte";
  import ResetNotice from "./components/ResetNotice.svelte";
  import { inTauri } from "./lib/api";
  import { app, type Tab } from "./lib/state.svelte";
  import { checkForUpdates, installUpdate, updates } from "./lib/updates.svelte";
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
    { id: "settings", label: "Settings" },
    { id: "lab", label: "Lab" },
  ];

  const CONNECTION = { simulated: "Simulated", receiver: "Wireless receiver", cable: "USB cable", bluetooth: "Bluetooth" };

  let loadError = $state("");
  let version = $state("");
  app.load().catch((e) => (loadError = String(e)));
  // Once, quietly, a little after startup.
  setTimeout(() => checkForUpdates(true), 5000);
  if (inTauri) {
    import("@tauri-apps/api/app").then(({ getVersion }) => getVersion()).then((v) => (version = v));
  }

  const profile = $derived(app.profile);
  const device = $derived(app.device);
  const stage = $derived(profile ? profile.performance.dpiStages[profile.performance.activeStage] : null);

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
    <header class="top">
      <p class="wordmark display"><i aria-hidden="true"></i>Nightdeck</p>
      <ProfileSwitcher />
      <p class="note">Nightdeck switches profile by itself when a linked game runs</p>

      <p class="status" aria-live="polite">
        {#if app.switched}
          Switched to {app.switched}
        {:else if app.save.kind === "saving"}
          Saving…
        {:else if app.save.kind === "saved"}
          {app.save.pending ? "Saved in Nightdeck" : device?.connection === "simulated" ? "Saved" : "Saved to the mouse"}
        {:else if app.save.kind === "error"}
          <span class="err" title={app.save.message}>{app.save.message}</span>
        {/if}
      </p>
      <p class="conn" class:off={!device || app.reconnecting || device.asleep}>
        <b aria-hidden="true"></b>
        {#if app.reconnecting}
          Reconnecting…
        {:else if device}
          {device.name}, {CONNECTION[device.connection].toLowerCase()}{device.asleep ? ", asleep" : ""}
        {:else}
          Looking for the mouse
        {/if}
      </p>
    </header>

    <aside class="stage" aria-label="Your mouse">
      <div class="figure">
        <MouseDiagram
          lighting={profile.lighting}
          dpiColor={stage?.color ?? "#ffffff"}
          selected={app.tab === "buttons" ? app.selectedButton : null}
          onselect={selectButton}
        />
      </div>

      <Cluster
        dpi={stage?.dpi ?? null}
        stageIndex={profile.performance.activeStage}
        stageCount={profile.performance.dpiStages.length}
        stageColor={stage?.color ?? "#ffffff"}
        pollingHz={device?.pollingHz ?? app.store.settings.pollingHz}
        battery={device?.battery ?? null}
      />

      {#if device?.factoryReset}
        <ResetNotice />
      {/if}

      {#if updates.available}
        <p class="notice">
          Nightdeck {updates.available.version} is available.
          <button type="button" class="btn" disabled={updates.installing} onclick={installUpdate}>
            {updates.installing ? "Installing…" : "Install and restart"}
          </button>
          {#if updates.message}<span class="err">{updates.message}</span>{/if}
        </p>
      {/if}

      {#if device && !device.firmwareTested}
        <p class="notice">
          Your mouse has firmware {device.firmware}, which Nightdeck hasn't been tested with. Settings may not reach the
          mouse as expected. Nightdeck backed up the mouse's settings first (Settings → Mouse backup).
        </p>
      {/if}

      {#if device && !device.protocolReady}
        <p class="notice">
          Connected. Settings are kept in Nightdeck until the USB captures are decoded, then they're sent to the mouse.
        </p>
      {/if}
    </aside>

    <div class="work">
      <nav class="tabs" aria-label="Sections">
        {#each TABS as t (t.id)}
          <button
            type="button"
            class:lab={t.id === "lab"}
            aria-current={app.tab === t.id ? "page" : undefined}
            onclick={() => (app.tab = t.id)}
          >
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
    grid-template-columns: clamp(330px, 37vw, 440px) minmax(0, 1fr);
    grid-template-rows: 52px minmax(0, 1fr);
    height: 100vh;
    background: var(--obsidian);
  }

  /* ---------- top bar ---------- */

  .top {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 0 22px;
    border-bottom: 1px solid var(--edge);
    min-width: 0;
    white-space: nowrap;
  }

  .wordmark {
    font-size: 17px;
    font-weight: 600;
    letter-spacing: 0.02em;
    display: flex;
    align-items: center;
    gap: 9px;
    margin-right: 20px;
  }

  .wordmark i {
    width: 9px;
    height: 9px;
    background: var(--accent);
    transform: rotate(45deg);
    box-shadow: 0 0 10px var(--accent);
  }

  .note {
    color: var(--etch);
    font-size: var(--t-sm);
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }

  @media (max-width: 1100px) {
    .note {
      display: none;
    }
  }

  .status {
    margin-left: auto;
    color: var(--etch);
    font-size: var(--t-sm);
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }

  .err {
    color: var(--danger);
  }

  /* An error gets two lines instead of being cut to one, and the full text on hover. */
  .status:has(.err) {
    white-space: normal;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    font-size: 12px;
    line-height: 1.25;
  }

  .conn {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--etch);
    font-size: var(--t-sm);
    flex: none;
  }

  .conn b {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: #6fd3a0;
    box-shadow: 0 0 6px #6fd3a0;
  }

  .conn.off b {
    background: var(--dim);
    box-shadow: none;
  }

  /* ---------- stage: the mouse, lit ---------- */

  .stage {
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto auto;
    gap: 14px;
    padding: 0 22px 22px;
    border-right: 1px solid var(--edge);
    background:
      radial-gradient(60% 45% at 50% 42%, color-mix(in oklab, var(--accent) 16%, transparent), transparent 70%),
      var(--obsidian);
    transition: background 0.6s;
    min-height: 0;
    overflow: hidden;
  }

  .figure {
    display: grid;
    place-items: center;
    min-height: 0;
    padding-top: 14px;
  }

  .notice {
    font-size: var(--t-sm);
    color: var(--etch);
    border-left: 2px solid var(--accent);
    padding-left: 10px;
  }

  /* ---------- work side ---------- */

  .work {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    min-width: 0;
    min-height: 0;
  }

  .tabs {
    display: flex;
    gap: clamp(16px, 2vw, 26px);
    padding: 18px 34px 0;
  }

  .tabs button {
    border: 0;
    background: none;
    color: var(--etch);
    padding: 0 0 12px;
    cursor: pointer;
    position: relative;
  }

  .tabs button:hover,
  .tabs button[aria-current="page"] {
    color: var(--frost);
  }

  .tabs button[aria-current="page"]::before {
    content: "";
    position: absolute;
    left: -11px;
    top: 8px;
    width: 5px;
    height: 5px;
    background: var(--accent);
    transform: rotate(45deg);
    box-shadow: 0 0 8px var(--accent);
  }

  .tabs .lab {
    margin-left: auto;
    color: var(--dim);
  }

  .view {
    overflow: auto;
    container-type: inline-size;
    padding: 26px 34px 40px;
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
