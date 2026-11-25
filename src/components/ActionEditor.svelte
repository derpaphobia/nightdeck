<script lang="ts">
  import ActionEditor from "./ActionEditor.svelte";
  import KeyCapture from "./KeyCapture.svelte";
  import { MEDIA_LABELS } from "../lib/mouse";
  import type { Action, MediaKey, ObsOp, Profile } from "../lib/types";

  interface Props {
    action: Action;
    onchange: (a: Action) => void;
    profiles: Profile[];
    nested?: boolean;
  }
  let { action, onchange, profiles, nested = false }: Props = $props();

  const TYPES: { value: Action["type"]; label: string }[] = [
    { value: "none", label: "Nothing" },
    { value: "hotkey", label: "Keyboard shortcut" },
    { value: "media", label: "Media key" },
    { value: "launch", label: "Open an app" },
    { value: "openUrl", label: "Open a website" },
    { value: "text", label: "Type text" },
    { value: "obs", label: "OBS" },
    { value: "command", label: "Run a command" },
    { value: "switchProfile", label: "Switch profile" },
    { value: "sequence", label: "Several actions" },
  ];

  function fresh(type: Action["type"]): Action {
    switch (type) {
      case "none":
        return { type };
      case "hotkey":
        return { type, keys: [] };
      case "media":
        return { type, key: "playPause" };
      case "launch":
        return { type, path: "", args: [] };
      case "openUrl":
        return { type, url: "https://" };
      case "text":
        return { type, text: "" };
      case "obs":
        return { type, action: { op: "toggleRecord" } };
      case "command":
        return { type, command: "" };
      case "switchProfile":
        return { type, id: profiles[0]?.id ?? "" };
      case "sequence":
        return { type, steps: [{ type: "hotkey", keys: [] }], delayMs: 50 };
    }
  }

  const types = $derived(nested ? TYPES.filter((t) => t.value !== "sequence") : TYPES);

  function setObs(op: ObsOp["op"]) {
    const next: ObsOp =
      op === "setScene" ? { op, scene: "" } : op === "toggleMute" ? { op, input: "Mic/Aux" } : { op };
    onchange({ type: "obs", action: next });
  }
</script>

<div class="editor">
  <select
    aria-label="What it does"
    value={action.type}
    onchange={(e) => onchange(fresh(e.currentTarget.value as Action["type"]))}
  >
    {#each types as t (t.value)}
      <option value={t.value}>{t.label}</option>
    {/each}
  </select>

  {#if action.type === "hotkey"}
    <KeyCapture keys={action.keys} onchange={(keys) => onchange({ type: "hotkey", keys })} />
  {:else if action.type === "media"}
    <select
      aria-label="Media key"
      value={action.key}
      onchange={(e) => onchange({ type: "media", key: e.currentTarget.value as MediaKey })}
    >
      {#each Object.entries(MEDIA_LABELS) as [k, label] (k)}
        <option value={k}>{label}</option>
      {/each}
    </select>
  {:else if action.type === "launch"}
    {@const a = action}
    <input
      placeholder="C:\Games\Warframe\Warframe.exe or /usr/bin/steam"
      value={a.path}
      oninput={(e) => onchange({ ...a, path: e.currentTarget.value })}
      aria-label="Program path"
    />
    <input
      placeholder="Arguments, separated by spaces (optional)"
      value={a.args.join(" ")}
      oninput={(e) => onchange({ ...a, args: e.currentTarget.value.split(" ").filter(Boolean) })}
      aria-label="Arguments"
    />
  {:else if action.type === "openUrl"}
    <input value={action.url} oninput={(e) => onchange({ type: "openUrl", url: e.currentTarget.value })} aria-label="Address" />
  {:else if action.type === "text"}
    <textarea rows="2" value={action.text} oninput={(e) => onchange({ type: "text", text: e.currentTarget.value })} aria-label="Text to type"></textarea>
  {:else if action.type === "command"}
    <input
      placeholder="e.g. shutdown /s /t 0"
      value={action.command}
      oninput={(e) => onchange({ type: "command", command: e.currentTarget.value })}
      aria-label="Command"
    />
    <p class="hint">Runs through cmd on Windows and sh on Linux.</p>
  {:else if action.type === "obs"}
    {@const op = action.action}
    <select aria-label="OBS action" value={op.op} onchange={(e) => setObs(e.currentTarget.value as ObsOp["op"])}>
      <option value="toggleRecord">Start or stop recording</option>
      <option value="toggleStream">Start or stop streaming</option>
      <option value="setScene">Switch scene</option>
      <option value="toggleMute">Mute or unmute a source</option>
    </select>
    {#if op.op === "setScene"}
      <input placeholder="Scene name" value={op.scene} oninput={(e) => onchange({ type: "obs", action: { op: "setScene", scene: e.currentTarget.value } })} aria-label="Scene name" />
    {:else if op.op === "toggleMute"}
      <input placeholder="Source name" value={op.input} oninput={(e) => onchange({ type: "obs", action: { op: "toggleMute", input: e.currentTarget.value } })} aria-label="Source name" />
    {/if}
  {:else if action.type === "switchProfile"}
    <select aria-label="Profile" value={action.id} onchange={(e) => onchange({ type: "switchProfile", id: e.currentTarget.value })}>
      {#each profiles as p (p.id)}
        <option value={p.id}>{p.name}</option>
      {/each}
    </select>
  {:else if action.type === "sequence"}
    {@const seq = action}
    <ol class="steps">
      {#each seq.steps as step, i (i)}
        <li>
          <ActionEditor
            nested
            {profiles}
            action={step}
            onchange={(a) => onchange({ ...seq, steps: seq.steps.map((s, j) => (j === i ? a : s)) })}
          />
          <button type="button" class="btn quiet" onclick={() => onchange({ ...seq, steps: seq.steps.filter((_, j) => j !== i) })}>Remove</button>
        </li>
      {/each}
    </ol>
    <div class="row">
      <button type="button" class="btn" onclick={() => onchange({ ...seq, steps: [...seq.steps, { type: "hotkey", keys: [] }] })}>Add step</button>
      <label class="row muted">
        Wait
        <input type="number" min="0" step="10" style="width: 80px" value={seq.delayMs} oninput={(e) => onchange({ ...seq, delayMs: Number(e.currentTarget.value) })} />
        ms between steps
      </label>
    </div>
  {/if}
</div>

<style>
  .editor {
    display: grid;
    gap: 10px;
    max-width: 520px;
  }

  .editor > select {
    justify-self: start;
    min-width: min(220px, 100%);
    max-width: 100%;
  }

  .steps {
    margin: 0;
    padding-left: 22px;
    display: grid;
    gap: 12px;
  }

  .steps li {
    display: flex;
    gap: 8px;
    align-items: flex-start;
  }

  .steps li::marker {
    color: var(--fog);
  }
</style>
