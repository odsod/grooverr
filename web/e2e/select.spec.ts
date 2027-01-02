import { expect, type Page } from "@playwright/test";

import { type Grooverr, logIn, test } from "./server.ts";

/** More than one page of a search. */
const MANY = Array.from({ length: 104 }, (_, index) => ({
  title: `Song ${String(index + 1).padStart(3, "0")}`,
  artist: "Ida Volt",
  easy: 3,
  hard: 9,
}));

const bar = (page: Page) => page.getByRole("region", { name: "Selected" });
const box = (page: Page, name: string) => page.getByRole("checkbox", { name: `Select ${name}`, exact: true });

/** The titles on the only playlist, in its order. */
async function onPlaylist({ call }: Grooverr): Promise<string[]> {
  const { results } = await call("PlaylistService/ListPlaylists", {});
  const { path } = Array.isArray(results) ? results[0] : {};
  const { sections } = await call("PlaylistService/GetPlaylist", { path });
  if (!Array.isArray(sections)) return [];
  return sections.flatMap(({ entries = [] }) => entries.map((entry: { displayName: string }) => entry.displayName));
}

test("library AC-71: songs of a search go on a playlist together", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await grooverr.call("PlaylistService/CreatePlaylist", { playlist: { displayName: "Party" } });
  await page.goto("/library?show=songs");
  await logIn(page);
  await page.getByRole("button", { name: "Select", exact: true }).click();
  await expect(bar(page).getByRole("button", { name: "Playlist" })).toBeDisabled();
  await box(page, "Glass Runner").check();
  // A press on the row does the same, and opens nothing.
  await page.getByRole("button", { name: "Paper Comet", exact: true }).click();
  await expect(box(page, "Paper Comet")).toBeChecked();
  await expect(page.getByRole("region", { name: "Paper Comet" })).toHaveCount(0);
  await expect(bar(page).getByRole("status")).toHaveText("2 songs");
  await bar(page).getByRole("button", { name: "Playlist" }).click();
  const party = page.getByRole("dialog").getByRole("button", { name: /^Party/ });
  await party.click();
  await expect(party).toHaveText(/2 songs$/);
  expect(await onPlaylist(grooverr)).toEqual(["Glass Runner", "Paper Comet"]);
  await page.keyboard.press("Escape");

  await bar(page).getByRole("button", { name: "Stop selecting" }).click();
  await expect(page.getByRole("checkbox")).toHaveCount(0);
  await page.getByRole("button", { name: "Paper Comet", exact: true }).click();
  await expect(page.getByRole("region", { name: "Paper Comet" })).toBeVisible();
});

test("library AC-71: all songs of a pack are one press", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: "Made-up Pack", exact: true }).click();
  await page.getByRole("button", { name: "Select", exact: true }).click();
  const all = page.getByRole("checkbox", { name: "Select all" });
  await all.check();
  await expect(bar(page).getByRole("status")).toHaveText("3 songs");
  await box(page, "Neon Harbor").uncheck();
  await expect(all).not.toBeChecked();
  await expect(all).toHaveJSProperty("indeterminate", true);
  await expect(bar(page).getByRole("status")).toHaveText("2 songs");
});

test("library AC-71: charts put their songs on a playlist, each once", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await grooverr.call("PlaylistService/CreatePlaylist", { playlist: { displayName: "Party" } });
  await page.goto("/library?show=charts&q=comet");
  await logIn(page);
  await page.getByRole("button", { name: "Select", exact: true }).click();
  await page.getByRole("checkbox", { name: "Select all" }).check();
  await expect(bar(page).getByRole("status")).toHaveText("2 charts");
  await bar(page).getByRole("button", { name: "Playlist" }).click();
  const party = page.getByRole("dialog").getByRole("button", { name: /^Party/ });
  await party.click();
  await expect(party).toHaveText(/1 song$/);
});

test.describe("with many songs", () => {
  test.use({ songs: { list: MANY } });

  test("library AC-72: all songs of a search are selected, also those that are not loaded", async ({
    page,
    grooverr,
  }) => {
    await grooverr.setUp();
    await page.goto("/library?show=songs");
    await logIn(page);
    await page.getByRole("button", { name: "Select", exact: true }).click();
    await page.getByRole("checkbox", { name: "Select all" }).click();
    await expect(bar(page).getByRole("status")).toHaveText("104 songs");
    // Another search starts again.
    await page.getByRole("searchbox", { name: "Search the library" }).fill("Song 10");
    await expect(page.getByRole("table", { name: "Songs" }).getByRole("checkbox")).toHaveCount(0);
  });
});
