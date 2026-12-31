import { expect, type Page } from "@playwright/test";

import { type Grooverr, logIn, SLOW_TIDE, test } from "./server.ts";
import { makeUpSites, zipOf } from "./sites.ts";

const STATS = "PublicationService/GetPublicationStats";
const PACKS = "PublicationService/ListPublications";

/** Opens Discover with made-up sites. The name starts as that of a hook, because the lint reads `makeUpSites` as one. */
async function openDiscover(page: Page, grooverr: Grooverr, search = "") {
  await grooverr.setUp();
  const sites = await makeUpSites(page, grooverr);
  await page.goto(`/discover${search}`);
  await logIn(page);
  return sites;
}

const packs = (page: Page) => page.getByRole("list", { name: "Packs" });
const pack = (page: Page, name: string) => packs(page).getByRole("button", { name: new RegExp(`^${name}`) });

test("find a pack by what is popular, look into it, and get it from another site", async ({
  page,
  grooverr,
  isMobile,
}) => {
  const sites = await openDiscover(page, grooverr);
  // The first ranking with a time is the usual order.
  await expect(page.getByLabel("Order").locator("option:checked")).toHaveText("This week on ArrowCloud");
  await expect(packs(page).getByRole("listitem")).toHaveText([/^Lantern Nights/, /^Copper Garden/]);
  const levels = packs(page).getByRole("img", { name: "Singles: level 3 to 12, 27 charts" });
  await expect(levels).toBeVisible();
  const trend = packs(page).getByRole("img", { name: /^Players each week, oldest first: 9, 12.*129$/ });
  await expect(trend).toBeVisible({ visible: !isMobile });
  await expect(packs(page).getByText("905 plays")).toBeVisible({ visible: !isMobile });
  expect(sites.asked(STATS)).toEqual([]);

  await pack(page, "Lantern Nights").click();
  await expect(page.getByRole("link", { name: "Lantern Cup 2026" })).toBeVisible();
  await expect(page.getByRole("link", { name: "M. Vale" })).toBeVisible();
  await expect(page.getByText("Place 1 · 905 plays · 129 players")).toBeVisible();
  const offers = page.getByRole("list", { name: "Sites" }).getByRole("listitem");
  await expect(offers).toHaveText(["StepManiaOnline45 MB · 20 Feb 2026", "Zenius-I-vanishersize not known"]);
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

  await page.getByRole("button", { name: "Choose the site for Lantern Nights" }).click();
  await page.getByRole("menuitem", { name: "Get from Zenius-I-vanisher" }).click();
  await expect.poll(sites.wanted).toBe("indexers/zenius-i-vanisher/releases/pack-7");
  // The button is the progress.
  await expect(packs(page).getByText("40 %").first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Try Lantern Nights again" }).first()).toBeVisible();
  await page.getByRole("button", { name: "Downloads, 1 failed" }).click();
  await expect(page.getByRole("dialog").getByText("The site does not answer.")).toBeVisible();
});

test("choose the order, the levels, a tag and a site, and also see what the library has", async ({
  page,
  grooverr,
}) => {
  await openDiscover(page, grooverr);
  await page.getByLabel("Order").selectOption("Newest");
  const attic = page.getByRole("listitem").filter({ hasText: "Quiet Attic" });
  await expect(attic).toBeVisible();
  // Unknown is not zero.
  await expect(attic).toContainText("– songs");
  await expect(attic.getByRole("img")).toHaveCount(0);
  await expect(pack(page, "Lantern Cup Extras")).toBeHidden();
  await page.getByRole("button", { name: "Also what I have" }).click();
  await expect(pack(page, "Lantern Cup Extras")).toBeVisible();
  await expect(page.getByRole("link", { name: "Lantern Cup Extras is in the library" })).toBeVisible();

  await page.getByRole("button", { name: "Level", exact: true }).click();
  await page.getByRole("menuitem", { name: "9", exact: true }).click();
  await page.getByRole("menuitem", { name: "11", exact: true }).click();
  await page.keyboard.press("Escape");
  await expect(page.getByText("Packs whose levels no site knows are left out.")).toBeVisible();
  await expect(packs(page).getByRole("listitem")).toHaveText([/^Lantern Nights/]);
  await page.getByRole("button", { name: "Clear" }).click();
  await page.getByRole("button", { name: "Tag" }).click();
  await page.getByRole("menuitemradio", { name: "technical" }).click();
  await expect(page.getByText("Packs whose tags no site knows are left out.")).toBeVisible();
  await expect(pack(page, "Copper Garden")).toBeHidden();
  await page.getByRole("button", { name: "Clear" }).click();

  await page.getByRole("button", { name: "All sites" }).click();
  await page.getByRole("menuitemradio", { name: "Zenius-I-vanisher" }).click();
  await expect(pack(page, "Copper Garden")).toBeHidden();
  await expect(pack(page, "Lantern Nights")).toBeVisible();
  // The address has all of it.
  await page.reload();
  await expect(page.getByLabel("Order")).toHaveValue("newest");
  await expect(pack(page, "Copper Garden")).toBeHidden();
  await expect(page.getByRole("button", { name: "Zenius-I-vanisher" })).toBeVisible();
});

test("a tag in the address shows, also if it is not a common one", async ({ page, grooverr }) => {
  await openDiscover(page, grooverr, "?tag=waltz");
  await expect(packs(page).getByRole("listitem")).toHaveText([/^Copper Garden/]);
  await page.getByRole("button", { name: "waltz", exact: true }).click();
  await expect(page.getByRole("menuitemradio", { name: "waltz" })).toBeChecked();
});

test("see the packs of an event that is on now, also those of the library, and go back", async ({ page, grooverr }) => {
  await openDiscover(page, grooverr);
  await page.getByRole("button", { name: "Events" }).click();
  await expect(page.getByRole("heading", { level: 2 })).toHaveText(["On now1", "To come1", "20251"]);
  const cup = page.getByRole("link", { name: /^Lantern Cup 2026/ });
  await expect(cup).toContainText(/20 Feb.+20 Apr 2026 · Online · by Kite Club/);
  await cup.click();
  await expect(page.getByRole("heading", { name: "Lantern Cup 2026" })).toBeVisible();
  await expect(pack(page, "Lantern Nights")).toBeVisible();
  await expect(page.getByRole("link", { name: "Lantern Cup Extras is in the library" })).toBeVisible();
  await expect(pack(page, "Copper Garden")).toBeHidden();
  await page.goBack();
  await expect(cup).toBeVisible();
  await page.goBack();
  await expect(pack(page, "Copper Garden")).toBeVisible();
});

test("find a step artist, and what there is by them", async ({ page, grooverr }) => {
  const sites = await openDiscover(page, grooverr);
  await page.getByRole("button", { name: "Step artists" }).click();
  const rows = page.getByRole("table").getByRole("row");
  await expect(rows).toHaveText(["PlaceNameScore", "1Oda North88.5", "2M. Vale71"]);
  // Another name of theirs.
  await page.getByLabel("Search step artists").fill("mvale");
  await expect(rows).toHaveText(["PlaceNameScore", "2M. Valealso MVale71"]);
  // This asks a site, so only for one that is open.
  const ofSongs = () => sites.asked(PACKS).filter((filter) => filter.includes("has_songs_by"));
  expect(ofSongs()).toEqual([]);
  await page.getByRole("link", { name: "M. Vale" }).click();
  const theirs = page.getByRole("region", { name: "Packs by them" });
  await expect(theirs.getByRole("button", { name: /^Lantern Nights/ })).toBeVisible();
  const others = page.getByRole("region", { name: "Also in" });
  await expect(others.getByRole("button", { name: /^Copper Garden/ })).toBeVisible();
  expect(ofSongs()).toHaveLength(1);
});

test("see popular songs, choose another list, and get one song", async ({ page, grooverr }) => {
  const sites = await openDiscover(page, grooverr);
  await page.getByRole("button", { name: "Songs", exact: true }).click();
  const official = page.getByRole("button", { name: /^Sunset Arcade/ });
  await expect(official).toContainText("Mira Vale · Lantern Nights · score 48,920");
  // One call has the packs of all songs.
  expect(sites.asked(PACKS).filter((filter) => filter.startsWith("path in"))).toEqual([
    'path in ["publications/lantern-nights", "publications/copper-garden"]',
  ]);
  expect(sites.asked("PublicationService/GetPublication")).toEqual([]);
  await page.getByLabel("Order").selectOption("User songs on Zenius-I-vanisher");
  await expect(page.getByRole("button", { name: /^Quiet Harbor/ })).toBeVisible();
  await expect(official).toBeHidden();
  await expect(page.getByRole("button", { name: "Get the pack of Paper Moon" })).toHaveText("Pack");
  await page.getByRole("button", { name: "Get Quiet Harbor" }).click();
  await expect.poll(sites.wanted).toBe("indexers/zenius-i-vanisher/releases/song-7");
});

test("a search finds packs, songs, events and step artists, and a pasted link still works", async ({
  page,
  grooverr,
}) => {
  await openDiscover(page, grooverr);
  const field = page.getByLabel("Search all sites");
  await field.fill("lantern");
  await expect(pack(page, "Lantern Nights")).toBeVisible();
  await expect(page.getByRole("link", { name: "Lantern Cup Extras is in the library" })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Slow Lantern/ })).toBeVisible();
  await expect(page.getByText(/Zenius-I-vanisher does not answer now/)).toBeVisible();
  const links = page.getByRole("navigation", { name: "Events and step artists" });
  await expect(links.getByRole("link", { name: "Lantern Cup 2026" })).toBeVisible();
  await page.getByRole("tab", { name: "Songs 1" }).click();
  await expect(pack(page, "Lantern Nights")).toBeHidden();
  await field.fill("oda");
  await links.getByRole("link", { name: "Oda North" }).click();
  await expect(page.getByRole("heading", { name: "Oda North" })).toBeVisible();
  await expect(field).toHaveValue("");

  await field.fill("nobody made this");
  await expect(page.getByText("No site has a song with these words.")).toBeVisible();
  await field.fill("https://example.com/pack.zip");
  await expect(page.getByText("Get what is at this link")).toBeVisible();
  await page.getByRole("button", { name: "Close" }).click();
  await expect(field).toHaveValue("");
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
  await page.getByRole("button", { name: "Play this song" }).click();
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
});

