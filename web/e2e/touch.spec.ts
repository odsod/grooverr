import { expect, type Locator, type Page } from "@playwright/test";

import { logIn, test } from "./server.ts";

const song = (pack: string) => ({ title: `Song of ${pack}`, artist: "Kite Parade", easy: 3, hard: 9, pack });

test.use({ songs: { list: [song("Amber Pack"), song("Blue Pack"), song("Coral Pack")] } });
test.beforeEach(({ isMobile }) => test.skip(!isMobile, "a computer has no finger"));

/** Drags with a finger. The browser makes the events of the pointer from it, and scrolls if the page lets it. */
async function drag(page: Page, from: Locator, to: Locator) {
  const [start, end] = [await from.boundingBox(), await to.boundingBox()];
  if (!start || !end) throw new Error("a line is not there");
  const x = start.x + start.width / 2;
  const [top, bottom] = [start.y + start.height / 2, end.y + end.height / 2];
  const finger = await page.context().newCDPSession(page);
  const touch = (type: "touchStart" | "touchMove" | "touchEnd", y?: number) =>
    finger.send("Input.dispatchTouchEvent", { type, touchPoints: y === undefined ? [] : [{ x, y }] });
  await touch("touchStart", top);
  for (let step = 1; step <= 10; step += 1) await touch("touchMove", top + ((bottom - top) * step) / 10);
  await expect(page.getByText(/^Now at line/)).toBeAttached();
  await touch("touchEnd");
}

const move = (page: Page, name: string) => page.getByRole("button", { name: `Move ${name}`, exact: true });

test("a finger drags a series", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library/order");
  await logIn(page);
  for (const name of ["Amber", "Blue", "Coral"]) await page.getByRole("button", { name: `Add ${name} Series` }).click();
  await drag(page, move(page, "Amber Series"), move(page, "Coral Series"));
  const ordered = page.getByRole("region", { name: "First, in this order" }).getByRole("listitem");
  await expect(ordered).toHaveText([/^Blue Series/, /^Coral Series/, /^Amber Series/]);
});

test("a finger drags a site", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/settings/sites");
  await logIn(page);
  const handles = page.getByRole("button", { name: /^Move / });
  await expect(handles.nth(1)).toBeVisible();
  const first = (await handles.first().getAttribute("aria-label")) ?? "";
  const saved = page.waitForResponse("**/*.SiteService/BatchUpdateSites");
  await drag(page, handles.first(), handles.nth(1));
  expect((await saved).ok()).toBe(true);
  await page.reload();
  await expect(handles.nth(1)).toHaveAttribute("aria-label", first);
});

test("a finger drags a line of a playlist", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const { results: songs } = await grooverr.call("SongService/ListSongs", { parent: "packs/-" });
  if (!Array.isArray(songs)) throw new Error("no songs");
  const entries = songs.map(({ path }) => ({ song: path }));
  await grooverr.call("PlaylistService/CreatePlaylist", {
    playlist: { displayName: "Warm-up", sections: [{ entries }] },
  });
  await page.goto("/picks");
  await logIn(page);
  await page.getByRole("link", { name: "Warm-up" }).click();
  await page.getByRole("button", { name: "Edit" }).click();
  const first = String(songs[0]?.displayName);
  const last = String(songs.at(-1)?.displayName);
  await drag(page, move(page, first), move(page, last));
  await expect(page.getByText(`Moved ${first}`)).toBeVisible();
  const handles = page.getByRole("button", { name: /^Move / });
  await expect(handles.last()).toHaveAttribute("aria-label", `Move ${first}`);
});
