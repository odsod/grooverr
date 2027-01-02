import { expect, type Page } from "@playwright/test";

import { type Grooverr, logIn, PASSWORD, SLOW_TIDE, SONG_FOLDER, test } from "./server.ts";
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

  await page.getByRole("button", { name: "10 Late Pack", exact: true }).click();
  const songs = page
    .getByRole("table", { name: "Songs of 10 Late Pack" })
    .getByRole("row")
    .filter({ has: page.getByRole("cell") });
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
  await page.getByRole("button", { name: "02 Early Pack", exact: true }).click();
  await expect(page.getByRole("button", { name: "Glass Runner" })).toBeVisible();
  await expect(songs).toHaveCount(0);
  await expect(details).toBeHidden();
});

test("a series that is closed stays closed", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: "Late Series" }).click();
  await expect(page.getByRole("button", { name: "10 Late Pack", exact: true })).toBeHidden();
  await page.reload();
  await expect(page.getByRole("button", { name: "02 Early Pack", exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "10 Late Pack", exact: true })).toBeHidden();
  await page.getByRole("button", { name: "Open all series" }).click();
  await expect(page.getByRole("button", { name: "10 Late Pack", exact: true })).toBeVisible();
});

test("the keyboard moves through the songs and keeps the difficulty", async ({ page, grooverr, isMobile }) => {
  test.skip(isMobile, "a phone has no keyboard");
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: "10 Late Pack", exact: true }).click();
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
  // The same words in another spelling, and a start that is no word.
  await field.fill("latepack");
  await expect(page.getByRole("tab", { name: "Packs 1" })).toBeVisible();
  await expect(page.getByRole("tab", { name: "Songs 2" })).toBeVisible();
  await field.fill("ate");
  await expect(page.getByText("Nothing found")).toBeVisible();
  await field.fill("comet");
  await expect(page.getByRole("tab", { name: "Packs" })).toBeHidden();
  await page.getByRole("table", { name: "Songs" }).getByRole("button", { name: "Paper Comet" }).click();
  await expect(page.getByRole("region", { name: "Paper Comet" })).toBeVisible();
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await expect(page.getByRole("button", { name: "02 Early Pack", exact: true })).toBeVisible();
  await expect(field).toHaveValue("");

  await field.fill("early");
  // The song also says its pack.
  await page.getByRole("region", { name: "Packs" }).getByRole("button", { name: "02 Early Pack", exact: true }).click();
  await expect(page.getByRole("tab", { name: "Packs 1" })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("button", { name: "Glass Runner" })).toBeVisible();
  await page.getByRole("link", { name: "Grooverr, start page" }).click();
  await expect(page.getByRole("button", { name: "10 Late Pack", exact: true })).toBeVisible();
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
  await expect(page.getByText("Nothing fits “Hearts”.")).toBeVisible();
  await page.getByRole("button", { name: "Take “Hearts” away" }).click();
  await expect(page.getByRole("tab", { name: "Songs 4" })).toBeVisible();
  await page.getByRole("tab", { name: "Charts 8" }).click();
  await expect(page.getByRole("table", { name: "Charts" }).getByRole("rowgroup").last().getByRole("row")).toHaveCount(
    8,
  );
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
  await expect(page.getByText("Nothing fits “Lantern Cup 2026” and “mods”.")).toBeVisible();
  await page.getByRole("tab", { name: "All" }).click();
  await expect(page.getByText("Nothing fits “Lantern Cup 2026” and “mods”.")).toBeVisible();
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("the table of charts sorts by a column, and turns the order around", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library?show=charts&sort=level");
  await logIn(page);
  const first = page.getByRole("table", { name: "Charts" }).getByRole("rowgroup").last().getByRole("row").first();
  await expect(first).toContainText("Little Lanterns");
  await page.getByRole("button", { name: "Level ↑" }).click();
  await expect(first).toContainText("Glass Runner");
});

