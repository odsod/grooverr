import { expect, type Locator } from "@playwright/test";

import { logIn, test } from "./server.ts";
import { useMadeUpSites } from "./sites.ts";

const SLOTS = ["Beginner", "Easy", "Medium", "Hard", "Challenge"];
const chart = (slot: string, index: number) =>
  `#NOTES:\ndance-single:\n:\n${slot}:\n${index * 3 + 1}:\n0,0,0,0,0:\n${"1000\n".repeat(index + 1)}${"0000\n".repeat(7 - index)};\n`;
const FIVE = `#TITLE:Five Lamps;\n#ARTIST:Ada Reef;\n#OFFSET:0;\n#BPMS:0=120;\n${SLOTS.map(chart).join("")}`;

test("the five levels of a song are in one row", async ({ page, grooverr, isMobile }) => {
  await grooverr.setUp();
  await grooverr.addFiles({ "packs/Lamps/Five Lamps/song.sm": Buffer.from(FIVE) });
  await useMadeUpSites(page, grooverr);
  // The smallest phone that is common.
  if (isMobile) await page.setViewportSize({ width: 360, height: 800 });

  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: /^Lamps/ }).click();
  await page.getByRole("button", { name: /^Five Lamps/ }).click();
  await expectOneRow(page.getByRole("region", { name: "Five Lamps" }).getByRole("listitem"));

  await page.goto("/discover?q=silver");
  await page.getByRole("button", { name: /^Silver Kite/ }).click();
  await expectOneRow(page.getByRole("region", { name: "Silver Kite" }).getByRole("listitem"));
});

async function expectOneRow(levels: Locator) {
  await expect(levels).toHaveCount(5);
  const tops = await levels.evaluateAll((all) => all.map((each) => each.getBoundingClientRect().top));
  expect(new Set(tops).size, `the tops are ${tops.join(", ")}`).toBe(1);
}
