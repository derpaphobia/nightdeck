<script lang="ts">
  import { onDestroy } from "svelte";
  import { api, on } from "../lib/api";
  import { app } from "../lib/state.svelte";
  import type { ForegroundApp } from "../lib/types";

  const store = $derived(app.store!);
  const profile = $derived(app.profile!);
  const settings = $derived(store.settings);

  let draft = $state("");
  let error = $state("");
  let recent = $state<string[]>([]);
  let current = $state<ForegroundApp | null>(null);

  const ownerOf = (exe: string) => store.profiles.find((p) => p.apps.some((a) => a.toLowerCase() === exe.toLowerCase()));
  const onLinux = navigator.userAgent.includes("Linux");
  const POLLING_RATES = [125, 250, 500, 1000, 2000, 4000, 8000];

  api.recentApps().then((r) => (recent = r));
  let unlisten: (() => void) | undefined;
  on<ForegroundApp>("foreground-changed", async (fg) => {
    current = fg;
    recent = await api.recentApps();
  }).then((u) => (unlisten = u));
  onDestroy(() => unlisten?.());

  async function add(exe: string) {
    error = (await app.linkApp(profile.id, exe)) ?? "";
    if (!error) draft = "";
  }

  async function setAuto(on: boolean) {
    await app.saveSettings({ ...$state.snapshot(settings), autoSwitch: on });
  }

  async function setFallback(id: string) {
    await app.saveSettings({ ...$state.snapshot(settings), fallbackProfile: id });
  }
</script>