/** A minute of these arrows, eight in a second. */
const songOf = (title: string, rows: string[], stepsType = "dance-single") => {
  const measure = Array.from({ length: 16 }, (_, index) => rows[index % rows.length]).join("\n");
  const arrows = Array.from({ length: 30 }, () => measure).join("\n,\n");
  const header = `#TITLE:${title};\n#ARTIST:Oda North;\n#OFFSET:0;\n#BPMS:0=120;\n#STOPS:;\n`;
  return Buffer.from(`${header}#NOTES:\n${stepsType}:\n:\nHard:\n11:\n0,0,0,0,0:\n${arrows}\n;\n`);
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
  const rows = page.getByRole("table", { name: "Charts" }).getByRole("rowgroup").last().getByRole("row");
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
    await expect(details).toBeVisible();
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
  await page.getByRole("menuitemcheckbox", { name: "10", exact: true }).click();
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

/** Opens a chart by its address, because the list has only singles and doubles. */
async function openChart(page: Page, grooverr: Grooverr, song: string, stepsType = "DANCE_SINGLE") {
  const filter = `search("${song}") && steps_type == "${stepsType}"`;
  const { results } = await grooverr.call("ChartService/ListCharts", { filter });
  const [chart]: { path: string }[] = JSON.parse(JSON.stringify(results));
  await page.goto(`/library?chart=${encodeURIComponent(chart?.path ?? "no chart")}`);
  const details = page.getByRole("region", { name: song });
  const more = details.getByRole("button", { name: "More" });
  await expect(details).toBeVisible();
  if (await more.isVisible()) await more.click();
  return details;
}

test("AC-30, AC-31, AC-32: the radar shows what a chart is about, and what is not known", async ({
  page,
  grooverr,
}) => {
  await grooverr.setUp();
  await grooverr.addFiles({
    "packs/10 Late Pack/Stream/song.sm": songOf("Stream", ["1000", "0100", "0010", "0001"]),
    // The game cannot play the second chart, so nobody has counted it.
    "packs/10 Late Pack/Pump/song.sm": Buffer.concat([
      songOf("Pump", ["10000", "01000", "00100", "00011"], "pump-single"),
      Buffer.from("#NOTES:\ntechno-single8:\n:\nHard:\n11:\n0,0,0,0,0:\n10000000\n01000000\n00100000\n00010000\n;\n"),
    ]),
  });
  const count = async () => (await grooverr.call("SongService/ListSongs", { parent: "packs/-" })).totalSize;
  await expect.poll(count, { timeout: 15_000 }).toBe(6);
  await page.goto("/library");
  await logIn(page);
  await expect(page).toHaveURL(/\/library/);
  await expect(page.getByRole("status")).toBeVisible();

  const stream = await openChart(page, grooverr, "Stream");
  const axes = stream.getByLabel("Grooverr Radar").locator("div");
  const texts = ["Speed\n8.0/s", "Stream\n100%", "Holds\n0%", "Jumps\n0%", "Twist\n0%", "Tricks\n0%"];
  await expect(axes).toHaveText(texts, { useInnerText: true });
  const drawing = stream.getByTestId("radar");
  await expect(drawing).toBeVisible();
  // The second point is Stream, on the edge, and the third is Holds, on the inner ring without a dot.
  await expect(drawing.locator("polygon").last()).toHaveAttribute("points", /^0\.0,-55\.0 86\.6,-50\.0 8\.7,5\.0 /);
  await expect(drawing.locator('circle[cx^="8.6"][cy^="5"]')).toHaveCount(0);

  const pump = await openChart(page, grooverr, "Pump", "PUMP_SINGLE");
  await expect(pump.getByText("not known", { exact: true })).toHaveCount(2);
  await expect(pump.getByLabel("Grooverr Radar").locator("div").nth(4)).toContainText("not known");
  await expect(pump.getByLabel("Grooverr Radar").locator("div").nth(5)).toContainText("not known");
  await expect(pump.getByTestId("radar").locator("polyline")).toHaveCount(1);

  const techno = await openChart(page, grooverr, "Pump", "TECHNO_SINGLE8");
  await expect(techno.getByText("The steps of this chart are not counted.")).toBeVisible();
  await expect(techno.getByTestId("radar")).toHaveCount(0);
});

test("AC-34: a popup explains each axis, by mouse, touch and keyboard", async ({ page, grooverr, isMobile }) => {
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  await expect(page.getByRole("status")).toBeVisible();
  const details = await openChart(page, grooverr, "Neon Harbor");
  const popup = page.getByRole("dialog");
  const axis = (name: string) => details.getByRole("button", { name, exact: true });
  const all = { Speed: "fastest", Stream: "16 steps", Holds: "held", Jumps: "at once", Twist: "cross", Tricks: "feet" };
  for (const [name, words] of Object.entries(all)) {
    if (isMobile) await axis(name).tap();
    else await axis(name).hover();
    await expect(popup).toHaveCount(1);
    await expect(popup).toContainText(words);
    await expect(popup).toContainText(/ in /);
    // The popup can be over the next name. A press beside it closes it.
    if (isMobile) await page.touchscreen.tap(2, 2);
  }
  if (isMobile) await axis("Speed").tap();
  await expect(popup).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(popup).toHaveCount(0);
  await expect(details).toBeVisible();
  if (isMobile) return;

  // A press keeps what the mouse has opened.
  await axis("Jumps").hover();
  await axis("Jumps").click();
  await page.mouse.move(0, 0);
  await expect(popup).toContainText("at once");
  await page.keyboard.press("Escape");
  await expect(popup).toHaveCount(0);

  await axis("Holds").focus();
  await page.keyboard.press("Enter");
  await expect(popup).toContainText("held");
  await page.keyboard.press("Escape");
  await expect(popup).toHaveCount(0);
  await expect(axis("Holds")).toBeFocused();
  await expect(details).toBeVisible();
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
  await expect(page.getByRole("row", { name: /10 Late Pack/ })).toContainText("6 doubles");
  await page.getByRole("button", { name: /^Late Pack|^10 Late Pack/ }).click();
  const songs = page.getByRole("table", { name: /^Songs of/ });
  await expect(songs.getByRole("button", { name: /^Hard/ }).first()).toHaveText("Hard 6");
  await songs.getByRole("button", { name: /^Hard/ }).first().click();
  // In the panel, the heart is on the chart in doubles.
  // A new page would stop a call that is still on its way.
  const saved = page.waitForResponse("**/*.FavoriteService/BatchCreateFavorites");
  await page.getByRole("button", { name: "Heart on this chart" }).click();
  await saved;
  await page.getByRole("searchbox").fill("Paper");
  await expect(page.getByRole("tab", { name: /Charts/ })).toContainText("1");

  await page.goto("/picks/hearts");
  await expect(doubles).toHaveAttribute("aria-pressed", "true");
  await expect(
    page
      .getByRole("table", { name: "Songs" })
      .getByRole("row")
      .filter({ has: page.getByRole("cell") }),
  ).toHaveCount(1);
  await page.getByRole("button", { name: "Singles" }).click();
  await expect(page.getByText("No hearts in singles yet")).toBeVisible();
});

test("a song that cannot be read is listed with the reason, also if its pack has no other", async ({
  page,
  grooverr,
}) => {
  await grooverr.setUp();
  const broken = Buffer.from("This is not a simfile.");
  await grooverr.addFiles({
    "packs/Broken Pack/Lost Song/song.sm": broken,
    "packs/10 Late Pack/Lost Friend/song.sm": broken,
  });
  const count = async () => (await grooverr.call("SongService/ListSongs", { parent: "packs/-" })).totalSize;
  await expect.poll(count).toBe(6);
  await page.goto("/library");
  await logIn(page);
  for (const [pack, song] of [
    ["Broken Pack", "Lost Song"],
    ["10 Late Pack", "Lost Friend"],
  ] as const) {
    await page.getByRole("button", { name: pack, exact: true }).click();
    const row = page
      .getByRole("table", { name: `Songs of ${pack}` })
      .getByRole("row")
      .filter({ hasText: song });
    await expect(row).toContainText(/cannot|no steps|read/i);
  }
});

test("while Grooverr reads the library for the first time, the page says so, and the packs come", async ({
  page,
  grooverr,
}) => {
  await grooverr.setUp();
  let isReading = true;
  await page.route("**/grooverr.v1.SongFolderService/ListSongFolders*", (route) =>
    route.fulfill({ json: { results: [{ path: SONG_FOLDER, state: "INITIALIZING", pendingSongCount: 12 }] } }),
  );
  await page.route("**/grooverr.v1.PackService/ListPacks*", (route) =>
    isReading ? route.fulfill({ json: {} }) : route.continue(),
  );
  await page.goto("/library");
  await logIn(page);
  await expect(page.getByText("Grooverr reads the library")).toBeVisible();
  await expect(page.getByText("12 songs still to read.")).toBeVisible();
  isReading = false;
  await expect(page.getByRole("button", { name: "10 Late Pack", exact: true })).toBeVisible();
});

test("a chart that is in two packs opens with the song that was pressed", async ({ page, grooverr, isMobile }) => {
  await grooverr.setUp();
  await grooverr.addFiles({
    "packs/Ebb Pack/Slow Tide/song.sm": Buffer.from(SLOW_TIDE),
    "packs/Flood Pack/Fast Tide/song.sm": Buffer.from(SLOW_TIDE.replace("Slow Tide", "Fast Tide")),
  });
  await page.goto("/library");
  await logIn(page);
  for (const [pack, song] of [
    ["Ebb Pack", "Slow Tide"],
    ["Flood Pack", "Fast Tide"],
  ] as const) {
    await page.getByRole("button", { name: pack, exact: true }).click();
    await page
      .getByRole("table", { name: `Songs of ${pack}` })
      .getByRole("button", { name: song })
      .click();
    const details = page.getByRole("region", { name: "Tide" });
    if (isMobile) await details.getByRole("button", { name: "More" }).click();
    await expect(details).toContainText(pack);
    await page.reload();
    await expect(details).toContainText(song);
  }
});

test("the tab of the packs has all packs if nothing is asked for", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library?show=packs");
  await logIn(page);
  await expect(page.getByRole("button", { name: "10 Late Pack", exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "02 Early Pack", exact: true })).toBeVisible();
});

