import { expect } from "@playwright/test";

import { logIn, test } from "./server.ts";
import { makeUpSites } from "./sites.ts";

test.use({
  songs: {
    list: [
      { title: "Neon Harbor", artist: "Kite Parade", easy: 3, hard: 9, pack: "10 Late Pack" },
      { title: "Paper Comet", artist: "Ida Volt", easy: 5, hard: 10, pack: "10 Late Pack" },
      { title: "Glass Runner", artist: "The Low Tides", easy: 4, hard: 12, pack: "02 Early Pack" },
      { title: "Little Lanterns", artist: "Oda North", easy: 2, hard: 7 },
    ],
  },
});

test("go from series to pack to song, and find the same after a reload", async ({ page, grooverr, isMobile }) => {
  await grooverr.setUp();
  await page.goto("/");
  await logIn(page);
  await expect(page.getByRole("status")).toHaveText("3 packs");
  await expect(page.getByRole("heading", { level: 2 })).toHaveText([/^Early Series/, /^Late Series/, /No series/]);

  await page.getByRole("button", { name: "10 Late Pack" }).click();
  const songs = page.getByRole("list", { name: "Songs of 10 Late Pack" }).getByRole("listitem");
  await expect(songs).toHaveCount(2);
  await songs.getByRole("button", { name: "Paper Comet" }).click();
  const details = page.getByRole("region", { name: "Paper Comet" });
  if (isMobile) {
    // The panel starts small there, and leaves its place to the list.
    await expect(details.getByText("10 Late Pack")).toBeHidden();
    await details.getByRole("button", { name: "More" }).click();
  }
  await expect(details.getByText("10 Late Pack")).toBeVisible();
  await details.getByRole("button", { name: "Heart on this chart" }).click();
  const count = async () => (await grooverr.call("FavoriteService/ListFavorites", { parent: "players/me" })).totalSize;
  // A reload stops a call that is on its way.
  await expect.poll(count).toBe(1);
  await page.reload();
  await expect(songs).toHaveCount(2);
  await expect(details.getByRole("button", { name: "Heart on this chart" })).toHaveAttribute("aria-pressed", "true");

  // Another pack closes the first one, and what was open in it.
  await page.getByRole("button", { name: "02 Early Pack" }).click();
  await expect(page.getByRole("button", { name: "Glass Runner" })).toBeVisible();
  await expect(songs).toHaveCount(0);
  await expect(details).toBeHidden();
});

test("a series that is closed stays closed", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: "Late Series" }).click();
  await expect(page.getByRole("button", { name: "10 Late Pack" })).toBeHidden();
  await page.reload();
  await expect(page.getByRole("button", { name: "02 Early Pack" })).toBeVisible();
  await expect(page.getByRole("button", { name: "10 Late Pack" })).toBeHidden();
  await page.getByRole("button", { name: "Open all series" }).click();
  await expect(page.getByRole("button", { name: "10 Late Pack" })).toBeVisible();
});

test("the keyboard moves through the songs and keeps the difficulty", async ({ page, grooverr, isMobile }) => {
  test.skip(isMobile, "a phone has no keyboard");
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: "10 Late Pack" }).click();
  await expect(page.getByRole("button", { name: "Neon Harbor" })).toBeVisible();
  await page.keyboard.press("ArrowDown");
  const first = page.getByRole("region", { name: "Neon Harbor" });
  await first.getByRole("button", { name: "9" }).click();
  await page.keyboard.press("j");
  const second = page.getByRole("region", { name: "Paper Comet" });
  await expect(second.locator("[aria-current=true]")).toContainText("10");
  await page.keyboard.press("Escape");
  await expect(second).toBeHidden();
});

