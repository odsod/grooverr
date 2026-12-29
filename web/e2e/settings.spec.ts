import { expect } from "@playwright/test";

import { logIn, test } from "./server.ts";

const SONG = `#TITLE:Slow Tide;
#ARTIST:Ada Reef;
#OFFSET:0;
#BPMS:0=120;
#NOTES:
dance-single:
:
Hard:
6:
0,0,0,0,0:
1001
0110
1001
0110
;
`;

test("add a folder, take it out of the library, and take that back", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await grooverr.addFiles({ "more/New Pack/Slow Tide/song.sm": Buffer.from(SONG) });
  const { results } = await grooverr.call("FolderService/ListFolders", {});
  if (!Array.isArray(results)) throw new Error("no folders");
  const first = String(results[0].directory);
  const more = first.replace(/packs$/, "more");

  await page.goto("/library");
  await logIn(page);
  await expect(page.getByRole("status")).toHaveText("1 pack");
  await page.getByRole("button", { name: "alice" }).click();
  await page.getByRole("menuitem", { name: "Folders" }).click();
  const folders = page.getByRole("list", { name: "Folders" }).getByRole("listitem");
  await expect(folders).toHaveCount(1);
  await expect(folders).toContainText("3 songs");

  const field = page.getByLabel("Add a folder");
  await field.fill(`${more}-gone`);
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(page.getByText(/The folder cannot be read/)).toBeVisible();
  await expect(folders).toHaveCount(1);
  await field.fill(`${more}/`);
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(folders.nth(1)).toContainText("1 pack · 1 song");
  await expect(field).toHaveValue("");

  await page.getByRole("button", { name: `Remove ${more}` }).click();
  await expect(folders).toHaveCount(1);
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(folders.nth(1)).toContainText("1 pack · 1 song");
  // The library has the new songs without a reload.
  await page.getByRole("link", { name: "Library" }).click();
  await expect(page.getByRole("status")).toHaveText("2 packs");
});
