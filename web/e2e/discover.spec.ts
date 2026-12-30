import { expect } from "@playwright/test";

import { logIn, SLOW_TIDE, test } from "./server.ts";
import { useMadeUpSites, zipOf } from "./sites.ts";

test("see what is popular and new, look into a pack, and get it from another site", async ({
  page,
  grooverr,
  isMobile,
}) => {
  await grooverr.setUp();
  const sites = await useMadeUpSites(page, grooverr);
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("link", { name: "Discover" }).click();
  const popular = page.getByRole("region", { name: "Popular", exact: true });
  const fresh = page.getByRole("region", { name: "New" });
  await expect(fresh.getByRole("button", { name: /^Copper Garden/ })).toContainText("12 songs · 45 MB");

  await expect(popular.getByRole("heading")).toContainText("on ArrowCloud");
  await expect(fresh.getByRole("heading")).toHaveText("New added to StepManiaOnline");
  // Popularity is the default, with the numbers of the week.
  await expect(popular.getByRole("button", { name: "Popularity", exact: true })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  const garden = popular.getByRole("button", { name: /^Copper Garden/ });
  await expect(garden).toBeVisible();
  const facts = garden.getByText("12 songs · 905 plays and 129 players this week", { exact: true });
  const shortFacts = garden.getByText("905 plays this week", { exact: true });
  const weeklyLine = popular.getByRole("img", { name: /^Players each week, oldest first: 9, 12.*129$/ });
  const scoreBar = popular.getByRole("img", { name: "Score 6,433.24" });
  if (isMobile) {
    await expect(weeklyLine).toBeHidden();
    await expect(scoreBar).toBeHidden();
    await expect(popular.getByText("Players, 12 weeks")).toBeHidden();
    await expect(facts).toBeHidden();
    await expect(shortFacts).toBeVisible();
    // Nothing is cut off.
    expect(await shortFacts.evaluate((text) => text.scrollWidth <= text.clientWidth)).toBe(true);
  } else {
    await expect(popular.getByText("Players, 12 weeks")).toBeVisible();
    await expect(facts).toBeVisible();
    await expect(shortFacts).toBeHidden();
    await expect(weeklyLine).toBeVisible();
    await expect(scoreBar).toBeVisible();
  }
  await expect(popular.getByRole("button", { name: /^Lantern Nights/ })).toBeHidden();
  await popular.getByRole("button", { name: "This week", exact: true }).click();
  await expect(popular.getByRole("button", { name: "Lantern Nights SMO" })).toBeVisible();

  await fresh.getByRole("button", { name: /^Lantern Nights/ }).click();
  await expect(popular.getByRole("button", { name: /^Silver Kite/ })).toBeHidden();
  await fresh.getByRole("button", { name: /^Silver Kite/ }).click();
  const song = page.getByRole("region", { name: "Silver Kite" });
  await expect(song).toContainText("1:35");
  await expect(song.getByRole("list", { name: "Levels" })).toContainText("Hard 9");
  await song.getByRole("button", { name: "Close the song" }).click();
  await expect(song).toBeHidden();

  await popular.getByRole("button", { name: "Choose the site for Lantern Nights" }).click();
  await page.getByRole("menuitem", { name: "Get from Zenius-I-vanisher" }).click();
  await expect.poll(sites.wanted).toBe("indexers/zenius-i-vanisher/releases/pack-7");
  // The button is the progress, in each list that has the pack.
  await expect(popular.getByText("40 %")).toBeVisible();
  await expect(fresh.getByRole("progressbar", { name: "Lantern Nights" }).first()).toBeAttached();
  await expect(popular.getByRole("button", { name: "Try Lantern Nights again" })).toBeVisible();
  await page.getByRole("button", { name: "Downloads, 1 failed" }).click();
  await expect(page.getByRole("dialog").getByText("The site does not answer.")).toBeVisible();
});

test("see popular songs, switch official and user, and get one song", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const sites = await useMadeUpSites(page, grooverr);
  await page.goto("/discover");
  await logIn(page);
  const popular = page.getByRole("region", { name: "Popular", exact: true });
  const songs = page.getByRole("region", { name: "Popular songs" });
  await expect(songs.getByRole("heading")).toContainText("on Zenius-I-vanisher");
  const official = songs.getByRole("button", { name: /^Sunset Arcade/ });
  await expect(official).toContainText("Mira Vale · Lantern Nights · 48,920 downloads");
  await expect(songs.getByRole("button", { name: /^Quiet Harbor/ })).toBeHidden();
  await popular.getByRole("button", { name: "Popularity", exact: true }).click();
  await songs.getByRole("button", { name: "User songs" }).click();
  const user = songs.getByRole("button", { name: /^Quiet Harbor/ });
  await expect(user).toBeVisible();
  await expect(official).toBeHidden();
  await expect(user).toContainText("Oda North · Copper Garden · 26,543 downloads");
  // A choice in one list keeps the choice in the other.
  await expect(popular.getByRole("button", { name: "Popularity", exact: true })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect(popular.getByRole("button", { name: /^Copper Garden/ })).toBeVisible();
  await popular.getByRole("button", { name: "This week", exact: true }).click();
  await expect(songs.getByRole("button", { name: "User songs" })).toHaveAttribute("aria-pressed", "true");
  await user.click();
  await expect(page.getByRole("region", { name: "Quiet Harbor" })).toContainText("Oda North");
  await page.getByRole("button", { name: "All sites" }).click();
  await page.getByRole("menuitemradio", { name: "Zenius-I-vanisher" }).click();
  await expect(songs.getByRole("button", { name: "User songs" })).toHaveAttribute("aria-pressed", "true");
  await expect(user).toBeVisible();
  await expect(popular).toBeHidden();
  await songs.getByRole("button", { name: "Get Quiet Harbor" }).click();
  await expect.poll(sites.wanted).toBe("indexers/zenius-i-vanisher/releases/song-7");
});

test("a search asks all sites, and says which one does not answer", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await useMadeUpSites(page, grooverr);
  await page.goto("/discover");
  await logIn(page);
  const field = page.getByLabel("Search all sites");
  await field.fill("lantern");
  await expect(page.getByText("Zenius-I-vanisher does not answer now")).toBeVisible();
  await expect(page.getByRole("region", { name: "Packs" })).toContainText("Lantern Nights");
  await page.getByRole("tab", { name: "Songs 1" }).click();
  await expect(page.getByRole("button", { name: /^Slow Lantern/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Lantern Nights/ })).toBeHidden();
  await field.fill("nobody made this");
  await expect(page.getByText("Nothing found")).toBeVisible();
  await field.fill("https://example.com/pack.zip");
  await expect(page.getByText("Get what is at this link")).toBeVisible();
  await page.getByRole("button", { name: "Close" }).click();
  await expect(field).toHaveValue("");
  await expect(page.getByRole("region", { name: "New" })).toBeVisible();
});

