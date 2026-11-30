// Auto-update (#15): the installed app asks GitHub for latest.json in the
// newest published release, signed with the owner's updater key. Drafts
// and pre-releases are never offered.

import { inTauri } from "./api";

interface Found {
  version: string;
  install: () => Promise<void>;
}

export const updates = $state<{ available: Found | null; checking: boolean; installing: boolean; message: string }>({
  available: null,
  checking: false,
  installing: false,
  message: "",
});

/** Looks for a newer version. `quiet` (the check at startup) says nothing unless one is found. */
export async function checkForUpdates(quiet = false) {
  if (!inTauri) {
    if (!quiet) updates.message = "Updates are checked in the installed app.";
    return;
  }
  updates.checking = true;
  updates.message = "";
  try {
    const { check } = await import("@tauri-apps/plugin-updater");
    const update = await check();
    if (update) {
      updates.available = {
        version: update.version,
        install: async () => {
          await update.downloadAndInstall();
          const { relaunch } = await import("@tauri-apps/plugin-process");
          await relaunch();
        },
      };
    } else if (!quiet) {
      updates.message = "Nightdeck is up to date.";
    }
  } catch (e) {
    if (!quiet) updates.message = checkError(String(e));
  }
  updates.checking = false;
}

/** What a failed check means for the user. The updater's own messages are technical. */
export function checkError(e: string): string {
  const unreachable = /release JSON|error sending request|dns|timed out|connect/i.test(e);
  return unreachable
    ? "Couldn't reach the update server. Check the internet connection, or try again later."
    : `Couldn't check for updates: ${e.replace(/^Error: /, "")}`;
}

/** Downloads the update, installs it and starts the new version. */
export async function installUpdate() {
  if (!updates.available || updates.installing) return;
  updates.installing = true;
  updates.message = "";
  try {
    await updates.available.install();
  } catch (e) {
    updates.message = `The update didn't install: ${String(e).replace(/^Error: /, "")}`;
    updates.installing = false;
  }
}