<section>
  <header class="head">
    <h2>Apps</h2>
    <p class="muted">Link games and programs to a profile. Nightdeck switches to it while the program is running, and back to your normal profile 20 seconds after it closes. Picking a profile by hand sticks until a linked program starts or closes.</p>
  </header>

  <div class="field">
    <label for="auto">Switch automatically<span class="sub">Checks the running programs once a second</span></label>
    <input id="auto" type="checkbox" class="switch" checked={settings.autoSwitch} onchange={(e) => setAuto(e.currentTarget.checked)} />
  </div>

  <div class="field">
    <label for="fallback">Everything else uses<span class="sub">When you leave a linked game</span></label>
    <select
      id="fallback"
      style="justify-self: start; min-width: 220px"
      value={settings.fallbackProfile ?? store.profiles[0].id}
      onchange={(e) => setFallback(e.currentTarget.value)}
    >
      {#each store.profiles as p (p.id)}
        <option value={p.id}>{p.name}</option>
      {/each}
    </select>
  </div>

  <h3 class="sect">Linked to {profile.name}</h3>
  {#if profile.apps.length}
    <ul class="apps">
      {#each profile.apps as exe (exe)}
        <li>
          <span>{exe}</span>
          <button type="button" class="btn quiet" onclick={() => app.unlinkApp(profile.id, exe)}>Remove</button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="muted">No programs yet. Add one below, or pick it from the programs you've recently had in front.</p>
  {/if}

  <form
    class="row add"
    onsubmit={(e) => {
      e.preventDefault();
      add(draft);
    }}
  >
    <input bind:value={draft} placeholder="Program file, e.g. Warframe.x64.exe" aria-label="Program file name" />
    <button type="submit" class="btn" disabled={!draft.trim()}>Add</button>
  </form>
  {#if error}<p class="err">{error}</p>{/if}

  <div class="field poll">
    <label for="game-polling"
      >Polling rate while this game runs<span class="sub"
        >Changes when the game starts and changes back when it closes, not when you switch windows.</span
      ></label
    >
    <select
      id="game-polling"
      style="justify-self: start; min-width: 220px"
      value={profile.performance.pollingHz === null ? "" : String(profile.performance.pollingHz)}
      onchange={(e) => {
        const v = e.currentTarget.value;
        profile.performance.pollingHz = v === "" ? null : Number(v);
        app.touch();
      }}
    >
      <option value="">Same as normal ({settings.pollingHz} Hz)</option>
      {#each POLLING_RATES as hz (hz)}
        <option value={String(hz)}>{hz} Hz</option>
      {/each}
    </select>
  </div>

  <h3 class="sect">Recently in front</h3>
  <p class="hint">Switch to the game for a moment, then come back here. It shows up in this list.</p>
  <div class="recent">
    {#each recent as exe (exe)}
      {@const owner = ownerOf(exe)}
      <button
        type="button"
        class="chip"
        disabled={owner?.id === profile.id}
        onclick={() => add(exe)}
        title={owner ? `Linked to ${owner.name}. Click to move it to ${profile.name}.` : `Link to ${profile.name}`}
      >
        <span>{exe}</span>
        {#if owner}<span class="owner">{owner.id === profile.id ? "linked" : owner.name}</span>{/if}
      </button>
    {:else}
      <p class="muted">Nothing yet.</p>
    {/each}
  </div>
  {#if current}
    <p class="hint now">Last program in front: {current.exe}</p>
  {/if}

  <h3 class="sect">All profiles</h3>
  <table>
    <tbody>
      {#each store.profiles as p (p.id)}
        <tr class:active={p.id === profile.id}>
          <td class="pname">
            {p.name}
            {#if p.id === (settings.fallbackProfile ?? store.profiles[0].id)}<span class="tag">everything else</span>{/if}
          </td>
          <td class="papps">{p.apps.length ? p.apps.join(", ") : "No linked programs"}</td>
          <td class="pact">
            {#if p.id !== profile.id}
              <button type="button" class="btn quiet" onclick={() => app.switchProfile(p.id)}>Edit</button>
            {/if}
          </td>
        </tr>
      {/each}
    </tbody>
  </table>

  <p class="hint foot">
    Each profile has its own buttons and deck, so the Stream Deck button can do something different in every game.
    {#if onLinux}On Linux the list of recent programs works on X11, KDE and Hyprland. Other Wayland desktops don't say which window is in front, so add programs by name there.{/if}
  </p>
</section>

<style>
  .head {
    display: grid;
    gap: 4px;
    margin-bottom: 24px;
  }

  .sect {
    margin: 36px 0 12px;
  }

  .apps {
    list-style: none;
    margin: 0 0 12px;
    padding: 0;
    max-width: 560px;
  }

  .apps li {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 6px 0 6px 12px;
    border-left: 3px solid var(--accent);
    background: var(--slate);
    border-radius: 0 var(--r-control) var(--r-control) 0;
    margin-bottom: 4px;
  }

  .add {
    max-width: 560px;
    flex-wrap: nowrap;
  }

  .add input {
    flex: 1;
  }

  .poll {
    margin-top: 16px;
  }

  .err {
    color: var(--danger);
    margin-top: 8px;
  }

  .recent {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 12px;
  }

  .chip {
    display: inline-flex;
    gap: 8px;
    align-items: baseline;
    padding: 6px 12px;
    --cut: 6px;
    clip-path: polygon(var(--cut) 0, 100% 0, 100% calc(100% - var(--cut)), calc(100% - var(--cut)) 100%, 0 100%, 0 var(--cut));
    border: 1px solid var(--seam);
    background: var(--slate-hi);
    cursor: pointer;
  }

  .chip:focus-visible {
    outline-offset: -3px;
  }

  .chip:hover:not(:disabled) {
    border-color: var(--accent);
  }

  .chip:disabled {
    cursor: default;
    opacity: 0.6;
  }

  .owner {
    font-size: var(--t-sm);
    color: var(--fog);
  }

  .now {
    margin-top: 10px;
  }

  table {
    width: 100%;
    border-collapse: collapse;
  }

  td {
    padding: 9px 10px;
    border-top: 1px solid var(--seam);
    vertical-align: top;
  }

  tr.active td {
    background: var(--slate);
  }

  .pname {
    width: 34%;
    font-weight: 600;
  }

  .tag {
    display: block;
    font-weight: 400;
    font-size: var(--t-sm);
    color: var(--fog);
  }

  .papps {
    color: var(--fog);
  }

  .pact {
    text-align: right;
    width: 80px;
  }

  .foot {
    margin-top: 28px;
  }
</style>