test("a search finds packs and songs, and its end shows the library again", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  const field = page.getByLabel("Search the library");
  await field.fill("late");
  // A pack by its name, and songs by the name of their pack.
  await expect(page.getByRole("tab", { name: "Packs 1" })).toBeVisible();
  await expect(page.getByRole("tab", { name: "Songs 2" })).toBeVisible();
  await expect(page.getByRole("tab", { name: "Charts 4" })).toBeVisible();
  await field.fill("comet");
  await expect(page.getByRole("tab", { name: "Packs" })).toBeHidden();
  await page.getByRole("list", { name: "Songs" }).getByRole("button", { name: "Paper Comet" }).click();
  await expect(page.getByRole("region", { name: "Paper Comet" })).toBeVisible();
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await expect(page.getByRole("button", { name: "02 Early Pack" })).toBeVisible();
  await expect(field).toHaveValue("");

  await field.fill("early");
  // The song also says its pack.
  await page.getByRole("region", { name: "Packs" }).getByRole("button", { name: "02 Early Pack" }).click();
  await expect(page.getByRole("tab", { name: "Packs 1" })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("button", { name: "Glass Runner" })).toBeVisible();
  await page.getByRole("link", { name: "Grooverr, start page" }).click();
  await expect(page.getByRole("button", { name: "10 Late Pack" })).toBeVisible();
  await expect(field).toHaveValue("");
});

test("a search in the library goes on in Discover", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await makeUpSites(page, grooverr);
  await page.goto("/library?q=lantern&show=songs");
  await logIn(page);
  await page.getByRole("link", { name: "Look for “lantern” in Discover" }).click();
  await expect(page.getByLabel("Search all sites")).toHaveValue("lantern");
  await expect(page.getByRole("tab", { name: /^Songs/ })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("button", { name: /^Slow Lantern/ })).toBeVisible();
});

test("filters work without words, and a search that finds nothing says so", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: "Filters" }).click();
  await page.getByRole("button", { name: "Hearts" }).click();
  await expect(page.getByText("No pack or song fits the search.")).toBeVisible();
  await page.getByRole("button", { name: "Clear" }).click();
  await expect(page.getByRole("tab", { name: "Songs 4" })).toBeVisible();
  await page.getByRole("tab", { name: "Charts 8" }).click();
  await expect(page.getByTestId("charts").getByRole("listitem")).toHaveCount(8);
});

test("an event and a tag that no pack has together find nothing, also no charts", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await makeUpSites(page, grooverr);
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: "Filters" }).click();
  await page.getByRole("button", { name: "Event" }).click();
  await page.getByRole("menuitemradio", { name: "Lantern Cup 2026" }).click();
  await page.getByRole("tab", { name: "Charts 2" }).click();
  await page.getByRole("button", { name: "Tag" }).click();
  await page.getByRole("menuitemradio", { name: "mods" }).click();
  await expect(page.getByText("None fits the search.")).toBeVisible();
  await page.getByRole("tab", { name: "All" }).click();
  await expect(page.getByText("No pack or song fits the search.")).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("the table of charts sorts by a column, and turns the order around", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library?show=charts&sort=level");
  await logIn(page);
  const first = page.getByTestId("charts").getByRole("listitem").first();
  await expect(first).toContainText("Little Lanterns");
  await page.getByRole("button", { name: "Level ↑" }).click();
  await expect(first).toContainText("Glass Runner");
});

/** A minute of these arrows, eight in a second. */
const songOf = (title: string, rows: string[]) => {
  const measure = Array.from({ length: 16 }, (_, index) => rows[index % rows.length]).join("\n");
  const arrows = Array.from({ length: 30 }, () => measure).join("\n,\n");
  const header = `#TITLE:${title};\n#ARTIST:Oda North;\n#OFFSET:0;\n#BPMS:0=120;\n#STOPS:;\n`;
  return Buffer.from(`${header}#NOTES:\ndance-single:\n:\nHard:\n11:\n0,0,0,0,0:\n${arrows}\n;\n`);
};

