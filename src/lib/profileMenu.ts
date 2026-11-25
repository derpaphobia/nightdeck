import type { Profile } from "./types";

export interface ProfileGroups {
  /** Profiles you pick yourself. */
  own: Profile[];
  /** Profiles that switch on by themselves when a linked game runs. */
  games: Profile[];
}

/** Splits profiles for the profile menu and keeps the ones whose name or linked program matches the search. */
export function profileGroups(profiles: Profile[], query: string): ProfileGroups {
  const q = query.trim().toLowerCase();
  const hit = (p: Profile) =>
    !q || p.name.toLowerCase().includes(q) || p.apps.some((a) => a.toLowerCase().includes(q));
  const shown = profiles.filter(hit);
  return {
    own: shown.filter((p) => p.apps.length === 0),
    games: shown.filter((p) => p.apps.length > 0),
  };
}
