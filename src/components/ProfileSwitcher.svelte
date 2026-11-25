<script lang="ts">
  import { tick } from "svelte";
  import { profileGroups } from "../lib/profileMenu";
  import { app } from "../lib/state.svelte";
  import type { Profile } from "../lib/types";

  let open = $state(false);
  let query = $state("");
  let renaming = $state(false);
  let nameDraft = $state("");
  let root: HTMLDivElement | undefined = $state();
  let trigger: HTMLButtonElement | undefined = $state();
  let search: HTMLInputElement | undefined = $state();
  let list: HTMLDivElement | undefined = $state();

  const store = $derived(app.store);
  const profile = $derived(app.profile);
  const groups = $derived(profileGroups(store?.profiles ?? [], query));
  const chip = (p: Profile) => (p.lighting.effect === "off" ? "var(--etch)" : p.lighting.color);

  function when(p: Profile) {
    const more = p.apps.length - 1;
    return `When ${p.apps[0]} runs${more > 0 ? ` and ${more} more` : ""}`;
  }

  async function show() {
    open = true;
    query = "";
    renaming = false;
    await tick();
    search?.focus();
  }

  function close(refocus = true) {
    open = false;
    renaming = false;
    if (refocus) trigger?.focus();
  }

  async function pick(id: string) {
    close();
    if (id !== store?.activeProfile) await app.switchProfile(id);
  }

  async function startRename() {
    if (!profile) return;
    nameDraft = profile.name;
    renaming = true;
    await tick();
    root?.querySelector<HTMLInputElement>(".rename")?.select();
  }

  function commitRename() {
    if (profile && nameDraft.trim()) {
      profile.name = nameDraft.trim();
      app.touch();
    }
    endRename();
  }

  /** Back to the search box, once it's on the page again, so the menu's keys keep working. */
  async function endRename() {
    renaming = false;
    await tick();
    search?.focus();
  }

  async function newProfile() {
    await app.createProfile(`Profile ${(store?.profiles.length ?? 0) + 1}`, false);
    await startRename();
  }

  async function duplicate() {
    if (profile) await app.createProfile(`${profile.name} copy`, true);
  }

  async function remove() {
    if (profile) await app.deleteProfile(profile.id);
  }

  function rows(): HTMLButtonElement[] {
    return [...(list?.querySelectorAll<HTMLButtonElement>(".prow") ?? [])];
  }

  function onMenuKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      if (renaming) endRename();
      else close();
      return;
    }
    if (renaming || (e.key !== "ArrowDown" && e.key !== "ArrowUp")) return;
    e.preventDefault();
    const r = rows();
    if (!r.length) return;
    const i = r.indexOf(document.activeElement as HTMLButtonElement);
    const next = e.key === "ArrowDown" ? (i + 1) % r.length : i <= 0 ? r.length - 1 : i - 1;
    r[next].focus();
  }

  function onSearchKey(e: KeyboardEvent) {
    if (e.key === "Enter") {
      const first = rows()[0];
      if (first) pick(first.dataset.id!);
    }
  }

  function onWindowDown(e: PointerEvent) {
    if (open && root && !root.contains(e.target as Node)) close(false);
  }
</script>

<svelte:window onpointerdown={onWindowDown} />

