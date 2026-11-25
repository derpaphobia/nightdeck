<script lang="ts">
  import { onDestroy } from "svelte";
  import { api, on } from "../lib/api";
  import { hexByte } from "../lib/mouse";
  import { app } from "../lib/state.svelte";
  import type { HidInterface, HidReport } from "../lib/types";

  let interfaces = $state<HidInterface[]>([]);
  let showAll = $state(false);
  let scanned = $state(false);
  let listening = $state<HidInterface | null>(null);
  let log = $state<HidReport[]>([]);
  let error = $state("");
  let copied = $state(false);

  let allowSend = $state(false);
  let sendHex = $state("");
  let sendKind = $state<"output" | "feature">("output");
  let sendResult = $state("");

  const trigger = $derived(app.store!.settings.deckTrigger);

  let unlisten: (() => void) | undefined;
  on<HidReport>("lab-report", (r) => {
    log.unshift(r);
    if (log.length > 500) log.length = 500;
  }).then((u) => (unlisten = u));

  onDestroy(() => {
    unlisten?.();
    if (listening) api.labStop();
  });

  async function scan() {
    error = "";
    try {
      interfaces = await api.labScan(showAll);
      scanned = true;
    } catch (e) {
      error = String(e);
    }
  }

  async function listen(i: HidInterface) {
    error = "";
    try {
      await api.labStop();
      await api.labListen(i.path);
      listening = i;
    } catch (e) {
      error = `Couldn't open ${i.path}: ${e}. On Linux, install the udev rule from the README. On Windows, mouse and keyboard interfaces can't be opened, only vendor ones.`;
    }
  }

  async function stop() {
    await api.labStop();
    listening = null;
  }

  async function useAsTrigger(r: HidReport) {
    if (!listening) return;
    // Up to the first 4 bytes is usually enough to tell a press from a release.
    const prefix = r.hex.split(" ").slice(0, 4).join(" ");
    const t = { vid: listening.vid, pid: listening.pid, usagePage: listening.usagePage, usage: listening.usage, prefix };
    await api.setDeckTrigger(t);
    app.store!.settings.deckTrigger = t;
  }

  async function clearTrigger() {
    await api.setDeckTrigger(null);
    app.store!.settings.deckTrigger = null;
  }

  async function copyLog() {
    const text = JSON.stringify({ interfaces, listening, reports: [...log].reverse() }, null, 2);
    await navigator.clipboard.writeText(text);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }

  async function send() {
    if (!listening) return;
    sendResult = "";
    try {
      await api.labSend(listening.path, sendHex, sendKind);
      sendResult = "Sent.";
    } catch (e) {
      sendResult = String(e);
    }
  }

  const time = (ms: number) => {
    const d = new Date(ms);
    return `${d.toLocaleTimeString([], { hour12: false })}.${String(d.getMilliseconds()).padStart(3, "0")}`;
  };

  const isVendor = (i: HidInterface) => i.usagePage >= 0xff00;
</script>

