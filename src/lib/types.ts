// Mirrors the Rust types in src-tauri/src. Keep the two in step.

export type MediaKey = "playPause" | "next" | "previous" | "volumeUp" | "volumeDown" | "mute";

export type ObsOp =
  | { op: "setScene"; scene: string }
  | { op: "toggleRecord" }
  | { op: "toggleStream" }
  | { op: "toggleMute"; input: string };

export type Action =
  | { type: "none" }
  | { type: "launch"; path: string; args: string[] }
  | { type: "openUrl"; url: string }
  | { type: "hotkey"; keys: string[] }
  | { type: "text"; text: string }
  | { type: "media"; key: MediaKey }
  | { type: "command"; command: string }
  | { type: "obs"; action: ObsOp }
  | { type: "switchProfile"; id: string }
  | { type: "sequence"; steps: Action[]; delayMs: number };

export interface DpiStage {
  dpi: number;
  color: string;
  enabled: boolean;
}

export type LiftOff = "low" | "medium" | "high";

export interface Performance {
  dpiStages: DpiStage[];
  activeStage: number;
  sniperDpi: number;
  /** Polling rate while a program linked to this profile runs. null = same as normal. */
  pollingHz: number | null;
  liftOff: LiftOff;
  angleSnap: boolean;
  /** Minutes without use before the mouse sleeps; null = never. */
  sleepAfter: number | null;
}

export type Effect = "static" | "rainbow" | "colorShift" | "colorPulse" | "watercolor" | "horizon" | "off";

export type ColorMode = "random" | "alternating";
export type Direction = "up" | "down" | "left" | "right";

export interface Lighting {
  effect: Effect;
  color: string;
  color2: string;
  brightness: number;
  /** 0–100; the mouse has slow, medium and fast. */
  speed: number;
  /** Web Hub's "Power saving mode": lights off, and the mouse sleeps after `powerSavingSleep` minutes. */
  offOnBattery: boolean;
  powerSavingSleep: number;
  /** Web Hub's "Motion sense power saving": lights off while the mouse moves. */
  motionSense: boolean;
  /** Colour shift and colour pulse. */
  colorMode: ColorMode;
  /** Horizon. */
  direction: Direction;
}

export type Binding =
  | { type: "default" }
  | { type: "disabled" }
  | { type: "mouse"; button: string }
  | { type: "hotkey"; keys: string[] }
  | { type: "dpiUp" }
  | { type: "dpiDown" }
  | { type: "dpiCycle" }
  | { type: "nextProfile" }
  | { type: "dpiShift"; dpi: number }
  | { type: "openDeck" }
  | { type: "action"; action: Action };

export interface DeckKey {
  label: string;
  glyph: string;
  color: string;
  action: Action;
}

export interface DeckPage {
  name: string;
  keys: (DeckKey | null)[];
}

export interface Deck {
  cols: number;
  rows: number;
  pages: DeckPage[];
}

export interface Profile {
  id: string;
  name: string;
  performance: Performance;
  lighting: Lighting;
  buttons: Record<string, Binding>;
  deck: Deck;
  /** Program file names that switch to this profile, e.g. "Warframe.x64.exe". */
  apps: string[];
}

export interface ReportTrigger {
  vid: number;
  pid: number;
  usagePage: number;
  usage?: number | null;
  prefix: string;
}

export interface Settings {
  deckShortcut: string;
  closeToTray: boolean;
  obs: { host: string; port: number; password: string };
  deckTrigger: ReportTrigger | null;
  forceMock: boolean;
  autoSwitch: boolean;
  /** Profile used when no linked app is in front. null = the first profile. */
  fallbackProfile: string | null;
  mouseImported: boolean;
  buttonsImported: boolean;
  /** The normal polling rate. */
  pollingHz: number;
}

export interface Store {
  settings: Settings;
  activeProfile: string;
  profiles: Profile[];
}

export type Connection = "simulated" | "receiver" | "cable" | "bluetooth";

/** A copy of the files on the mouse (src-tauri/src/backup.rs). */
export interface BackupInfo {
  file: string;
  /** e.g. "2026-11-30 14:05:09Z" */
  made: string;
  files: number;
  firmware: string | null;
  /** False for a copy of a mouse that had reset itself: it has no profile list. */
  restorable: boolean;
}

export interface DeviceInfo {
  name: string;
  connection: Connection;
  vid: number;
  pid: number;
  firmware: string | null;
  /** False when the firmware is one Nightdeck hasn't been tested with. */
  firmwareTested: boolean;
  protocolReady: boolean;
  battery: { percent: number; charging: boolean } | null;
  /** The receiver is there but the mouse is asleep or switched off. */
  asleep: boolean;
  /** The polling rate right now (the receiver's, or the cable's). */
  pollingHz: number | null;
  /** The mouse reset itself to factory settings; nothing is sent to it until a backup is restored. */
  factoryReset: boolean;
}

export interface Snapshot {
  store: Store;
  device: DeviceInfo;
  configPath: string;
}

export type SendStatus = { status: "sent" } | { status: "pending" } | { status: "failed"; message: string };

export interface ApplyReport {
  performance: SendStatus;
  lighting: SendStatus;
  buttons: SendStatus;
}

export interface ForegroundApp {
  exe: string;
  title: string;
}

export interface HidInterface {
  path: string;
  vid: number;
  pid: number;
  product: string;
  usagePage: number;
  usage: number;
  interfaceNumber: number;
}

export interface HidReport {
  ms: number;
  path: string;
  hex: string;
}
