<script lang="ts">
  // Shown when the mouse reset itself to factory settings (docs/PROTOCOL.md):
  // its profile list is empty, so Nightdeck sends it nothing until a backup
  // is put back.
  import { api } from "../lib/api";
  import type { BackupInfo } from "../lib/types";

  let backup = $state<BackupInfo | null>(null);
  let busy = $state(false);
  let error = $state("");

  // The newest copy that can be restored.
  api
    .mouseBackups()
    .then((list) => (backup = list.find((b) => b.restorable) ?? null))
    .catch(() => (backup = null));

  async function restore() {
    if (!backup) return;
    busy = true;
    error = "";
    try {
      await api.restoreMouse(backup.file);
    } catch (e) {
      error = String(e).replace(/^Error: /, "");
    }
    busy = false;
  }
</script>

<div class="notice reset" role="alert">
  <p>
    Your mouse reset itself to factory settings, so Nightdeck isn't sending it anything. Its Stream Deck button types
    Ctrl+Alt+F12 again, which locks the keyboard in League until you press it again.
  </p>
  {#if backup}
    <button type="button" class="btn primary" disabled={busy} onclick={restore}>
      {busy ? "Restoring…" : `Restore the backup from ${backup.made.replace("Z", " UTC")}`}
    </button>
  {:else}
    <p>There's no backup to restore. Set the mouse up again in Corsair Web Hub.</p>
  {/if}
  {#if error}<p class="err">{error}</p>{/if}
</div>

<style>
  .notice {
    display: grid;
    gap: 8px;
    justify-items: start;
    font-size: var(--t-sm);
    color: var(--frost);
    border-left: 2px solid var(--danger);
    padding-left: 10px;
  }

  .err {
    color: var(--danger);
  }
</style>
