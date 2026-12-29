import { expect } from "@playwright/test";

import { logIn, SLOW_TIDE, test } from "./server.ts";

test("see where the library is, and look for new songs", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  await expect(page.getByRole("status")).toHaveText("1 pack");
  await page.getByRole("button", { name: "alice" }).click();
  await page.getByRole("menuitem", { name: "Library folder" }).click();
  const library = page.getByRole("region", { name: "Library" });
  await expect(library).toContainText(/packs/);
  await expect(library).toContainText("1 pack · 3 songs");

  await grooverr.addFiles({ "packs/New Pack/Slow Tide/song.sm": Buffer.from(SLOW_TIDE) });
  await library.getByRole("button", { name: "Look for changes" }).click();
  await expect(library).toContainText("2 packs · 4 songs");
  // The library has the new songs without a reload.
  await page.getByRole("link", { name: "Library", exact: true }).click();
  await expect(page.getByRole("status")).toHaveText("2 packs");
});
