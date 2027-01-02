import { expect, type Page } from "@playwright/test";

import { type Grooverr, logIn, PASSWORD, SLOW_TIDE, test } from "./server.ts";
import { makeUpSites, zipOf } from "./sites.ts";

const STATS = "PublicationService/GetPublicationStats";
const PACKS = "PublicationService/ListPublications";

/** Opens the packs of Discover, or something else of it, with made-up sites. The name starts as that of a hook, because the lint reads `makeUpSites` as one. */
async function openDiscover(page: Page, grooverr: Grooverr, search = "?show=packs") {
  await grooverr.setUp();
  const sites = await makeUpSites(page, grooverr);
  await page.goto(`/discover${search}`);
  await logIn(page);
  return sites;
}

const packs = (page: Page) => page.getByRole("table", { name: "Packs" });
const pack = (page: Page, name: string) => packs(page).getByRole("button", { name: new RegExp(`^${name}$`) });

/** A menu is also a button that can open. */
const rows = (page: Page) =>
  packs(page).getByRole("button", { expanded: false }).and(page.locator(":not([aria-haspopup])"));
const label = (page: Page, text: string) => page.getByRole("button", { name: `Take “${text}” away` });
const tab = (page: Page, name: RegExp) => page.getByRole("tab", { name });

test("AC-27: Discover opens on all kinds, and shows only the events that are active as cards", async ({
  page,
  grooverr,
}) => {
  await openDiscover(page, grooverr, "");
  await expect(tab(page, /./)).toHaveText([/^All/, /^Events/, /^Packs/, /^Songs/, /^Step artists/, /^Players/]);
  await expect(tab(page, /^All/)).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("heading", { level: 2 })).toHaveText([
    "Active eventsView all 3",
    "Packs",
    "Songs",
    "Step artists",
  ]);
  const cards = page.getByRole("list", { name: "Active events" }).getByRole("listitem");
  await expect(cards).toHaveCount(2);
  await expect(cards.first()).toContainText("On now");
  await expect(cards.first()).toContainText("2 packs · 946 plays this week");
  await expect(cards.last()).toContainText("Tide Meet");
  await expect(cards.last()).toContainText("No packs yet");
  await page.getByRole("button", { name: "View all 3" }).click();
  await expect(tab(page, /^Events 3/)).toHaveAttribute("aria-selected", "true");
  await page.goBack();
  await cards.first().getByRole("link").click();
  await expect(label(page, "Lantern Cup 2026")).toBeVisible();
  await expect(rows(page)).toHaveText(["Lantern Nights", "Lantern Cup Extras"]);
});

test("AC-29: open the packs of a kind with one press", async ({ page, grooverr }) => {
  await openDiscover(page, grooverr, "");
  const kinds = page.getByRole("navigation", { name: "Kinds of packs" });
  await kinds.getByRole("link", { name: "technical" }).click();
  await expect(tab(page, /^Packs/)).toHaveAttribute("aria-selected", "true");
  await expect(label(page, "technical")).toBeVisible();
  await expect(rows(page)).toHaveText(["Lantern Nights"]);
  await expect(page.getByText("A pack or song is left out if no site knows this about it.")).toBeVisible();
  await expect(kinds).toBeHidden();
  await page.goBack();
  await expect(kinds).toBeVisible();
});

test("AC-26: a song of several packs is in the list of all songs once, and names its other packs", async ({
  page,
  grooverr,
  isMobile,
}) => {
  await openDiscover(page, grooverr, "?show=songs");
  const kite = page.getByRole("button", { name: /^Silver Kite/ });
  await expect(kite).toHaveCount(1);
  await expect(
    page
      .getByRole("table", { name: "Songs" })
      .getByRole("row")
      .filter({ has: page.getByRole("cell") })
      .first(),
  ).toContainText("312");
  await kite.click();
  const song = page.getByRole("region", { name: "Silver Kite" });
  if (isMobile) await song.getByRole("button", { name: "More" }).click();
  await song.getByRole("link", { name: "Copper Garden" }).click();
  await expect(pack(page, "Copper Garden")).toHaveAttribute("aria-expanded", "true");
  // With a filter for packs, the more played one can be left out.
  await page.goto("/discover?show=songs&tag=waltz");
  await expect(kite).toHaveCount(1);
});

test("the details of a song start small on a phone, and stay whole for the next song", async ({
  page,
  grooverr,
  isMobile,
}) => {
  await openDiscover(page, grooverr, "?show=songs");
  await page.getByRole("button", { name: /^Silver Kite/ }).click();
  const song = page.getByRole("region", { name: "Silver Kite" });
  await expect(song.getByRole("button", { name: /^Get/ }).first()).toBeVisible();
  const length = song.getByText("1:35");
  await expect(length).toBeVisible({ visible: !isMobile });
  const more = song.getByRole("button", { name: "More" });
  await expect(more).toBeVisible({ visible: isMobile });
  if (!isMobile) return;
  await more.click();
  await expect(length).toBeVisible();
  await page.getByRole("button", { name: /^Sunset Arcade/ }).click();
  await expect(page.getByRole("region", { name: "Sunset Arcade" }).getByText("Sites")).toBeVisible();
});

test("compare step artists and events by their packs", async ({ page, grooverr }) => {
  await openDiscover(page, grooverr, "?show=artists");
  const artists = page
    .getByRole("table", { name: "Step artists" })
    .getByRole("row")
    .filter({ has: page.getByRole("cell") });
  await expect(artists).toHaveText([/^M. Vale.*946/, /^Oda North.*905/]);
  const order = page.getByLabel("Order");
  await expect(order.locator("option:checked")).toHaveText("Most played");
  await order.selectOption("Score on itgcontent.net");
  await expect(artists).toHaveText([/^Oda North.*30/, /^M. Vale.*12\.5/]);
  await page.goto("/discover?show=events&order=played");
  await expect(page.getByRole("table", { name: "Events" })).toBeVisible();
  await order.selectOption("Time");
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(["On now1", "To come1", "20251"]);
});