{#if store && profile}
  <div class="pswitch" bind:this={root}>
    <button
      type="button"
      class="pbtn"
      bind:this={trigger}
      aria-haspopup="listbox"
      aria-expanded={open}
      aria-label="Profile: {profile.name}"
      onclick={() => (open ? close() : show())}
    >
      <span class="chip" style:--c={chip(profile)}></span>
      <span class="name">{profile.name}</span>
      <span class="caret"></span>
    </button>

    {#if open}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="pmenu" onkeydown={onMenuKey}>
        {#if renaming}
          <input
            class="rename"
            aria-label="Profile name"
            bind:value={nameDraft}
            onkeydown={(e) => e.key === "Enter" && commitRename()}
          />
        {:else}
          <input
            type="text"
            placeholder="Find a profile"
            aria-label="Find a profile"
            bind:this={search}
            bind:value={query}
            onkeydown={onSearchKey}
          />
        {/if}

        <div class="list" role="listbox" aria-label="Profiles" bind:this={list}>
          {#if groups.own.length}
            <p class="group">Your profiles</p>
            {#each groups.own as p (p.id)}
              {@render row(p, "")}
            {/each}
          {/if}
          {#if groups.games.length}
            <p class="group">Follow a game</p>
            {#each groups.games as p (p.id)}
              {@render row(p, when(p))}
            {/each}
          {/if}
          {#if !groups.own.length && !groups.games.length}
            <p class="empty">No profile matches</p>
          {/if}
        </div>

        <div class="foot">
          {#if renaming}
            <button type="button" onclick={commitRename}>Save name</button>
            <button type="button" onclick={endRename}>Cancel</button>
          {:else}
            <button type="button" onclick={newProfile}>New profile</button>
            <button type="button" onclick={duplicate}>Duplicate</button>
            <button type="button" onclick={startRename}>Rename</button>
            <button type="button" class="del" disabled={store.profiles.length < 2} onclick={remove}>Delete</button>
          {/if}
        </div>
      </div>
    {/if}
  </div>
{/if}

{#snippet row(p: Profile, sub: string)}
  {@const on = p.id === store?.activeProfile}
  <button
    type="button"
    class="prow"
    role="option"
    aria-selected={on}
    data-id={p.id}
    onclick={() => pick(p.id)}
  >
    <span class="chip" style:--c={chip(p)}></span>
    <span class="label">
      <span class="pname">{p.name}</span>
      {#if sub}<small>{sub}</small>{/if}
    </span>
    {#if on}<span class="on">On</span>{/if}
  </button>
{/snippet}

<style>
  .pswitch {
    position: relative;
    min-width: 0;
  }

  .pbtn {
    --cut: 7px;
    display: flex;
    align-items: center;
    gap: 10px;
    border: 0;
    background: var(--groove);
    padding: 7px 12px 7px 10px;
    cursor: pointer;
    min-width: 190px;
    max-width: 260px;
    font-weight: 600;
    clip-path: polygon(var(--cut) 0, 100% 0, 100% calc(100% - var(--cut)), calc(100% - var(--cut)) 100%, 0 100%, 0 var(--cut));
  }

  .pbtn:hover,
  .pbtn[aria-expanded="true"] {
    background: var(--housing);
  }

  .pbtn:focus-visible {
    outline-offset: -2px;
  }

  .name,
  .pname {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }

  .caret {
    margin-left: auto;
    flex: none;
    width: 7px;
    height: 7px;
    border-right: 1.5px solid var(--etch);
    border-bottom: 1.5px solid var(--etch);
    transform: rotate(45deg) translate(-2px, -2px);
  }

  .chip {
    width: 10px;
    height: 10px;
    background: var(--c);
    flex: none;
    clip-path: polygon(3px 0, 100% 0, 100% calc(100% - 3px), calc(100% - 3px) 100%, 0 100%, 0 3px);
  }

  .pmenu {
    --cut: 12px;
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    width: 320px;
    z-index: 20;
    background: var(--housing);
    border: 1px solid var(--edge);
    padding: 8px;
    display: grid;
    gap: 2px;
    clip-path: polygon(var(--cut) 0, 100% 0, 100% calc(100% - var(--cut)), calc(100% - var(--cut)) 100%, 0 100%, 0 var(--cut));
  }

  .pmenu input {
    margin-bottom: 6px;
    border-color: transparent;
  }

  .group {
    color: var(--etch);
    font-size: 12px;
    padding: 8px 10px 4px;
  }

  .list {
    max-height: 330px;
    overflow: auto;
    display: grid;
    gap: 1px;
  }

  .prow {
    display: grid;
    grid-template-columns: 10px minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
    border: 0;
    background: transparent;
    padding: 7px 10px;
    text-align: left;
    cursor: pointer;
  }

  .prow:hover {
    background: var(--slate-hi);
  }

  .prow:focus-visible {
    outline-offset: -2px;
  }

  .prow[aria-selected="true"] {
    background: var(--groove);
  }

  .label {
    display: grid;
    min-width: 0;
  }

  small {
    color: var(--etch);
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .on {
    color: var(--accent);
    font-size: 12px;
  }

  .empty {
    color: var(--etch);
    padding: 10px;
    font-size: var(--t-sm);
  }

  .foot {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    border-top: 1px solid var(--edge);
    margin-top: 6px;
    padding-top: 8px;
  }

  .foot button {
    border: 0;
    background: transparent;
    color: var(--etch);
    padding: 6px 10px;
    cursor: pointer;
    font-size: var(--t-sm);
  }

  .foot button:hover:not(:disabled) {
    color: var(--frost);
    background: var(--slate-hi);
  }

  .foot button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .foot .del {
    margin-left: auto;
  }
</style>