test("look again, and see which site does not answer", async ({ page, grooverr }) => {
  const sites = await openDiscover(page, grooverr, "?order=newest");
  await expect(pack(page, "Copper Garden")).toBeVisible();
  sites.addPack("Amber Quay");
  sites.failOn("indexers/stepmania-online");
  await page.getByRole("button", { name: "Look again" }).click();
  await expect(pack(page, "Amber Quay")).toBeVisible();
  expect(sites.asked("IndexerService/RefreshIndexer")).toContain("indexers/stepmania-online");
  await page.reload();
  await expect(page.getByText(/^StepManiaOnline does not answer now/)).toBeVisible();
  // What it said before is still there, with its age.
  await pack(page, "Copper Garden").click();
  await expect(page.getByText("as it was on 1 Mar 2026")).toBeVisible();
});

test("at the first start, the packs show by themselves when a site is read", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const sites = await makeUpSites(page, grooverr);
  sites.forgetAll();
  await page.goto("/discover");
  await logIn(page);
  await expect(page.getByText("Grooverr reads the sites now")).toBeVisible();
  sites.haveRead();
  await expect(pack(page, "Lantern Nights")).toBeVisible({ timeout: 10_000 });
});

test("without a pack, and with a site that is down, the page does not wait for ever", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const sites = await makeUpSites(page, grooverr);
  sites.forgetAll();
  sites.failOn("indexers/stepmania-online");
  await page.clock.install();
  await page.goto("/discover");
  await logIn(page);
  await expect(page.getByText(/^StepManiaOnline does not answer now/)).toBeVisible();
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
  await expect(page.getByRole("link", { name: "Lantern Cup 2026" })).toBeVisible();
  await page.getByRole("link", { name: "In Discover" }).click();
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
  await page.getByRole("link", { name: "Discover" }).click();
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
  await page.getByRole("link", { name: "Library" }).click();
  await expect(page.getByRole("status")).toHaveText("2 packs");
  await expect(page.getByRole("button", { name: "Tide Pack 1 song" })).toBeVisible();
});