<section>
  <header class="head">
    <h2>Lab</h2>
    <p class="muted">Raw USB tools for decoding the mouse. The capture guide says what to record.</p>
  </header>

  <div class="row">
    <button type="button" class="btn primary" onclick={scan}>Scan</button>
    <label class="row muted">
      <input type="checkbox" class="switch" bind:checked={showAll} />
      Include non-Corsair devices
    </label>
  </div>

  {#if error}<p class="err">{error}</p>{/if}

  {#if scanned && !interfaces.length}
    <p class="muted empty">No Corsair interfaces found. Plug in the receiver or cable and scan again.</p>
  {:else if interfaces.length}
    <table>
      <thead>
        <tr><th>Product</th><th>VID:PID</th><th>Usage page</th><th>Interface</th><th></th></tr>
      </thead>
      <tbody>
        {#each interfaces as i (i.path)}
          <tr class:on={listening?.path === i.path}>
            <td>{i.product || "Unnamed"}<span class="path">{i.path}</span></td>
            <td>{hexByte(i.vid)}:{hexByte(i.pid)}</td>
            <td>
              {hexByte(i.usagePage)}
              {#if isVendor(i)}<span class="tag">vendor</span>{/if}
            </td>
            <td>{i.interfaceNumber}</td>
            <td class="act">
              {#if listening?.path === i.path}
                <button type="button" class="btn" onclick={stop}>Stop</button>
              {:else}
                <button type="button" class="btn" onclick={() => listen(i)}>Listen</button>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}

  <div class="logbar">
    <h3>Reports</h3>
    <span class="muted">{listening ? `Listening on ${hexByte(listening.usagePage)}` : "Not listening"}</span>
    <span class="spacer"></span>
    <button type="button" class="btn quiet" onclick={copyLog} disabled={!log.length && !interfaces.length}>{copied ? "Copied" : "Copy log"}</button>
    <button type="button" class="btn quiet" onclick={() => (log = [])} disabled={!log.length}>Clear</button>
  </div>

  <div class="log" role="log" aria-live="off">
    {#if !log.length}
      <p class="muted">Pick an interface and press Listen, then press a button on the mouse. Each report shows up here.</p>
    {/if}
    {#each log as r, n (r.ms + ":" + n)}
      <div class="line">
        <span class="t">{time(r.ms)}</span>
        <code>{r.hex}</code>
        <button type="button" class="btn quiet use" onclick={() => useAsTrigger(r)}>Open deck on this</button>
      </div>
    {/each}
  </div>

  <div class="trigger">
    <h3>Deck trigger</h3>
    {#if trigger}
      <p>
        The deck opens when {hexByte(trigger.vid)}:{hexByte(trigger.pid)} sends a report starting with
        <code>{trigger.prefix}</code>.
      </p>
      <button type="button" class="btn quiet danger" onclick={clearTrigger}>Remove trigger</button>
    {:else}
      <p class="muted">
        Built in: the deck opens on the Stream Deck button's own signal from the receiver. To use a different button,
        listen to an interface, press it, and choose “Open deck on this” on the report it sends.
      </p>
    {/if}
  </div>

  <details class="sendbox">
    <summary>Send a report</summary>
    <p class="hint">
      For testing commands from the captures. A wrong command can change settings on the mouse in ways Corsair Web Hub has to reset.
    </p>
    <label class="row muted">
      <input type="checkbox" class="switch" bind:checked={allowSend} />
      I understand, let me send reports
    </label>
    {#if allowSend}
      <div class="row">
        <select bind:value={sendKind} aria-label="Report type">
          <option value="output">Output report</option>
          <option value="feature">Feature report</option>
        </select>
        <input class="hex" placeholder="00 08 01 …  (first byte is the report ID)" bind:value={sendHex} aria-label="Bytes in hex" />
        <button type="button" class="btn" disabled={!listening || !sendHex.trim()} onclick={send}>Send to {listening ? hexByte(listening.usagePage) : "…"}</button>
      </div>
      {#if !listening}<p class="hint">Start listening on an interface first, so the reply shows up above.</p>{/if}
      {#if sendResult}<p class="muted">{sendResult}</p>{/if}
    {/if}
  </details>
</section>

<style>
  .head {
    display: grid;
    gap: 4px;
    margin-bottom: 24px;
  }

  .err {
    color: var(--danger);
    margin-top: 12px;
    max-width: 70ch;
  }

  .empty {
    margin-top: 16px;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    margin-top: 18px;
  }

  th {
    text-align: left;
    font-weight: 500;
    color: var(--fog);
    font-size: var(--t-sm);
    padding: 6px 10px;
  }

  td {
    padding: 8px 10px;
    border-top: 1px solid var(--seam);
    vertical-align: top;
  }

  tr.on td {
    background: var(--slate);
  }

  .path {
    display: block;
    color: var(--dim);
    font-size: var(--t-sm);
    word-break: break-all;
    user-select: text;
  }

  .tag {
    margin-left: 6px;
    color: var(--accent);
    font-size: var(--t-sm);
  }

  .act {
    text-align: right;
  }

  .logbar {
    display: flex;
    align-items: baseline;
    gap: 12px;
    margin-top: 32px;
  }

  .spacer {
    flex: 1;
  }

  .log {
    margin-top: 10px;
    height: 220px;
    overflow: auto;
    background: var(--groove);
    --cut: 12px;
    clip-path: polygon(var(--cut) 0, 100% 0, 100% calc(100% - var(--cut)), calc(100% - var(--cut)) 100%, 0 100%, 0 var(--cut));
    padding: 10px 14px;
    user-select: text;
  }

  .line {
    display: flex;
    gap: 16px;
    align-items: center;
    padding: 2px 0;
  }

  .t {
    color: var(--dim);
    font-size: var(--t-sm);
    flex: none;
  }

  code {
    font-family: ui-monospace, "Cascadia Mono", "DejaVu Sans Mono", monospace;
    font-size: 0.85rem;
  }

  .use {
    margin-left: auto;
    padding: 2px 8px;
    visibility: hidden;
  }

  .line:hover .use,
  .use:focus-visible {
    visibility: visible;
  }

  .trigger {
    margin-top: 32px;
    display: grid;
    gap: 8px;
    justify-items: start;
  }

  .sendbox {
    margin-top: 32px;
    border-top: 1px solid var(--seam);
    padding-top: 16px;
  }

  .sendbox summary {
    cursor: pointer;
    font-weight: 600;
  }

  .sendbox > * + * {
    margin-top: 12px;
  }

  .hex {
    flex: 1;
    min-width: 280px;
    font-family: ui-monospace, "Cascadia Mono", "DejaVu Sans Mono", monospace;
  }
</style>