test("find a pack by what is popular, look into it, and get it from another site", async ({
  page,
  grooverr,
  isMobile,
}) => {
  const sites = await openDiscover(page, grooverr);
  await expect(page.getByLabel("Order").locator("option:checked")).toHaveText("Most played");
  // Also what the library has. A pack whose plays nobody knows is last.
  await expect(rows(page)).toHaveText(["Lantern Nights", "Copper Garden", "Lantern Cup Extras", "Quiet Attic"]);
  const row = page.getByRole("row").filter({ has: page.getByRole("button", { name: "Lantern Nights", exact: true }) });
  const wide = { visible: !isMobile };
  await expect(row.getByRole("img", { name: "Singles: level 3 to 12, 27 charts" })).toBeVisible(wide);
  await expect(row.getByRole("img", { name: /^Plays each week, oldest first: 18, 25.*905$/ })).toBeVisible(wide);
  await expect(row.getByText("905 plays this week").filter({ visible: true })).toBeVisible();
  await expect(row.getByText("M. Vale, Oda North")).toBeVisible(wide);
  await expect(row.getByText("2 songs · 3–12")).toBeVisible({ visible: isMobile });
  // What nobody knows has an empty place.
  await expect(page.getByRole("row").filter({ hasText: "Quiet Attic" })).not.toContainText("–");
  expect(sites.asked(STATS)).toEqual([]);

  await pack(page, "Lantern Nights").click();
  await expect(page.getByRole("definition").getByRole("link", { name: "M. Vale" })).toBeVisible();
  await expect(page.getByText("905 plays and 129 players this week · popularity 5,210.5")).toBeVisible();
  await expect(page.getByText("20,417 plays", { exact: true })).toBeVisible();
  const offers = page.getByRole("list", { name: "Sites" }).getByRole("listitem");
  await expect(offers).toHaveText(["StepManiaOnline45 MB · 20 Feb 2026", "Etterna Onlinesize not known"]);
  await page.getByRole("button", { name: "Plays on ArrowCloud since 26 Feb 2026" }).click();
  await expect(page.getByText("Silver KiteLevel 9312 plays58 players")).toBeVisible();
  await expect(page.getByText("Slow LanternLevel –1 play1 player")).toBeVisible();
  expect(sites.asked(STATS)).toEqual(["publications/lantern-nights/stats"]);

  await page.getByRole("button", { name: /^Silver Kite/ }).click();
  const song = page.getByRole("region", { name: "Silver Kite" });
  await expect(song).toContainText("1:35");
  await expect(song.getByRole("list", { name: "Levels" })).toContainText("Hard 9");
  await song.getByRole("button", { name: "Close the song" }).click();
  await expect(song).toBeHidden();

  await page.getByRole("button", { name: "Other ways to get Lantern Nights" }).click();
  await page.getByRole("menuitem", { name: "Get from Etterna Online" }).click();
  await expect.poll(sites.wanted).toBe("sites/etterna-online/releases/pack-7");
  // The button is the progress.
  await expect(packs(page).getByText("40 %").first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Try Lantern Nights again" }).first()).toBeVisible();
  await page.getByRole("button", { name: "Downloads, 1 failed" }).click();
  await expect(page.getByRole("dialog").getByText("The site does not answer.")).toBeVisible();
});

test("AC-39: the packs say how large their downloads are, and the smallest can come first", async ({
  page,
  grooverr,
}) => {
  const sites = await openDiscover(page, grooverr);
  await page.getByLabel("Order").selectOption("Smallest download");
  // No site says the size of the last one.
  await expect(rows(page)).toHaveText(["Lantern Nights", "Lantern Cup Extras", "Copper Garden", "Quiet Attic"]);
  const sizes = ["45 MB", "96 MB", "1.3 GB"];
  for (const size of sizes) await expect(packs(page).getByText(size).filter({ visible: true })).toBeVisible();
  expect(sites.asked("ReleaseService/GetRelease")).toEqual([]);
});

test("AC-21: another order never changes how many packs there are", async ({ page, grooverr }) => {
  await openDiscover(page, grooverr);
  const order = page.getByLabel("Order");
  for (const name of [
    "Most players",
    "Popularity on ArrowCloud",
    "Most played on Etterna Online",
    "Newest",
    "Name",
    "Number of songs",
    "Smallest download",
    "Most played",
  ]) {
    await order.selectOption(name);
    await expect(order.locator("option:checked")).toHaveText(name);
    await expect(tab(page, /^Packs 4$/)).toBeVisible();
    await expect(rows(page)).toHaveCount(4);
  }
  await order.selectOption("Name");
  await expect(rows(page).first()).toHaveText("Copper Garden");
  await page.reload();
  await expect(order.locator("option:checked")).toHaveText("Name");
});

test("choose filters, see them as labels, and take one away", async ({ page, grooverr }) => {
  await openDiscover(page, grooverr, "");
  await page.getByRole("button", { name: "Filters" }).click();
  const area = page.getByRole("toolbar", { name: "Filters" });
  await area.getByRole("button", { name: "Level" }).click();
  await page.getByRole("menuitemcheckbox", { name: "9", exact: true }).click();
  await page.getByRole("menuitemcheckbox", { name: "11", exact: true }).click();
  await page.keyboard.press("Escape");
  // All kinds that can use the filter show.
  await expect(tab(page, /^All/)).toHaveAttribute("aria-selected", "true");
  await expect(tab(page, /^Events/)).toBeHidden();
  await expect(page.getByText("A pack or song is left out if no site knows this about it.")).toBeVisible();
  await expect(rows(page)).toHaveText(["Lantern Nights"]);
  await tab(page, /^Packs/).click();
  await area.getByRole("button", { name: "Tag" }).click();
  await page.getByRole("menuitemradio", { name: "technical" }).click();
  await area.getByRole("button", { name: "Available on" }).click();
  await page.getByRole("menuitemradio", { name: "Etterna Online" }).click();
  // The labels stay when the area is closed, and the address has all of it.
  await page.getByRole("button", { name: "Filters" }).click();
  await expect(area).toBeHidden();
  await page.reload();
  await expect(page.getByRole("list", { name: "Filters that are on" }).getByRole("listitem")).toHaveText([
    "technical",
    "Level 9–11",
    "On Etterna Online",
  ]);
  await label(page, "Level 9–11").click();
  await expect(label(page, "Level 9–11")).toBeHidden();
  await expect(rows(page)).toHaveText(["Lantern Nights"]);
  await label(page, "technical").click();
  await label(page, "On Etterna Online").click();
  await expect(rows(page)).toHaveCount(4);
});

test("a filter for packs only hides the other tabs, and they come back without it", async ({ page, grooverr }) => {
  await openDiscover(page, grooverr, "?size=small&show=songs");
  await expect(tab(page, /./)).toHaveText([/^All/, /^Packs/]);
  await label(page, "Below 10 songs").click();
  await tab(page, /^Packs/).click();
  await expect(tab(page, /./)).toHaveText([/^All/, /^Events/, /^Packs/, /^Songs/, /^Step artists/, /^Players/]);
});

test("each number of a site is an order, and the list shows the number", async ({ page, grooverr, isMobile }) => {
  const sites = await openDiscover(page, grooverr);
  const order = page.getByLabel("Order");
  const first = packs(page)
    .getByRole("row")
    .filter({ has: page.getByRole("cell") })
    .first();
  for (const [name, title, number] of [
    ["Most players", "Lantern Nights", "129 players this week"],
    ["Popularity on ArrowCloud", "Copper Garden", "popularity 6,433"],
    ["Most played on Etterna Online", "Lantern Nights", "20,417 plays on Etterna"],
  ] as const) {
    await order.selectOption(name);
    await expect(first).toContainText(title);
    await expect(first.getByText(number).filter({ visible: true })).toBeVisible();
  }
  sites.turnOff("sites/arrowcloud");
  await page.goto("/discover?show=packs&order=popularity");
  await expect(order.locator("option")).toHaveText([
    "Most played on Etterna Online",
    "Newest",
    "Name",
    "Number of songs",
    "Smallest download",
  ]);
  await expect(order.locator("option:checked")).toHaveText("Most played on Etterna Online");
  await expect(page.getByText("Players this week")).toHaveCount(0);
  // Without the plays, step artists are sorted by their score, so its column shows.
  await page.goto("/discover?show=artists");
  if (isMobile) await expect(page.getByText(/^score\s30/)).toBeVisible();
  else await expect(page.getByRole("columnheader", { name: "itgcontent.net score" })).toBeVisible();
});

test("AC-23: an empty list names the filter that caused it, and takes it away", async ({ page, grooverr }) => {
  await openDiscover(page, grooverr, "?show=packs&event=events/lantern-cup-2026&tag=waltz");
  // Without either of them, there are some.
  await expect(page.getByText("“waltz” leaves nothing here.")).toBeVisible();
  await expect(page.getByText("The library has all")).toBeHidden();
  await page.getByRole("list").getByRole("button", { name: "Take “waltz” away" }).last().click();
  await expect(rows(page)).toHaveText(["Lantern Nights", "Lantern Cup Extras"]);
  // Only this one can say that the library has all.
  await page.goto("/discover?show=packs&missing=true&q=extras");
  await expect(page.getByText("The library has all that is in this list.")).toBeVisible();
  await page.goto("/discover?show=packs&missing=true&q=nobody");
  await expect(page.getByText("“nobody” leaves nothing here.")).toBeVisible();
  await expect(page.getByText("The library has all")).toBeHidden();
});

test("open an event from the row of a pack, see its packs and songs, and go back", async ({ page, grooverr }) => {
  await openDiscover(page, grooverr);
  await packs(page).getByRole("link", { name: "Lantern Cup 2026, on now" }).first().click();
  await expect(page.getByText(/20 Feb.+20 Apr 2026 · Online · by Kite Club/)).toBeVisible();
  await expect(rows(page)).toHaveText(["Lantern Nights", "Lantern Cup Extras"]);
  await tab(page, /^Songs/).click();
  await expect(page.getByText("Songs known for 1 of 2 packs. Open a pack to see its songs.")).toBeVisible();
  await page.getByRole("link", { name: "Show these packs" }).click();
  await expect(rows(page)).toHaveCount(2);
  await label(page, "Lantern Cup 2026").click();
  await expect(rows(page)).toHaveCount(4);

  await tab(page, /^Events 3/).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(["On now1", "To come1", "20251"]);
  await page.getByRole("link", { name: "Lantern Cup 2026" }).click();
  await expect(rows(page)).toHaveCount(2);
  await page.goBack();
  await expect(tab(page, /^Events 3/)).toHaveAttribute("aria-selected", "true");
});

test("find a step artist by another name, and what there is by them", async ({ page, grooverr }) => {
  const sites = await openDiscover(page, grooverr);
  await tab(page, /^Step artists/).click();
  const artists = page
    .getByRole("table", { name: "Step artists" })
    .getByRole("row")
    .filter({ has: page.getByRole("cell") });
  await expect(artists).toHaveText([/^M. Vale.*946/, /^Oda North.*905/]);
  await page.getByLabel("Search all sites").fill("mvale");
  await expect(artists).toHaveText([/^M. Valealso MVale/]);
  // This asks a site, so only for one that is open.
  const ofSongs = () => sites.asked(PACKS).filter((filter) => filter.includes("has_songs_by"));
  expect(ofSongs()).toEqual([]);
  await page.getByRole("link", { name: "M. Vale" }).click();
  await expect(label(page, "Steps by M. Vale")).toBeVisible();
  await expect(rows(page)).toHaveText(["Lantern Nights", "Lantern Cup Extras"]);
  expect(new Set(ofSongs()).size).toBe(1);
});

test("AC-22: a pack says the same in Packs, Events, Step artists and Library, but Library has no plays", async ({
  page,
  grooverr,
  isMobile,
}) => {
  await grooverr.setUp();
  await makeUpSites(page, grooverr);
  // All that a row says about it, but its name and its number of songs, which are those of the library there.
  const factsIn = async (name: string) => {
    const row = page.getByRole("row").filter({ has: page.getByRole("button", { name, exact: true }) });
    await expect(row.getByRole("link", { name: "Lantern Cup 2026, on now" })).toBeVisible();
    if (isMobile) return [];
    await expect(row.getByText("17 players this week").filter({ visible: true })).toBeVisible();
    await expect(row.getByText("stream")).toBeVisible();
    await expect(row.getByText("M. Vale")).toBeVisible();
    await expect(row.getByText("2025", { exact: true })).toBeVisible();
    const pictures = await row.getByRole("img").all();
    return Promise.all(pictures.map((each) => each.getAttribute("aria-label")));
  };
  await page.goto("/discover");
  await logIn(page);
  const inPacks = await factsIn("Lantern Cup Extras");
  for (const search of [
    "show=packs&event=events/lantern-cup-2026",
    "show=packs&artist=step-artists/m-vale",
    "q=extras",
  ]) {
    await page.goto(`/discover?${search}`);
    expect(await factsIn("Lantern Cup Extras")).toEqual(inPacks);
  }
  await page.goto("/library");
  // Plays in Library would look like those of the person.
  expect(await factsIn("Made-up Pack")).toEqual(inPacks.filter((each) => !each?.startsWith("Plays")));
  await expect(page.getByText("plays this week")).toHaveCount(0);
});

test("see all songs with their packs, and get a pack or only the song", async ({ page, grooverr }) => {
  const sites = await openDiscover(page, grooverr);
  await tab(page, /^Songs 7/).click();
  await expect(page.getByLabel("Order").locator("option:checked")).toHaveText("Most played");
  const arcade = page.getByRole("row").filter({ hasText: "Sunset Arcade" });
  await expect(arcade.getByRole("list", { name: "Levels" })).toContainText("Hard 9");
  // One call has the packs of all songs.
  expect(sites.asked(PACKS).filter((filter) => filter.startsWith("path in"))).toEqual([
    'path in ["publications/lantern-nights", "publications/copper-garden"]',
  ]);

  await expect(page.getByRole("row").filter({ hasText: "Paper Moon" })).toContainText("Level 5–11");
  await expect(page.getByRole("row").filter({ hasText: "Tin Roof" })).toContainText("Levels not known");

  await page.getByRole("button", { name: "Other ways to get Quiet Harbor" }).click();
  await page.getByRole("menuitem", { name: "Only this song" }).click();
  await expect.poll(sites.wanted).toBe("sites/etterna-online/releases/song-7");
  // The choice was for one time.
  await page.getByRole("button", { name: "Get the pack of Sunset Arcade" }).click();
  await expect.poll(sites.wanted).toBe("sites/stepmania-online/releases/pack-1");

  await arcade.getByRole("link", { name: "Lantern Nights" }).click();
  await expect(tab(page, /^Packs/)).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("list", { name: "Sites" })).toBeVisible();
});

