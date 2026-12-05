// Talks to the Rust side. When the UI runs in a plain browser (npm run dev
// without Tauri), a small in-memory stand-in answers instead so the UI can
// be worked on anywhere.

import type {
  Action,
  ApplyReport,
  BackupInfo,
  DeviceInfo,
  HidInterface,
  HidReport,
  Profile,
  ReportTrigger,
  Settings,
  Snapshot,
  Store,
} from "./types";

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

type Unlisten = () => void;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core");
    return invoke<T>(cmd, args);
  }
  return mock(cmd, args ?? {}) as Promise<T>;
}

export async function on<T>(event: string, handler: (payload: T) => void): Promise<Unlisten> {
  if (inTauri) {
    const { listen } = await import("@tauri-apps/api/event");
    return listen<T>(event, (e) => handler(e.payload));
  }
  const list = (mockListeners[event] ??= []);
  const h = handler as (p: unknown) => void;
  list.push(h);
  return () => list.splice(list.indexOf(h), 1);
}

export const api = {
  snapshot: () => call<Snapshot>("get_snapshot"),
  saveProfile: (profile: Profile) => call<ApplyReport>("save_profile", { profile }),
  createProfile: (name: string, copyFrom: string | null) =>
    call<Profile>("create_profile", { name, copyFrom }),
  deleteProfile: (id: string) => call<void>("delete_profile", { id }),
  setActiveProfile: (id: string) => call<ApplyReport>("set_active_profile", { id }),
  saveSettings: (settings: Settings) => call<void>("save_settings", { settings }),
  refreshDevice: () => call<DeviceInfo>("refresh_device"),
  runAction: (action: Action) => call<void>("run_action", { action }),
  pressDeckKey: (page: number, index: number) => call<void>("press_deck_key", { page, index }),
  toggleDeck: () => call<void>("toggle_deck_window"),
  hideDeck: () => call<void>("hide_deck_window"),
  labScan: (all: boolean) => call<HidInterface[]>("lab_scan", { all }),
  labListen: (path: string) => call<void>("lab_listen", { path }),
  labStop: () => call<void>("lab_stop"),
  labSend: (path: string, hex: string, kind: "output" | "feature") =>
    call<void>("lab_send", { path, hex, kind }),
  setDeckTrigger: (trigger: ReportTrigger | null) => call<void>("set_deck_trigger", { trigger }),
  recentApps: () => call<string[]>("recent_apps"),
  linkApp: (profileId: string, exe: string) => call<Store>("link_app", { profileId, exe }),
  unlinkApp: (profileId: string, exe: string) => call<Store>("unlink_app", { profileId, exe }),
  mouseBackups: () => call<BackupInfo[]>("mouse_backups"),
  backUpMouse: () => call<BackupInfo>("back_up_mouse"),
  restoreMouse: (file: string) => call<number>("restore_mouse", { file }),
};

// ---------------------------------------------------------------------------
// Browser stand-in

const mockListeners: Record<string, ((p: unknown) => void)[]> = {};
const emit = (event: string, payload: unknown) => mockListeners[event]?.forEach((h) => h(payload));

export function defaultProfile(id: string, name: string): Profile {
  const keys: Profile["deck"]["pages"][number]["keys"] = Array(15).fill(null);
  keys[0] = { label: "Play / pause", glyph: "⏯", color: "#3fa7ff", action: { type: "media", key: "playPause" } };
  keys[1] = { label: "Previous", glyph: "⏮", color: "#3fa7ff", action: { type: "media", key: "previous" } };
  keys[2] = { label: "Next", glyph: "⏭", color: "#3fa7ff", action: { type: "media", key: "next" } };
  keys[3] = { label: "Mute", glyph: "🔇", color: "#ff5b4f", action: { type: "media", key: "mute" } };
  keys[5] = { label: "Screenshot", glyph: "✂", color: "#ffc23d", action: { type: "hotkey", keys: ["Meta", "Shift", "S"] } };
  keys[6] = { label: "Task manager", glyph: "⚙", color: "#9b7bff", action: { type: "hotkey", keys: ["Ctrl", "Shift", "Escape"] } };
  return {
    id,
    name,
    performance: {
      dpiStages: [
        { dpi: 400, color: "#ff0000", enabled: true },
        { dpi: 800, color: "#ff7f00", enabled: true },
        { dpi: 1200, color: "#ffff00", enabled: true },
        { dpi: 1600, color: "#00ff00", enabled: true },
        { dpi: 3200, color: "#0000ff", enabled: true },
      ],
      activeStage: 1,
      sniperDpi: 200,
      pollingHz: null,
      liftOff: "low",
      angleSnap: false,
      sleepAfter: 15,
    },
    lighting: {
      effect: "static",
      color: "#3fa7ff",
      color2: "#ff5b4f",
      brightness: 70,
      speed: 50,
      offOnBattery: false,
      powerSavingSleep: 1,
      motionSense: false,
      colorMode: "random",
      direction: "right",
    },
    buttons: { streamDeck: { type: "openDeck" }, profile: { type: "nextProfile" } },
    deck: { cols: 5, rows: 3, pages: [{ name: "Main", keys }] },
    apps: [],
  };
}

