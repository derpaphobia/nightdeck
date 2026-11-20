<script lang="ts">
  interface Props {
    keys: string[];
    onchange: (keys: string[]) => void;
  }
  let { keys, onchange }: Props = $props();

  let recording = $state(false);

  const MODS = ["Ctrl", "Alt", "Shift", "Meta"];

  function keyName(e: KeyboardEvent): string | null {
    const map: Record<string, string> = {
      Control: "Ctrl",
      Alt: "Alt",
      AltGraph: "Alt",
      Shift: "Shift",
      Meta: "Meta",
      OS: "Meta",
      " ": "Space",
      ArrowUp: "Up",
      ArrowDown: "Down",
      ArrowLeft: "Left",
      ArrowRight: "Right",
      Escape: "Escape",
      Enter: "Enter",
    };
    if (map[e.key]) return map[e.key];
    if (/^F\d{1,2}$/.test(e.key)) return e.key;
    // Use the physical key for letters and digits so layouts and Shift don't change it.
    if (/^Key[A-Z]$/.test(e.code)) return e.code.slice(3);
    if (/^Digit\d$/.test(e.code)) return e.code.slice(5);
    if (e.key.length === 1) return e.key.toUpperCase();
    return e.key;
  }

  function onkeydown(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    const k = keyName(e);
    if (!k) return;
    const mods = MODS.filter(
      (m) => (m === "Ctrl" && e.ctrlKey) || (m === "Alt" && e.altKey) || (m === "Shift" && e.shiftKey) || (m === "Meta" && e.metaKey),
    );
    if (MODS.includes(k)) {
      onchange(mods); // show modifiers while held
      return;
    }
    onchange([...mods, k]);
    recording = false;
  }
</script>

<div class="capture">
  <button
    type="button"
    class="box"
    class:recording
    onclick={() => (recording = !recording)}
    onkeydown={onkeydown}
    onblur={() => (recording = false)}
  >
    {#if keys.length}
      {#each keys as k, i}
        {#if i > 0}<span class="plus">+</span>{/if}<kbd>{k}</kbd>
      {/each}
    {:else}
      <span class="muted">{recording ? "Press the keys" : "Click, then press the keys"}</span>
    {/if}
  </button>
  {#if recording}
    <span class="hint">Recording. Press the combination now.</span>
  {:else if keys.length}
    <button type="button" class="btn quiet" onclick={() => onchange([])}>Clear</button>
  {/if}
</div>

<style>
  .capture {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .box {
    min-width: 220px;
    min-height: 38px;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 6px 10px;
    border: 1px solid var(--seam);
    border-radius: var(--r-control);
    background: var(--basalt);
    cursor: pointer;
    text-align: left;
  }

  .box.recording {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px color-mix(in oklab, var(--accent) 25%, transparent);
  }

  .plus {
    color: var(--dim);
  }
</style>