test("see what people play at a level, by its plays or in another order", async ({ page, grooverr }) => {
  await openDiscover(page, grooverr, "?show=songs&min=9&max=9");
  const order = page.getByLabel("Order");
  const songs = page
    .getByRole("table", { name: "Songs" })
    .getByRole("row")
    .filter({ has: page.getByRole("cell") })
    .filter({ hasText: /Vale|Parade|North/ });
  await expect(order.locator("option:checked")).toHaveText("Most played");
  await expect(songs.first()).toContainText("Silver Kite");
  await order.selectOption("Name");
  await expect(songs.first()).toContainText("Paper Moon");
  await order.selectOption("Artist");
  await expect(order.locator("option:checked")).toHaveText("Artist");
  // A song without singles shows the levels of what it has.
  await page.goto("/discover?show=songs&min=13&max=13");
  const doubles = page.getByRole("row").filter({ hasText: "Neon Parade" });
  await expect(doubles).toContainText(/Hard 13\s*doubles/);
});

test("open a step artist from the row of a pack", async ({ page, grooverr, isMobile }) => {
  test.skip(isMobile, "a phone has no room for them");
  await openDiscover(page, grooverr);
  await packs(page).getByRole("link", { name: "Oda North" }).click();
  await expect(label(page, "Steps by Oda North")).toBeVisible();
  await expect(rows(page)).toHaveText(["Lantern Nights"]);
});