// AC-22, AC-23 and AC-24 of the library.
test("see what charts play like, and find them by it", async ({ page, grooverr, isMobile }) => {
  await grooverr.setUp();
  await grooverr.addFiles({
    "packs/10 Late Pack/Stream/song.sm": songOf("Stream", ["1000", "0100", "0010", "0001"]),
    "packs/10 Late Pack/Brackets/song.sm": songOf("Brackets", ["1100", "0011"]),
  });
  const count = async () => (await grooverr.call("SongService/ListSongs", { parent: "packs/-" })).totalSize;
  await expect.poll(count, { timeout: 15_000 }).toBe(6);
  await page.goto("/library?show=charts&sort=-stats.movement_rating");
  await logIn(page);
  const rows = page.getByTestId("charts").getByRole("listitem");
  await expect(rows.nth(0)).toContainText("Brackets");
  await expect(rows.nth(1)).toContainText("Stream");
  if (!isMobile) {
    await expect(rows.nth(0)).toContainText("13.");
    await expect(rows.nth(2)).toContainText("–");
    await page.getByRole("button", { name: "Plays like ↓" }).click();
    await expect(rows.nth(0)).toContainText("Stream");
  }

  // The chart that is open says it too, or that nobody knows.
  const fact = async (song: string) => {
    await rows.getByRole("button", { name: song }).first().click();
    const details = page.getByRole("region", { name: song });
    const more = details.getByRole("button", { name: "More" });
    if (await more.isVisible()) await more.click();
    return details.locator("div", { has: page.locator("dt", { hasText: "Plays like" }) }).last();
  };
  await expect(await fact("Stream")).toContainText("10.9");
  await expect(await fact("Glass Runner")).toContainText("–");

  // A (?) says what it means, and whose work it is.
  await page.getByRole("button", { name: "What does it mean?" }).first().click();
  await expect(page.getByRole("link", { name: "A Body-Conditioned Model of Difficulty in ITGmania" })).toBeVisible();
  await page.keyboard.press("Escape");

  const filters = page.getByRole("toolbar", { name: "Filters" });
  await filters.getByRole("button", { name: "Plays like" }).click();
  await page.getByRole("menuitem", { name: "10", exact: true }).click();
  await page.keyboard.press("Escape");
  await expect(filters.getByRole("button", { name: "Plays like 10" })).toBeVisible();
  await expect(rows).toHaveCount(1);
  await expect(rows).toContainText("Stream");

  // A range finds songs too, and doubles have no such filter.
  await page.goto("/library?show=songs&likeMin=10&likeMax=14");
  await expect(page.getByRole("tab", { name: "Songs 2" })).toBeVisible();
  await page.getByRole("button", { name: "Doubles" }).click();
  await expect(filters.getByRole("button", { name: "Plays like" })).toBeHidden();
  await expect(page).not.toHaveURL(/likeM/);
});

test.describe("a library without packs", () => {
  test.use({ songs: { list: [] } });

  test("says so", async ({ page, grooverr }) => {
    await grooverr.setUp();
    await page.goto("/library");
    await logIn(page);
    await expect(page.getByText("The library has no packs yet.")).toBeVisible();
  });
});

test("choose doubles for all songs, and find them the same at the next visit", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  const doubles = page.getByRole("button", { name: "Doubles" });
  await doubles.click();
  await page.getByRole("button", { name: /^Late Pack|^10 Late Pack/ }).click();
  const songs = page.getByRole("list", { name: /^Songs of/ });
  await expect(songs.getByRole("listitem").first().getByRole("button", { name: /^Hard/ })).toHaveText("Hard 6");
  await songs.getByRole("listitem").first().getByRole("button", { name: /^Hard/ }).click();
  // In the panel, the heart is on the chart in doubles.
  await page.getByRole("button", { name: "Heart on this chart" }).click();
  await page.getByRole("searchbox").fill("Paper");
  await expect(page.getByRole("tab", { name: /Charts/ })).toContainText("1");

  await page.goto("/picks/hearts");
  await expect(doubles).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByRole("list", { name: "Songs" }).getByRole("listitem")).toHaveCount(1);
  await page.getByRole("button", { name: "Singles" }).click();
  await expect(page.getByText("No hearts in singles yet")).toBeVisible();
});
