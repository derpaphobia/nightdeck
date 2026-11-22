import type { Action, Binding, Profile } from "./types";

export interface ButtonDef {
  id: string;
  name: string;
  /** Left click can't be remapped, so you can't lock yourself out. */
  locked?: boolean;
}

// The Nightsword v2's 11 buttons, as found in the USB captures.
export const BUTTONS: ButtonDef[] = [
  { id: "left", name: "Left click", locked: true },
  { id: "right", name: "Right click" },
  { id: "middle", name: "Wheel click" },
  { id: "tiltLeft", name: "Wheel tilt left" },
  { id: "tiltRight", name: "Wheel tilt right" },
  { id: "profile", name: "Profile button" },
  { id: "dpiUp", name: "DPI up" },
  { id: "dpiDown", name: "DPI down" },
  { id: "forward", name: "Side, front" },
  { id: "back", name: "Side, back" },
  { id: "streamDeck", name: "Stream Deck button" },
];

export const FACTORY: Record<string, string> = {
  left: "Left click",
  right: "Right click",
  middle: "Middle click",
  tiltLeft: "Scroll left",
  tiltRight: "Scroll right",
  profile: "Next profile",
  dpiUp: "DPI up",
  dpiDown: "DPI down",
  forward: "Forward",
  back: "Back",
  streamDeck: "Open deck",
};

export const MOUSE_BUTTONS = ["left", "right", "middle", "back", "forward"];

export function keysLabel(keys: string[]): string {
  return keys.length ? keys.join(" + ") : "No keys yet";
}

export function describeAction(a: Action, profiles: Profile[] = []): string {
  switch (a.type) {
    case "none":
      return "Does nothing";
    case "launch":
      return a.path ? `Open ${a.path.split(/[\\/]/).pop()}` : "Open an app";
    case "openUrl":
      return a.url ? `Open ${a.url.replace(/^https?:\/\//, "")}` : "Open a website";
    case "hotkey":
      return keysLabel(a.keys);
    case "text":
      return a.text ? `Type “${a.text.slice(0, 24)}”` : "Type text";
    case "media":
      return MEDIA_LABELS[a.key];
    case "command":
      return a.command ? `Run ${a.command.slice(0, 28)}` : "Run a command";
    case "obs":
      switch (a.action.op) {
        case "setScene":
          return `OBS scene ${a.action.scene || "…"}`;
        case "toggleRecord":
          return "OBS start/stop recording";
        case "toggleStream":
          return "OBS start/stop stream";
        case "toggleMute":
          return `OBS mute ${a.action.input || "…"}`;
      }
      break;
    case "switchProfile":
      return `Switch to ${profiles.find((p) => p.id === a.id)?.name ?? "a profile"}`;
    case "sequence":
      return `${a.steps.length} steps`;
  }
  return "";
}

export const MEDIA_LABELS = {
  playPause: "Play / pause",
  next: "Next track",
  previous: "Previous track",
  volumeUp: "Volume up",
  volumeDown: "Volume down",
  mute: "Mute",
} as const;

export function describeBinding(id: string, b: Binding | undefined, profiles: Profile[]): string {
  if (!b || b.type === "default") return FACTORY[id] ?? "Default";
  switch (b.type) {
    case "disabled":
      return "Off";
    case "mouse":
      return `${b.button[0].toUpperCase()}${b.button.slice(1)} click`;
    case "hotkey":
      return keysLabel(b.keys);
    case "nextProfile":
      return "Next Nightdeck profile";
    case "dpiUp":
      return "DPI up";
    case "dpiDown":
      return "DPI down";
    case "dpiCycle":
      return "Next DPI stage";
    case "dpiShift":
      return `Hold for ${b.dpi} DPI`;
    case "openDeck":
      return "Open deck";
    case "action":
      return describeAction(b.action, profiles);
  }
}

// ---------- Colour ----------

function hexToRgb(hex: string): [number, number, number] {
  const h = hex.replace("#", "");
  const n = parseInt(h.length === 3 ? h.split("").map((c) => c + c).join("") : h, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function rgbToHsl([r, g, b]: [number, number, number]): [number, number, number] {
  r /= 255;
  g /= 255;
  b /= 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  const h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, s, l];
}

/**
 * The UI's accent follows the mouse's lighting colour, nudged into a range
 * that stays readable on the dark background.
 */
export function accentFrom(hex: string): { accent: string; onAccent: string } {
  const [h, s, l] = rgbToHsl(hexToRgb(hex));
  const L = Math.min(0.78, Math.max(0.6, l));
  const S = Math.min(1, s);
  return {
    accent: `hsl(${h.toFixed(0)} ${(S * 100).toFixed(0)}% ${(L * 100).toFixed(0)}%)`,
    onAccent: "#15181d",
  };
}

export function hexByte(n: number, width = 4): string {
  return "0x" + n.toString(16).padStart(width, "0");
}