test("a search finds events, step artists, packs and songs, and a pasted link still works", async ({
  page,
  grooverr,
}) => {
  await openDiscover(page, grooverr, "");
  const field = page.getByLabel("Search all sites");
  await field.fill("lantern");
  await expect(page.getByRole("region", { name: "Events" }).getByRole("link")).toHaveText([
    "Lantern Cup 2026",
    "Lantern Cup 2025",
  ]);
  await expect(page.getByRole("region", { name: "Step artists" })).toBeHidden();
  await expect(pack(page, "Lantern Nights")).toBeVisible();
  await expect(page.getByRole("link", { name: "Lantern Cup Extras is in the library" })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Slow Lantern/ })).toBeVisible();
  await tab(page, /^Songs 1/).click();
  await expect(pack(page, "Lantern Nights")).toBeHidden();
  await field.fill("oda");
  await tab(page, /^All/).click();
  await page.getByRole("region", { name: "Step artists" }).getByRole("link", { name: "Oda North" }).click();
  await expect(label(page, "Steps by Oda North")).toBeVisible();
  await expect(field).toHaveValue("");

  await page.goto("/discover");
  await field.fill("nobody made this");
  await expect(page.getByText("“nobody made this” leaves nothing here.")).toBeVisible();
  await field.fill("https://example.com/pack.zip");
  await expect(page.getByText("Get what is at this link")).toBeVisible();
  await page.getByRole("button", { name: "Close the search" }).click();
  await expect(field).toHaveValue("");
});

test("a site that blocks programs says so, and a download from it offers other ways", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const sites = await makeUpSites(page, grooverr);
  sites.blockOn("sites/etterna-online");
  await page.goto("/discover?show=packs");
  await logIn(page);
  await expect(
    page.getByText(
      "Etterna Online blocks programs. Its list is from yesterday. Grooverr asks again tomorrow at 14:10.",
    ),
  ).toBeVisible();
  await page.getByRole("button", { name: "Other ways to get Lantern Nights" }).click();
  await page.getByRole("menuitem", { name: "Get from Etterna Online" }).click();
  await page.getByRole("button", { name: /^Etterna Online blocks programs. Other ways/ }).click();
  await expect(page.getByRole("menuitem", { name: "Open its page on Etterna Online" })).toBeVisible();
  await page.getByRole("menuitem", { name: "Get from StepManiaOnline" }).click();
  await expect.poll(sites.wanted).toBe("sites/stepmania-online/releases/pack-1");
});