test("a search that is closed while somebody types stays closed", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library?show=songs");
  await logIn(page);
  await page.getByLabel("Search the library").fill("comet");
  await page.getByRole("link", { name: "Scores" }).click();
  await expect(page.getByRole("heading", { name: "Scores" })).toBeVisible();
  // Longer than a search waits for the next letter.
  await page.waitForTimeout(500);
  await expect(page).toHaveURL(/\/scores/);
});

test("no shortcut works on the page behind a dialog", async ({ page, grooverr, isMobile }) => {
  test.skip(isMobile, "a phone has no keyboard");
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: "10 Late Pack", exact: true }).click();
  await page.getByRole("button", { name: "Neon Harbor" }).click();
  const before = page.url();
  await page.keyboard.press("?");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  await page.keyboard.press("j");
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  expect(page.url()).toBe(before);
  // It works again.
  await page.keyboard.press("j");
  await expect(page.getByRole("region", { name: "Paper Comet" })).toBeVisible();
});

test("a list of charts that did not come can be asked for again", async ({ page, grooverr }) => {
  await grooverr.setUp();
  let fails = true;
  await page.route("**/grooverr.v1.ChartService/ListCharts*", (route) =>
    fails ? route.fulfill({ status: 503, json: { code: "unavailable", message: "no" } }) : route.continue(),
  );
  await page.goto("/library?show=charts");
  await logIn(page);
  const again = page.getByRole("button", { name: "Try again" });
  await expect(again).toBeVisible({ timeout: 15_000 });
  fails = false;
  await again.click();
  await expect(page.getByRole("table", { name: "Charts" })).toContainText("Neon Harbor");
});

