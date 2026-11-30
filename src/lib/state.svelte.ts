import { api, on } from "./api";
import { accentFrom } from "./mouse";
import type { ApplyReport, DeviceInfo, Profile, Settings, Store } from "./types";

export type Tab = "performance" | "lighting" | "buttons" | "deck" | "apps" | "lab" | "settings";

const TABS: Tab[] = ["performance", "lighting", "buttons", "deck", "apps", "lab", "settings"];

export type SaveState =
  | { kind: "idle" }
  | { kind: "saving" }
  | { kind: "saved"; pending: boolean }
  | { kind: "error"; message: string };

class AppModel {
  store = $state<Store | null>(null);
  device = $state<DeviceInfo | null>(null);
  /** True while the receiver or the mouse resets after a polling change. */
  reconnecting = $state(false);
  configPath = $state("");
  tab = $state<Tab>(TABS.includes(location.hash.slice(1) as Tab) ? (location.hash.slice(1) as Tab) : "performance");
  selectedButton = $state("forward");
  save = $state<SaveState>({ kind: "idle" });
  /** Name of the profile a button or a game just switched to, for a few seconds. */
  switched = $state("");
  #switchedTimer: ReturnType<typeof setTimeout> | undefined;

  /** The profile being edited is always the active one. */
  profile = $derived<Profile | null>(
    this.store?.profiles.find((p) => p.id === this.store!.activeProfile) ?? this.store?.profiles[0] ?? null,
  );

  accent = $derived.by(() => {
    const l = this.profile?.lighting;
    if (!l || l.effect === "off") return { accent: "hsl(214 14% 72%)", onAccent: "#15181d" };
    return accentFrom(l.color);
  });

  #timer: ReturnType<typeof setTimeout> | undefined;

  async load() {
    // The backend may still be starting; try for a few seconds.
    let snap;
    for (let attempt = 0; ; attempt++) {
      try {
        snap = await api.snapshot();
        break;
      } catch (e) {
        // Give the backend up to 30 seconds before showing the error.
        if (attempt >= 120) throw e;
        await new Promise((r) => setTimeout(r, 250));
      }
    }
    this.store = snap.store;
    this.device = snap.device;
    this.configPath = snap.configPath;
    // A window hidden in the tray can miss a switch; catch up when it's back.
    const editing = () => this.save.kind === "saving";
    window.addEventListener("focus", async () => {
      if (editing()) return;
      const snap = await api.snapshot();
      // Edits may have started while waiting; they win.
      if (!editing() && snap.store.activeProfile !== this.store?.activeProfile) {
        this.store = snap.store;
      }
    });
    on<string>("profile-changed", async (id) => {
      if (!this.store || this.store.activeProfile === id) return;
      // Save pending edits to the old profile before following the switch.
      if (this.save.kind === "saving") await this.flush();
      this.store.activeProfile = id;
      this.switched = this.store.profiles.find((p) => p.id === id)?.name ?? "";
      clearTimeout(this.#switchedTimer);
      this.#switchedTimer = setTimeout(() => (this.switched = ""), 4000);
    });
    on("store-changed", async () => {
      // The backend copied the mouse's own settings in; show them.
      const snap = await api.snapshot();
      this.store = snap.store;
      this.device = snap.device;
    });
    on("device-reconnecting", () => {
      this.reconnecting = true;
    });
    on<DeviceInfo>("device-changed", (info) => {
      this.device = info;
      this.reconnecting = false;
    });
    on<string>("action-error", (message) => {
      this.save = { kind: "error", message };
    });
    setInterval(async () => {
      this.device = await api.refreshDevice();
    }, 5000);
  }

  /** Call after changing anything on `profile`. Saves shortly after the last change. */
  touch() {
    this.save = { kind: "saving" };
    clearTimeout(this.#timer);
    // Every save is written to the mouse's memory, so wait until adjusting stops.
    this.#timer = setTimeout(() => this.flush(), 700);
  }

  async flush() {
    clearTimeout(this.#timer);
    if (!this.profile) return;
    try {
      const report = await api.saveProfile($state.snapshot(this.profile));
      this.save = { kind: "saved", pending: isPending(report) };
      const failed = Object.values(report).find((s) => s.status === "failed");
      if (failed && failed.status === "failed") this.save = { kind: "error", message: failed.message };
    } catch (e) {
      this.save = { kind: "error", message: String(e) };
    }
  }

  async switchProfile(id: string) {
    if (!this.store) return;
    await this.flush();
    const report = await api.setActiveProfile(id);
    this.store.activeProfile = id;
    this.save = { kind: "saved", pending: isPending(report) };
  }

  async createProfile(name: string, copyActive: boolean) {
    if (!this.store) return;
    const p = await api.createProfile(name, copyActive ? this.store.activeProfile : null);
    this.store.profiles.push(p);
    await this.switchProfile(p.id);
  }

  async deleteProfile(id: string) {
    if (!this.store) return;
    try {
      await api.deleteProfile(id);
      const snap = await api.snapshot();
      this.store = snap.store;
    } catch (e) {
      this.save = { kind: "error", message: String(e) };
    }
  }

  async linkApp(profileId: string, exe: string) {
    if (this.save.kind === "saving") await this.flush();
    try {
      this.store = await api.linkApp(profileId, exe);
      return null;
    } catch (e) {
      return String(e);
    }
  }

  async unlinkApp(profileId: string, exe: string) {
    if (this.save.kind === "saving") await this.flush();
    this.store = await api.unlinkApp(profileId, exe);
  }

  async saveSettings(settings: Settings) {
    if (!this.store) return;
    try {
      await api.saveSettings($state.snapshot(settings));
      this.store.settings = settings;
      this.save = { kind: "saved", pending: false };
      return null;
    } catch (e) {
      return String(e);
    }
  }
}

function isPending(r: ApplyReport) {
  return Object.values(r).some((s) => s.status === "pending");
}

export const app = new AppModel();