test("a pack that lacks songs says so in both places, and one press gets all of it", async ({
  page,
  grooverr,
  isMobile,
}) => {
  await grooverr.setUp();
  const sites = await makeUpSites(page, grooverr);
  sites.loseSongs();
  await page.goto("/discover");
  await logIn(page);
  const get = page.getByRole("button", { name: /^Get all songs of/ });
  // A wide row has the word in its heading.
  const count = isMobile ? page.getByText("3 of 5 songs") : page.getByRole("cell", { name: "3 of 5", exact: true });
  await expect(count).toBeVisible();
  await expect(get).toBeVisible();
  // Discover says what the sites have, and Library what the disk has. A phone has no room for the levels.
  if (!isMobile) await expect(page.getByRole("img", { name: /level 8, 5 charts/ })).toBeVisible();
  await page.goto("/library");
  if (!isMobile) await expect(page.getByRole("img", { name: /level 8, 3 charts/ })).toBeVisible();
  await expect(count).toBeVisible();
  await get.click();
  // From where its first songs came, and not from the first site.
  await expect.poll(sites.wanted).toBe("sites/etterna-online/releases/pack-9");
});

test("AC-20: a pack that was copied in by hand is linked to a release, and then gets the rest", async ({
  page,
  grooverr,
}) => {
  await grooverr.setUp();
  const sites = await makeUpSites(page, grooverr);
  sites.loseSongs();
  sites.forgetRelease();
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: /^Made-up Pack/ }).click();
  await expect(page.getByRole("button", { name: /^Get all songs of/ })).toBeHidden();
  await page.getByRole("button", { name: "Source: Not known" }).click();
  await expect(page.getByRole("menuitemradio", { name: "Not known" })).toBeChecked();
  await expect(page.getByRole("menuitemradio", { name: "StepManiaOnline 45 MB" })).toBeVisible();
  await page.getByRole("menuitemradio", { name: "Etterna Online" }).click();
  await expect(page.getByRole("button", { name: "Source: Etterna Online" })).toBeVisible();
  await page.getByRole("button", { name: /^Get all songs of/ }).click();
  await expect.poll(sites.wanted).toBe("sites/etterna-online/releases/pack-9");
});

test("find a pack with only the keyboard", async ({ page, grooverr, isMobile }) => {
  test.skip(isMobile, "a phone has no keyboard");
  await openDiscover(page, grooverr);
  await expect(pack(page, "Lantern Nights")).toBeVisible();
  await page.keyboard.press("/");
  await expect(page.getByLabel("Search all sites")).toBeFocused();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  await page.keyboard.press("Tab");
  const area = page.getByRole("toolbar", { name: "Filters" });
  await area.getByLabel("Event").focus();
  await page.keyboard.type("Lantern Cup 2026");
  await expect(label(page, "Lantern Cup 2026")).toBeVisible();
  await label(page, "Lantern Cup 2026").focus();
  await page.keyboard.press("Enter");
  await expect(label(page, "Lantern Cup 2026")).toBeHidden();
  await pack(page, "Copper Garden").focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("list", { name: "Sites" })).toBeVisible();
});

test("hear a song before it is downloaded, and the next one with one press", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const sites = await makeUpSites(page, grooverr);
  await page.goto("/discover?q=silver");
  await logIn(page);
  await page.getByRole("button", { name: /^Silver Kite/ }).click();
  await expect(page.getByRole("region", { name: "Silver Kite" })).toContainText("1:35");
  // A site can count it as a download, so nothing asks for it before a person does.
  expect(sites.asked("ReleaseService/GetReleasePreview")).toEqual([]);
  await page.getByRole("button", { name: "Close the song" }).click();
  // In a list, a press on the button does not open the song.
  await page.getByRole("button", { name: "Play Silver Kite" }).click();
  await expect(page.getByRole("region", { name: "Silver Kite" })).toBeHidden();
  const bar = page.getByRole("region", { name: "Preview" });
  await expect(bar).toContainText("Silver Kite");
  await expect(bar).toContainText("0:20");
  const arrows = page.getByRole("region", { name: "Arrows" });
  const hard = arrows.getByRole("button", { name: "Hard 9" });
  await expect(hard).not.toHaveAttribute("aria-current", "true");
  await hard.click();
  await expect(hard).toHaveAttribute("aria-current", "true");

  await bar.getByRole("button", { name: "Arrows" }).click();
  await page.getByLabel("Search all sites").fill("lantern");
  await page.getByRole("button", { name: /^Slow Lantern/ }).click();
  await expect(bar).toContainText("Slow Lantern");
  await bar.getByRole("button", { name: "Arrows" }).click();
  await expect(hard).toHaveAttribute("aria-current", "true");
  expect(sites.asked("ReleaseService/GetReleasePreview")).toHaveLength(2);
});

test("AC-8: go through the songs of a site, and get only those that somebody goes to", async ({ page, grooverr }) => {
  const sites = await openDiscover(page, grooverr);
  await pack(page, "Copper Garden").click();
  const songs = page.getByRole("table", { name: "Songs" });
  const play = songs.getByRole("button", { name: /^Play / });
  await expect(play.nth(1)).toBeVisible();
  const names = await play.evaluateAll((all) => all.map((each) => (each.ariaLabel ?? "").replace("Play ", "")));
  await play.first().click();
  const bar = page.getByRole("region", { name: "Preview" });
  await bar.getByRole("button", { name: "Arrows" }).click();
  await expect(bar.getByRole("button", { name: "No previous song" })).toBeDisabled();
  await bar.getByRole("button", { name: "Next song" }).click();
  await expect(bar).toContainText(names[1] ?? "");
  // No song was open in the page, so none opens.
  await expect(page.getByRole("button", { name: "Close the song" })).toBeHidden();
  expect(sites.asked("ReleaseService/GetReleasePreview")).toHaveLength(2);

  await songs.getByRole("button", { name: names[0] ?? "", exact: true }).click();
  await bar.getByRole("button", { name: "Next song" }).click();
  await expect(page.getByRole("region", { name: names[1] ?? "" })).toBeVisible();
});

test("a song that its site cannot give says why", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await makeUpSites(page, grooverr);
  await page.route("**/grooverr.v1.ReleaseService/GetReleasePreview", (route) =>
    route.fulfill({
      status: 400,
      json: { code: "failed_precondition", message: "The site has no file of this song." },
    }),
  );
  await page.goto("/discover?q=silver");
  await logIn(page);
  await page.getByRole("button", { name: /^Silver Kite/ }).click();
  await page.getByRole("button", { name: "Play this song" }).click();
  const bar = page.getByRole("region", { name: "Preview" });
  await expect(bar.getByRole("status")).toHaveText("The site has no file of this song.");
  await expect(bar.getByRole("button", { name: "Play", exact: true })).toBeVisible();
});