test("the menu of levels says which are chosen", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library?show=songs&min=5&max=6");
  await logIn(page);
  await page.getByRole("button", { name: /^Level/ }).click();
  await expect(page.getByRole("menuitemcheckbox", { checked: true })).toHaveText(["5", "6"]);
});

test.describe("without packs", () => {
  test.use({ songs: { list: [] } });

  test("existing library AC-10: a folder that is one pack says so, in place of the prompt", async ({
    page,
    grooverr,
  }) => {
    await grooverr.addFiles({ "packs/Slow Tide/slow-tide.sm": Buffer.from(SLOW_TIDE) });
    await grooverr.setUp();
    await page.goto("/library");
    await logIn(page);
    await expect(page.getByRole("alert")).toContainText("is too low: the folders in it are songs", { timeout: 15_000 });
    await expect(page.getByLabel("Prompt for a coding agent")).toBeHidden();
    await page.goto("/settings/health");
    await expect(page.getByRole("list", { name: "To correct" })).toContainText("A folder is the wrong one");
  });

  test("first library AC-1: an Editor gets a prompt for an agent, until there are songs", async ({
    page,
    grooverr,
  }) => {
    await grooverr.addFiles({ "packs/.keep": Buffer.from("") });
    await grooverr.setUp();
    await page.goto("/library");
    await logIn(page);
    const prompt = page.getByLabel("Prompt for a coding agent");
    await expect(prompt).toHaveValue(new RegExp(`${grooverr.url}/docs/guides/start-a-library first. My user is alice`));
    await expect(prompt).not.toHaveValue(/grv_/);
    expect((await page.request.get("/docs/guides/start-a-library")).status()).toBe(200);

    await grooverr.call("UserService/CreateUser", { id: "bob", user: { password: PASSWORD } });
    await page.context().clearCookies();
    await page.goto("/library");
    await page.getByLabel("Name").fill("bob");
    await page.getByLabel("Password").fill(PASSWORD);
    await page.getByRole("button", { name: "Log in" }).click();
    await expect(page.getByText("The library has no packs yet.")).toBeVisible();
    await expect(prompt).toBeHidden();

    await grooverr.addFiles({ "packs/Tide Pack/Slow Tide/slow-tide.sm": Buffer.from(SLOW_TIDE) });
    await page.context().clearCookies();
    await page.goto("/library");
    await logIn(page);
    await expect(page.getByRole("button", { name: /^Tide Pack/ })).toBeVisible();
    await expect(prompt).toBeHidden();
  });
});
