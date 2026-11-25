import { expect, test } from "vitest";
import type { Profile } from "./types";
import { profileGroups } from "./profileMenu";

const p = (name: string, apps: string[] = []) => ({ id: name, name, apps }) as unknown as Profile;

test("splits profiles by whether a game is linked", () => {
  const r = profileGroups([p("Everyday"), p("League", ["League of Legends.exe"])], "");
  expect(r.own.map((x) => x.name)).toEqual(["Everyday"]);
  expect(r.games.map((x) => x.name)).toEqual(["League"]);
});

test("matches the name, ignoring case", () => {
  expect(profileGroups([p("Everyday"), p("Work")], "every").own.map((x) => x.name)).toEqual(["Everyday"]);
});

test("matches a linked program name", () => {
  expect(profileGroups([p("Shooter", ["Warframe.x64.exe"])], "warframe").games).toHaveLength(1);
});

test("a blank query keeps everything", () => {
  const r = profileGroups([p("A"), p("B", ["b.exe"])], "   ");
  expect(r.own.length + r.games.length).toBe(2);
});

test("no match leaves both groups empty", () => {
  expect(profileGroups([p("A")], "zzz")).toEqual({ own: [], games: [] });
});