test("look again, and see which site does not answer", async ({ page, grooverr }) => {
  const sites = await openDiscover(page, grooverr, "?order=newest");
  await expect(pack(page, "Copper Garden")).toBeVisible();
  sites.addPack("Amber Quay");
  sites.failOn("sites/stepmania-online");
  await page.getByRole("button", { name: "Look again" }).click();
  await expect(pack(page, "Amber Quay")).toBeVisible();
  expect(sites.asked("SiteService/RefreshSite")).toContain("sites/stepmania-online");
  await page.reload();
  await expect(page.getByText(/^StepManiaOnline: The site does not answer./)).toBeVisible();
  // What it said before is still there, with its age.
  await pack(page, "Copper Garden").click();
  await expect(page.getByText("as it was on 1 Mar 2026")).toBeVisible();
});

test("look again shows which site is being read, until it is done", async ({ page, grooverr }) => {
  const sites = await openDiscover(page, grooverr);
  sites.readSlowly();
  await page.getByRole("button", { name: "Look again" }).click();
  await expect(page.getByText("Grooverr reads StepManiaOnline now.")).toBeVisible();
  await expect(pack(page, "Lantern Nights")).toBeVisible();
  sites.haveRead();
  await expect(page.getByText("Grooverr reads StepManiaOnline now.")).toBeHidden({ timeout: 10_000 });
});

test("at the first start, the packs show by themselves when a site is read", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const sites = await makeUpSites(page, grooverr);
  sites.forgetAll();
  await page.goto("/discover");
  await logIn(page);
  await expect(page.getByText("Grooverr reads the sites now")).toBeVisible();
  await expect(page.getByText(/does not answer|gets nothing from/)).toBeHidden();
  sites.haveRead();
  await expect(pack(page, "Lantern Nights")).toBeVisible({ timeout: 10_000 });
});

test("without a pack, and with a site that is down, the page does not wait for ever", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const sites = await makeUpSites(page, grooverr);
  sites.forgetAll();
  sites.failOn("sites/stepmania-online");
  await page.clock.install();
  await page.goto("/discover?show=packs");
  await logIn(page);
  await expect(page.getByText(/^StepManiaOnline: The site does not answer./)).toBeVisible();
  await expect(page.getByText("No site has given a list of packs yet.")).toBeVisible();
  await expect(page.getByText("Grooverr reads the sites now")).toBeHidden();
  const asked = sites.asked(PACKS).length;
  await page.clock.runFor(30_000);
  expect(sites.asked(PACKS)).toHaveLength(asked);
});

test("a song of the library shows the packs that have its chart, and says nothing if no site knows it", async ({
  page,
  grooverr,
  isMobile,
}) => {
  await grooverr.setUp();
  await makeUpSites(page, grooverr);
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: /^Made-up Pack/ }).click();
  await page.getByRole("button", { name: "Neon Harbor" }).click();
  const known = page.getByRole("region", { name: "Neon Harbor" });
  // On a phone, the facts are folded.
  if (isMobile) await known.getByRole("button", { name: "More" }).click();
  await expect(known.getByText("Found in")).toBeVisible();
  await expect(known.getByRole("link", { name: "Lantern Nights" })).toBeVisible();
  // The publication of its own pack is left out.
  await expect(known.getByRole("link", { name: "Lantern Cup Extras" })).toBeHidden();
  await known.getByRole("link", { name: "Lantern Nights" }).click();
  await expect(page).toHaveURL(/\/discover\?/);

  await page.goto("/library");
  await page.getByRole("button", { name: /^Made-up Pack/ }).click();
  await page.getByRole("button", { name: "Paper Comet" }).click();
  const unknown = page.getByRole("region", { name: "Paper Comet" });
  await expect(unknown.getByText("Found in")).toBeHidden();
});

test("an opened pack in Discover says how many of its songs the library has", async ({ page, grooverr }) => {
  await openDiscover(page, grooverr);
  await pack(page, "Copper Garden").click();
  await expect(page.getByText("You have 2 songs of it.")).toBeVisible();
});

test("the library says what the sites know of a pack, and finds packs by event and tag", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await makeUpSites(page, grooverr);
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: /^Made-up Pack/ }).click();
  await expect(page.getByRole("link", { name: "Lantern Cup 2026", exact: true })).toBeVisible();
  await page.getByRole("link", { name: "Made-up Pack in Discover" }).click();
  await expect(page.getByLabel("Search all sites")).toHaveValue("Lantern Cup Extras");
  await expect(page.getByRole("list", { name: "Sites" })).toContainText("StepManiaOnline");

  await page.goto("/library");
  await page.getByRole("button", { name: "Filters" }).click();
  await page.getByRole("button", { name: "Event" }).click();
  await page.getByRole("menuitemradio", { name: "Lantern Cup 2026" }).click();
  await expect(page.getByRole("button", { name: /^Made-up Pack/ })).toBeVisible();
  // The real program finds the songs and the charts of the pack.
  await expect(page.getByRole("tab", { name: "Songs 3" })).toBeVisible();
  await expect(page.getByRole("tab", { name: "Charts 6" })).toBeVisible();
  await page.getByRole("tab", { name: "Packs 1" }).click();
  await page.getByRole("button", { name: "Tag" }).click();
  await page.getByRole("menuitemradio", { name: "stream" }).click();
  await expect(page.getByRole("button", { name: /^Made-up Pack/ })).toBeVisible();
});

test("a pack of the library without an event opens, and says what the sites know", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const sites = await makeUpSites(page, grooverr);
  sites.forgetEvents();
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: /^Made-up Pack/ }).click();
  await expect(page.getByText("Steps by")).toBeVisible();
  await expect(page.getByRole("table", { name: "Songs of Made-up Pack" })).toBeVisible();
});