const MOCK_KEY = "nightdeck-mock-store";
let mockStore: Store = (() => {
  try {
    const saved = localStorage.getItem(MOCK_KEY);
    if (saved) {
      const s = JSON.parse(saved) as Store;
      s.profiles.forEach((p) => (p.apps ??= []));
      s.settings.autoSwitch ??= true;
      s.settings.fallbackProfile ??= null;
      s.settings.mouseImported ??= false;
      s.settings.buttonsImported ??= false;
      s.settings.pollingHz ??= s.profiles.find((p) => p.id === s.activeProfile)?.performance.pollingHz ?? 1000;
      s.profiles.forEach((p) => {
        if ((p.lighting.effect as string) === "breathing") p.lighting.effect = "colorPulse";
      });
      return s;
    }
  } catch {
    /* fall through */
  }
  return {
    settings: {
      deckShortcut: "Ctrl+Alt+D",
      closeToTray: true,
      obs: { host: "localhost", port: 4455, password: "" },
      deckTrigger: null,
      forceMock: false,
      autoSwitch: true,
      fallbackProfile: null,
      mouseImported: false,
      buttonsImported: false,
      pollingHz: 1000,
    },
    activeProfile: "default",
    profiles: [defaultProfile("default", "Everyday")],
  };
})();

const persist = () => {
  try {
    localStorage.setItem(MOCK_KEY, JSON.stringify(mockStore));
  } catch {
    /* storage unavailable; keep it in memory */
  }
};

const mockDevice: DeviceInfo = {
  name: "Nightsword v2 (simulated)",
  connection: "simulated",
  vid: 0x1b1c,
  pid: 0,
  firmware: null,
  firmwareTested: true,
  asleep: false,
  protocolReady: true,
  battery: { percent: 86, charging: false },
  pollingHz: 1000,
  factoryReset: false,
};

const sent: ApplyReport = { performance: { status: "sent" }, lighting: { status: "sent" }, buttons: { status: "sent" } };
let listenTimer: ReturnType<typeof setInterval> | undefined;
const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));

async function mock(cmd: string, a: Record<string, unknown>): Promise<unknown> {
  switch (cmd) {
    case "get_snapshot":
      return { store: clone(mockStore), device: mockDevice, configPath: "(browser preview, saved in localStorage)" };
    case "mouse_backups":
      return [];
    case "back_up_mouse":
    case "restore_mouse":
      throw new Error("No mouse is connected.");
    case "save_profile": {
      const p = a.profile as Profile;
      mockStore.profiles = mockStore.profiles.map((x) => (x.id === p.id ? clone(p) : x));
      persist();
      return sent;
    }
    case "create_profile": {
      const src = mockStore.profiles.find((p) => p.id === a.copyFrom);
      const id = `p${Date.now()}`;
      const p = src ? { ...clone(src), id, name: a.name as string } : defaultProfile(id, a.name as string);
      mockStore.profiles.push(p);
      persist();
      return clone(p);
    }
    case "delete_profile":
      if (mockStore.profiles.length === 1) throw "You need at least one profile.";
      mockStore.profiles = mockStore.profiles.filter((p) => p.id !== a.id);
      if (mockStore.activeProfile === a.id) mockStore.activeProfile = mockStore.profiles[0].id;
      persist();
      return;
    case "set_active_profile":
      mockStore.activeProfile = a.id as string;
      persist();
      emit("profile-changed", a.id);
      return sent;
    case "save_settings":
      mockStore.settings = clone(a.settings as Settings);
      mockDevice.pollingHz = mockStore.settings.pollingHz;
      persist();
      return;
    case "set_deck_trigger":
      mockStore.settings.deckTrigger = (a.trigger as ReportTrigger | null) ?? null;
      persist();
      return;
    case "recent_apps":
      return ["Warframe.x64.exe", "Discord.exe", "obs64.exe", "chrome.exe", "explorer.exe"];
    case "link_app":
    case "unlink_app": {
      const exe = (a.exe as string).trim().split(/[\\/]/).pop()!.trim();
      if (!exe) throw "Enter a program name, like Warframe.x64.exe.";
      const key = exe.toLowerCase();
      for (const p of mockStore.profiles) {
        p.apps = p.apps.filter((x) => x.toLowerCase() !== key);
        if (cmd === "link_app" && p.id === a.profileId) p.apps.push(exe);
      }
      persist();
      return clone(mockStore);
    }
    case "refresh_device":
      return mockDevice;
    case "lab_scan":
      return [
        { path: "/dev/hidraw3", vid: 0x1b1c, pid: 0x2b1b, product: "CORSAIR SLIPSTREAM v2 WIRELESS USB Receiver", usagePage: 0x0001, usage: 0x02, interfaceNumber: 0 },
        { path: "/dev/hidraw4", vid: 0x1b1c, pid: 0x2b1b, product: "CORSAIR SLIPSTREAM v2 WIRELESS USB Receiver", usagePage: 0xff42, usage: 0x01, interfaceNumber: 1 },
        { path: "/dev/hidraw5", vid: 0x1b1c, pid: 0x2b1b, product: "CORSAIR SLIPSTREAM v2 WIRELESS USB Receiver", usagePage: 0xff42, usage: 0x02, interfaceNumber: 2 },
      ] satisfies HidInterface[];
    case "lab_listen":
      clearInterval(listenTimer);
      listenTimer = setInterval(() => {
        const press = Math.random() > 0.6;
        const r: HidReport = {
          ms: Date.now(),
          path: a.path as string,
          hex: press ? "01 00 00 02 00 04 00 00" : "01 00 00 02 00 00 00 00",
        };
        emit("lab-report", r);
      }, 1400);
      return;
    case "lab_stop":
      clearInterval(listenTimer);
      return;
    case "lab_send":
    case "run_action":
    case "press_deck_key":
    case "toggle_deck_window":
    case "hide_deck_window":
      console.info("[preview]", cmd, a);
      return;
  }
  throw `Unknown command ${cmd}`;
}
