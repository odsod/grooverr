import { existsSync, globSync, readFileSync } from "node:fs";

import { describe, expect, test } from "vitest";

const read = (path: string) => readFileSync(path, "utf8");
const tokens = read("src/styles/tokens.css");
const code = globSync("src/**/*.{ts,tsx,css}").filter(
  (path) => !/^src\/(gen\/|routeTree\.gen\.ts|styles\/(tokens\.css|style\.test\.ts))/.test(path),
);

/** What goes around the tokens. */
const FORBIDDEN = {
  "a color of its own": /#[0-9a-f]{3,8}\b|\b(rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(/i,
  "a color of Tailwind, which we removed":
    /-(red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose|slate|gray|zinc|neutral|stone)-\d{2,3}\b|\b(bg|text|border)-(white|black)\b/,
  "a value in brackets for a color, font or shadow": /\b(bg|text|font|shadow|ring|fill|stroke|from|via|to|outline)-\[/,
  "a font of its own": /fontFamily|font-family/,
  "a style for one mode, but a token has both": /\bdark:[a-z[]/,
};

describe("only tokens give colors, fonts and shadows", () => {
  test.each(Object.entries(FORBIDDEN))("no file has %s", (_, pattern) => {
    const found = code.flatMap((path) =>
      read(path)
        .split("\n")
        .flatMap((line, index) => (pattern.test(line) ? [`${path}:${index + 1}: ${line.trim()}`] : [])),
    );
    expect(found).toEqual([]);
  });
});

test("each shared component has a fixture beside it", () => {
  const components = globSync("src/components/**/*.tsx").filter((path) => !path.endsWith(".fixture.tsx"));
  expect(components.length).toBeGreaterThan(0);
  expect(components.filter((path) => !existsSync(path.replace(/\.tsx$/, ".fixture.tsx")))).toEqual([]);
});

/** Text needs 4.5, and the line of a field or of what has the focus needs 3 (WCAG 2.2 AA). */
const CONTRAST: [front: string, backs: string[], least: number][] = [
  ["foreground", ["background", "card", "popover", "muted", "accent"], 4.5],
  ["foreground", ["picture-1", "picture-2", "picture-3", "picture-4", "picture-5", "picture-6"], 4.5],
  ["muted-foreground", ["background", "card", "popover", "accent"], 4.5],
  ["primary", ["card"], 4.5],
  ["primary-foreground", ["primary"], 4.5],
  ["secondary-foreground", ["secondary"], 4.5],
  ["destructive", ["background", "card"], 4.5],
  ["destructive-foreground", ["destructive"], 4.5],
  ["heart", ["card", "accent"], 3],
  ["input", ["card"], 3],
  ["ring", ["background", "card", "popover"], 3],
  ...["beginner", "easy", "medium", "hard", "challenge", "edit"].map((slot): [string, string[], number] => [
    "difficulty-foreground",
    [`difficulty-${slot}`],
    4.5,
  ]),
];

describe.each(["light", "dark"] as const)("in %s mode", (mode) => {
  test.each(CONTRAST)("%s can be read on %s", (front, backs, least) => {
    const tooLittle = backs
      .map((back) => ({ back, contrast: contrast(color(front, mode), color(back, mode)) }))
      .filter((pair) => pair.contrast < least);
    expect(tooLittle).toEqual([]);
  });
});

function color(name: string, mode: "light" | "dark"): string {
  const value = new RegExp(`^  --${name}: (?:light-dark\\((#\\w{6}), (#\\w{6})\\)|(#\\w{6}));`, "m").exec(tokens);
  const found = value?.[3] ?? (mode === "light" ? value?.[1] : value?.[2]);
  if (found === undefined) throw new Error(`no color --${name}`);
  return found;
}

function contrast(a: string, b: string): number {
  const [dark = 0, light = 0] = [luminance(a), luminance(b)].toSorted((x, y) => x - y);
  return (light + 0.05) / (dark + 0.05);
}

function luminance(hex: string): number {
  const channel = (start: number) => {
    const value = Number.parseInt(hex.slice(start, start + 2), 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
}