test("put a new pack on a playlist at once", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await makeUpSites(page, grooverr);
  const { path } = await grooverr.call("PlaylistService/CreatePlaylist", { playlist: { displayName: "Party" } });
  await page.goto("/discover");
  await logIn(page);
  await page.getByRole("button", { name: "Downloads", exact: true }).click();
  const files = { "Tide Pack/Slow Tide/song.sm": SLOW_TIDE };
  await page
    .locator("input[type=file]")
    .setInputFiles({ name: "tides.zip", mimeType: "application/zip", buffer: zipOf(files) });
  await page.getByRole("button", { name: "Put tides.zip on a playlist" }).click();
  const dialog = page.getByRole("dialog", { name: "Put it on a playlist" });
  await dialog.getByRole("button", { name: /^Party/ }).click();
  await expect(dialog.getByRole("button", { name: /^Party.*1 song/ })).toBeDisabled();
  const party = JSON.stringify(await grooverr.call("PlaylistService/GetPlaylist", { path }));
  expect(party).toContain("Slow Tide");

  await dialog.getByRole("button", { name: "New playlist" }).click();
  await dialog.getByLabel("Name of the new playlist").fill("Tides");
  await dialog.getByRole("button", { name: "Make the playlist" }).click();
  await expect(dialog.getByRole("button", { name: /^Tides.*1 song/ })).toBeDisabled();
});

test("a zip file comes into the library, and one without songs says why not", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await makeUpSites(page, grooverr);
  await page.goto("/library");
  await logIn(page);
  await expect(page.getByRole("status")).toHaveText("1 pack");
  await page.getByRole("link", { name: "Discover", exact: true }).click();
  await page.getByRole("button", { name: "Downloads", exact: true }).click();
  const dialog = page.getByRole("dialog");
  const send = (name: string, files: Record<string, string>) =>
    dialog.locator("input[type=file]").setInputFiles({ name, mimeType: "application/zip", buffer: zipOf(files) });
  await send("tides.zip", { "Tide Pack/Slow Tide/song.sm": SLOW_TIDE });
  const line = dialog.getByRole("listitem");
  await expect(line.filter({ hasText: "tides.zip" })).toContainText("In library");
  await send("empty.zip", { "readme.txt": "Nothing here" });
  await expect(line.filter({ hasText: "empty.zip" }).getByRole("button", { name: /^Try/ })).toBeVisible();
  await dialog.getByRole("button", { name: "Clear empty.zip" }).click();
  await expect(line).toHaveCount(1);
  await page.keyboard.press("Escape");
  // The library reads the new pack without a reload.
  await page.getByRole("link", { name: "Library", exact: true }).click();
  await expect(page.getByRole("status")).toHaveText("2 packs");
  await expect(page.getByRole("button", { name: "Tide Pack", exact: true })).toBeVisible();
});

test("AC-35: watch a player of a site, see what they played last, and get a pack of it", async ({ page, grooverr }) => {
  const sites = await openDiscover(page, grooverr, "?show=players");
  await expect(page.getByText("Nobody is watched yet.")).toBeVisible();
  await page.goto("/discover?show=players&q=kite");
  const players = page.getByRole("table", { name: "Players" });
  await expect(players.getByRole("button", { name: "Watch Kite" })).toHaveCount(2);
  await players.getByRole("button", { name: "Watch Kite" }).first().click();
  await expect(players.getByRole("button", { name: "Watch Kite" }).first()).toHaveAttribute("aria-pressed", "true");
  await page.goto("/discover?show=players");
  const last = page
    .getByRole("rowgroup", { name: "Played last" })
    .getByRole("row")
    .filter({ has: page.getByRole("cell") });
  await expect(last.first()).toContainText("93.40 %");
  await expect(last.first()).toContainText("28 Feb 2026");
  await expect(last.last()).toContainText("No result");
  // No site has a pack with it, so there is nothing to open or to get.
  await expect(last.last().getByRole("button", { disabled: false })).toHaveCount(0);
  await last.first().getByRole("button", { name: "Get the pack of Slow Lantern" }).click();
  await expect.poll(sites.wanted).toBe("sites/stepmania-online/releases/pack-1");
  await players.getByRole("link", { name: "Kite", exact: true }).click();
  await expect(label(page, "Played by Kite")).toBeVisible();
  await expect(page.getByText("1,234 plays, the last on 28 Feb 2026")).toBeVisible();
  await expect(page.getByLabel("Order")).toHaveValue("last");
  await expect(page.getByRole("button", { name: /^(Silver Kite|Slow Lantern|Neon Parade)/ })).toHaveText([
    /Slow Lantern/,
  ]);
  await tab(page, /^Packs/).click();
  await expect(rows(page)).toHaveText(["Lantern Nights"]);
  await label(page, "Played by Kite").click();
  await expect(rows(page)).toHaveCount(4);
});