test("hear a song before it is downloaded, and the next one with one press", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const sites = await useMadeUpSites(page, grooverr);
  await page.goto("/discover?q=silver");
  await logIn(page);
  await page.getByRole("button", { name: /^Silver Kite/ }).click();
  await expect(page.getByRole("region", { name: "Silver Kite" })).toContainText("1:35");
  // A site can count it as a download, so nothing asks for it before a person does.
  expect(sites.previewed()).toEqual([]);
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
  expect(sites.previewed()).toHaveLength(2);
});

test("a song that its site cannot give says why", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await useMadeUpSites(page, grooverr);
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

test("ask the sites again, and see an old answer if one is down", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const sites = await useMadeUpSites(page, grooverr);
  await page.goto("/discover");
  await logIn(page);
  const fresh = page.getByRole("region", { name: "New" });
  await expect(fresh.getByRole("button", { name: /^Copper Garden/ })).toBeVisible();
  sites.addPack("Amber Quay");
  sites.failOn("indexers/stepmania-online");
  await page.getByRole("button", { name: "Look again" }).click();
  await expect(fresh.getByRole("button", { name: /^Amber Quay/ })).toBeVisible();
  expect(sites.refreshed()).toContain("indexers/stepmania-online");
  await expect(
    fresh.getByText(/StepManiaOnline does not answer now, so you see what was there on 1 Mar 2026/),
  ).toBeVisible();
});

test("look at one site only", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await useMadeUpSites(page, grooverr);
  await page.goto("/discover");
  await logIn(page);
  await expect(page.getByRole("region", { name: "Popular", exact: true })).toBeVisible();
  const asked = page.waitForRequest(
    (request) =>
      request.url().endsWith("ReleaseService/ListReleases") &&
      request.postDataJSON().parent === "indexers/zenius-i-vanisher",
  );
  await page.getByRole("button", { name: "All sites" }).click();
  await page.getByRole("menuitemradio", { name: "Zenius-I-vanisher" }).click();
  await asked;
  // ArrowCloud is not the chosen site.
  await expect(page.getByRole("region", { name: "Popular", exact: true })).toBeHidden();
  await expect(page.getByRole("region", { name: "New" })).toBeVisible();
  await page.getByRole("button", { name: "Zenius-I-vanisher" }).click();
  await page.getByRole("menuitemradio", { name: "All sites" }).click();
  await expect(page.getByRole("region", { name: "Popular", exact: true })).toBeVisible();
});

test("put a new pack on a playlist at once", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await useMadeUpSites(page, grooverr);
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
  await useMadeUpSites(page, grooverr);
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