test("AC-36: a download shows in the top bar of each place, and its failure only for who can correct it", async ({
  page,
  browser,
  grooverr,
}) => {
  await openDiscover(page, grooverr);
  await page.getByRole("button", { name: "Get Lantern Nights", exact: true }).click();
  await page.getByRole("link", { name: "Library", exact: true }).click();
  await page.getByRole("button", { name: "Downloads, 1 at work" }).click();
  const panel = page.getByRole("dialog", { name: "Downloads" });
  await expect(panel.getByText("40 %")).toBeVisible();
  await expect(panel.getByRole("button", { name: "Try Lantern Nights again" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Downloads, 1 failed", includeHidden: true })).toBeVisible();

  // This one fails on the server, so that somebody else sees it too.
  await panel
    .locator("input[type=file]")
    .setInputFiles({ name: "empty.zip", mimeType: "application/zip", buffer: zipOf({ "readme.txt": "Nothing" }) });
  const failed = async () => JSON.stringify(await grooverr.call("DownloadService/ListDownloads", {}));
  await expect.poll(failed).toContain("FAILED");
  // The list of all that is wrong leaves it to the downloads.
  await expect(page.getByRole("button", { name: /^Health/ })).toBeHidden();
  await grooverr.call("UserService/CreateUser", { id: "bob", user: { password: PASSWORD } });
  const other = await (await browser.newContext()).newPage();
  await other.goto(`${grooverr.url}/library`);
  await logIn(other, "bob");
  await other.getByRole("button", { name: "Downloads", exact: true }).click();
  const list = other.getByRole("dialog", { name: "Downloads" });
  await expect(list).toContainText("empty.zip");
  await expect(other.getByRole("button", { name: /^Downloads, / })).toBeHidden();
  await expect(list.getByRole("button", { name: "Clear empty.zip" })).toBeHidden();
});

test("AC-40: a download of somebody else shows on an open page, and its pack comes into the library", async ({
  page,
  browser,
  grooverr,
}) => {
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  await expect(page.getByRole("status")).toHaveText("1 pack");
  const other = await (await browser.newContext()).newPage();
  await other.goto(`${grooverr.url}/library`);
  await logIn(other);
  await other.getByRole("button", { name: "Downloads", exact: true }).click();
  const send = (name: string, files: Record<string, string>) =>
    other.locator("input[type=file]").setInputFiles({ name, mimeType: "application/zip", buffer: zipOf(files) });
  await send("empty.zip", { "readme.txt": "Nothing" });
  await expect(page.getByRole("button", { name: "Downloads, 1 failed" })).toBeVisible({ timeout: 10_000 });
  await send("tides.zip", { "Tide Pack/Slow Tide/song.sm": SLOW_TIDE });
  await expect(page.getByRole("status")).toHaveText("2 packs", { timeout: 10_000 });
  await page.getByRole("button", { name: /^Downloads/ }).click();
  await expect(page.getByRole("list", { name: "Downloads" }).getByRole("listitem").first()).toContainText("alice");
});

test("files that are dropped show while they are sent, and each of them comes", async ({ page, grooverr }) => {
  await openDiscover(page, grooverr);
  await expect(pack(page, "Lantern Nights")).toBeVisible();
  const held = Promise.withResolvers<void>();
  await page.route("**/uploads/*", async (route) => {
    await held.promise;
    // A proxy before Grooverr answers with a page.
    if (route.request().url().includes("/large.zip?"))
      return route.fulfill({ status: 413, body: "<h1>Too large</h1>" });
    return route.continue();
  });
  const files = [
    { name: "large.zip", content: [0] },
    { name: "tides.zip", content: [...zipOf({ "Tide Pack/Slow Tide/song.sm": SLOW_TIDE })] },
  ];
  const data = await page.evaluateHandle((all) => {
    const transfer = new DataTransfer();
    for (const { name, content } of all) transfer.items.add(new File([new Uint8Array(content)], name));
    return transfer;
  }, files);
  await page.dispatchEvent("main", "drop", { dataTransfer: data });
  await expect(page.getByText("Sending large.zip, tides.zip…")).toBeVisible();
  held.resolve();
  // The second one goes well, and the error of the first one stays.
  await expect(page.getByText("The file is too large for the proxy before Grooverr.")).toBeVisible();
  await expect(page.getByText(/^Sending/)).toBeHidden();
  await page.getByRole("button", { name: /^Downloads/ }).click();
  await expect(page.getByRole("dialog").getByRole("listitem").filter({ hasText: "tides.zip" })).toContainText(
    "In library",
  );
  await expect(page.getByText("The file is too large for the proxy before Grooverr.")).toBeVisible();
});

test("a download that cannot be tried again says why", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: "Downloads", exact: true }).click();
  const panel = page.getByRole("dialog", { name: "Downloads" });
  await panel
    .locator("input[type=file]")
    .setInputFiles({ name: "empty.zip", mimeType: "application/zip", buffer: zipOf({ "readme.txt": "Nothing" }) });
  await page.route("**/grooverr.v1.DownloadService/RetryDownload", (route) =>
    route.fulfill({ status: 400, json: { code: "failed_precondition", message: "The file is gone." } }),
  );
  await panel.getByRole("button", { name: "Try empty.zip again" }).click();
  await expect(panel.getByRole("alert")).toContainText("The file is gone.");
});

test("a link that is done leads to its pack, and can come again when the pack is gone", async ({ page, grooverr }) => {
  const url = "https://example.com/tide.zip";
  await openDiscover(page, grooverr, `?q=${encodeURIComponent(url)}`);
  const offer = page.getByRole("main");
  await expect(offer.getByRole("button", { name: "Get", exact: true })).toBeVisible();
  let packsOfIt = ["packs/made-up-pack"];
  await page.route("**/grooverr.v1.DownloadService/ListDownloads", (route) =>
    route.fulfill({
      json: {
        results: [{ path: "downloads/1", displayName: "tide.zip", url, state: "SUCCEEDED", packs: packsOfIt }],
        totalSize: 1,
      },
    }),
  );
  await page.reload();
  await expect(offer.getByRole("link", { name: "tide.zip is in the library" })).toBeVisible();
  packsOfIt = [];
  await page.reload();
  await expect(offer.getByRole("button", { name: "Get", exact: true })).toBeEnabled();
});

test("an empty list does not look for the reason for ever", async ({ page, grooverr }) => {
  await openDiscover(page, grooverr, "");
  await expect(pack(page, "Lantern Nights")).toBeVisible();
  // The list itself is read with pages, and only the reasons ask for one line.
  await page.route("**/grooverr.v1.PublicationService/ListPublications", (route) => {
    const request: { maxPageSize?: number } = route.request().postDataJSON();
    return request.maxPageSize === 1
      ? route.fulfill({ status: 400, json: { code: "internal", message: "no" } })
      : route.fallback();
  });
  await page.goto("/discover?show=packs&tag=waltz&q=nobody");
  await expect(page.getByText("Nothing fits “nobody” and “waltz”.")).toBeVisible();
});

test("the order keeps the focus, for who changes it with the keyboard", async ({ page, grooverr, isMobile }) => {
  test.skip(isMobile, "a phone has no keyboard");
  await openDiscover(page, grooverr);
  await expect(pack(page, "Lantern Nights")).toBeVisible();
  const order = page.getByLabel("Order");
  await order.focus();
  const before = await order.inputValue();
  await page.keyboard.press("ArrowDown");
  await expect(order).not.toHaveValue(before);
  await expect(page).toHaveURL(/order=/);
  await expect(order).toBeFocused();
});

test("a search for players that fails says so beside the other kinds", async ({ page, grooverr }) => {
  await openDiscover(page, grooverr, "");
  await expect(pack(page, "Lantern Nights")).toBeVisible();
  await page.route("**/grooverr.v1.SiteProfileService/ListSiteProfiles", (route) =>
    route.fulfill({ status: 400, json: { code: "internal", message: "The site of the players is lost." } }),
  );
  await page.goto("/discover?q=kite");
  await expect(page.getByRole("region", { name: "Players" })).toContainText("The site of the players is lost.");
});
