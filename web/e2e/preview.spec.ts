import { expect, type Page } from "@playwright/test";

import { logIn, silentMp3, SLOW_TIDE, test, tone } from "./server.ts";

/** With music, and with an easy chart too. */
const SONG = `${SLOW_TIDE.replace("#OFFSET", "#MUSIC:song.wav;\n#OFFSET")}#NOTES:
dance-single:
:
Easy:
2:
0,0,0,0,0:
1000
0100
0010
0001
;
`;

const openSong = async (page: Page, pack: string, song: string) => {
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: new RegExp(`^${pack}`) }).click();
  await page.getByRole("button", { name: new RegExp(`^${song}`) }).click();
};

test("hear a song and see its arrows, also on another page", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const folder = "packs/Tide Pack/Slow Tide";
  await grooverr.addFiles({ [`${folder}/song.sm`]: Buffer.from(SONG), [`${folder}/song.wav`]: tone() });
  await expect
    .poll(async () => JSON.stringify(await grooverr.call("PackService/ListPacks", {})))
    .toContain("Tide Pack");
  await openSong(page, "Tide Pack", "Slow Tide");
  await page.getByRole("button", { name: "Play this chart" }).click();
  const bar = page.getByRole("region", { name: "Preview" });
  const place = bar.getByRole("slider", { name: "Place in the song" });
  const now = async () => Number(await place.inputValue());
  await expect(bar).toContainText("Slow Tide");
  await expect(bar).toContainText("0:20");
  await expect.poll(now).toBeGreaterThan(0.3);

  // Another level changes the arrows, and the music goes on.
  const arrows = page.getByRole("region", { name: "Arrows" });
  await arrows.getByRole("button", { name: "Hard 6" }).click();
  await expect(arrows.getByRole("button", { name: "Hard 6" })).toHaveAttribute("aria-current", "true");
  expect(await now()).toBeGreaterThan(0.3);
  await place.fill("12");
  await expect.poll(now).toBeGreaterThan(12);
  await arrows.getByLabel("Speed of the arrows").selectOption("C700");
  await bar.getByRole("button", { name: "Arrows" }).click();
  await expect(arrows).toBeHidden();

  // The arrows cover the panel on a phone. They follow to a level that is opened there.
  const panel = page.getByRole("region", { name: "Slow Tide" });
  await panel.getByRole("button", { name: "Hard 6" }).click();
  await expect(panel.getByRole("button", { name: "Pause this chart" })).toBeVisible();
  await panel.getByRole("button", { name: "Easy 2" }).click();

  await page.getByRole("link", { name: "Scores" }).click();
  await expect(page.getByRole("heading", { name: "Scores" })).toBeVisible();
  const before = await now();
  await expect.poll(now).toBeGreaterThan(before);
  await bar.getByRole("button", { name: "Pause" }).click();
  await expect(bar.getByRole("button", { name: "Play", exact: true })).toBeVisible();
  const paused = await now();
  await bar.getByRole("button", { name: "Arrows" }).click();
  await expect(arrows.getByLabel("Speed of the arrows")).toHaveValue("700");
  await expect(arrows.getByRole("button", { name: "Easy 2" })).toHaveAttribute("aria-current", "true");
  // A browser needs a moment to stop the sound.
  expect(await now()).toBeCloseTo(paused, 1);
  await bar.getByRole("button", { name: "Close the preview" }).click();
  await expect(bar).toBeHidden();
  await expect(arrows).toBeHidden();
});

test("the silence that a browser leaves out of an MP3 counts for the arrows", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const folder = "packs/Tide Pack/Slow Tide";
  const song = Buffer.from(SONG.replace("song.wav", "song.mp3"));
  await grooverr.addFiles({ [`${folder}/song.sm`]: song, [`${folder}/song.mp3`]: silentMp3() });
  await expect
    .poll(async () => JSON.stringify(await grooverr.call("PackService/ListPacks", {})))
    .toContain("Tide Pack");
  await openSong(page, "Tide Pack", "Slow Tide");
  await page.getByRole("button", { name: "Play this chart" }).click();
  const bar = page.getByRole("region", { name: "Preview" });
  const place = bar.getByRole("slider", { name: "Place in the song" });
  const now = async () => Number(await place.inputValue());
  await bar.getByRole("button", { name: "Pause" }).click();
  await expect(bar.getByRole("button", { name: "Play", exact: true })).toBeVisible();
  await place.fill("5");
  await expect.poll(now).toBeCloseTo(5, 3);
  // The first sound of the browser is after the silence of the game.
  await place.fill("0");
  await expect.poll(now).toBeCloseTo(2257 / 44100, 3);
});

test("a song without music still shows its arrows, and says why it is quiet", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await openSong(page, "Made-up Pack", "Paper Comet");
  await page.getByRole("button", { name: "Play this chart" }).click();
  const bar = page.getByRole("region", { name: "Preview" });
  await expect(bar.getByRole("status")).toHaveText("This song has no music.");
  const place = bar.getByRole("slider", { name: "Place in the song" });
  await expect.poll(async () => Number(await place.inputValue())).toBeGreaterThan(0.3);
});

test("listen through a pack, with one press for each song", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await openSong(page, "Made-up Pack", "Neon Harbor");
  const bar = page.getByRole("region", { name: "Preview" });
  const songs = page.getByRole("table", { name: "Songs of Made-up Pack" });
  const isOpen = (level: string) =>
    expect(songs.getByRole("button", { name: level })).toHaveAttribute("aria-current", "true");
  // Nothing plays until somebody asks for it. A press on a song keeps the difficulty.
  await page.getByRole("region", { name: "Neon Harbor" }).getByRole("button", { name: "Hard 9" }).click();
  await isOpen("Hard 9");
  await songs.getByRole("button", { name: /^Paper Comet/ }).click();
  await isOpen("Hard 10");
  await expect(bar).toBeHidden();

  await page.getByRole("button", { name: "Play this chart" }).click();
  await bar.getByRole("button", { name: "Arrows" }).click();
  await songs.getByRole("button", { name: /^Glass Runner/ }).click();
  await expect(bar).toContainText("Glass Runner");
  await isOpen("Hard 12");
  // Two at once, faster than a song can load.
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await expect(bar).toContainText("Paper Comet");
  await expect(bar.getByRole("button", { name: "Pause" })).toBeVisible();

  // After a pause, a person looks around in silence.
  await bar.getByRole("button", { name: "Pause" }).click();
  await songs.getByRole("button", { name: /^Neon Harbor/ }).click();
  await isOpen("Hard 9");
  await expect(bar).toContainText("Paper Comet");
});

test("AC-7: go through a pack from the bar, and the page follows", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await openSong(page, "Made-up Pack", "Neon Harbor");
  await page.getByRole("region", { name: "Neon Harbor" }).getByRole("button", { name: "Hard 9" }).click();
  await page.getByRole("button", { name: "Play this chart" }).click();
  const bar = page.getByRole("region", { name: "Preview" });
  await bar.getByRole("button", { name: "Arrows" }).click();
  const songs = page.getByRole("table", { name: "Songs of Made-up Pack" });
  const next = bar.getByRole("button", { name: "Next song" });
  const previous = bar.getByRole("button", { name: "Previous song" });
  const isAt = async (title: string, level: string) => {
    await expect(bar).toContainText(title);
    await expect(page.getByRole("region", { name: title })).toBeVisible();
    await expect(songs.getByRole("button", { name: level })).toHaveAttribute("aria-current", "true");
  };
  await previous.click();
  await isAt("Glass Runner", "Hard 12");
  await expect(bar.getByRole("button", { name: "No previous song" })).toBeDisabled();
  await next.click();
  await isAt("Neon Harbor", "Hard 9");
  await next.click();
  await isAt("Paper Comet", "Hard 10");
  await expect(bar.getByRole("button", { name: "No next song" })).toBeDisabled();

  // The list stays when its page is gone.
  await page.getByRole("link", { name: "Scores" }).click();
  await expect(page.getByRole("heading", { name: "Scores" })).toBeVisible();
  await previous.click();
  await expect(bar).toContainText("Neon Harbor");
  await expect(bar.getByRole("button", { name: "Pause" })).toBeVisible();
});

test("AC-7: go through the songs and the charts that a search finds", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library?q=made-up&show=songs");
  await logIn(page);
  const bar = page.getByRole("region", { name: "Preview" });
  const songs = page
    .getByRole("table", { name: "Songs" })
    .getByRole("row")
    .filter({ has: page.getByRole("cell") });
  await songs.first().getByRole("button").first().click();
  await page.getByRole("button", { name: "Play this chart" }).click();
  await bar.getByRole("button", { name: "Arrows" }).click();
  await bar.getByRole("button", { name: "Next song" }).click();
  await expect(bar).toContainText("Neon Harbor");
  await expect(page.getByRole("region", { name: "Neon Harbor" })).toBeVisible();
  await bar.getByRole("button", { name: "Close the preview" }).click();

  // Sorted by level, Glass Runner comes before Paper Comet, and then the hard charts come.
  await page.goto("/library?q=made-up&show=charts&sort=level");
  await page.getByText("Neon Harbor").first().click();
  await page.getByRole("button", { name: "Play this chart" }).click();
  await bar.getByRole("button", { name: "Arrows" }).click();
  for (const title of ["Glass Runner", "Paper Comet", "Neon Harbor"]) {
    await bar.getByRole("button", { name: "Next song" }).click();
    await expect(bar).toContainText(title);
  }
});

test("AC-7: go through a playlist, past a song that is not there, and with one that is twice in it", async ({
  page,
  grooverr,
}) => {
  await grooverr.setUp();
  const { results: songs } = await grooverr.call("SongService/ListSongs", {
    parent: "packs/-",
    orderBy: "display_name",
  });
  if (!Array.isArray(songs)) throw new Error("no songs");
  const [glassRunner, neonHarbor, paperComet] = songs.map(({ path: song }) => ({ song }));
  const entries = [neonHarbor, { unresolvedSong: "Gone Pack/Gone Song" }, paperComet, neonHarbor];
  const sections = [{ entries }, { displayName: "Last", entries: [glassRunner] }];
  const { path } = await grooverr.call("PlaylistService/CreatePlaylist", {
    playlist: { displayName: "Party", sections },
  });
  await page.goto(`/picks/${String(path)}`);
  await logIn(page);
  await page
    .getByRole("button", { name: /^Neon Harbor/ })
    .first()
    .click();
  await page.getByRole("button", { name: "Play this chart" }).click();
  const bar = page.getByRole("region", { name: "Preview" });
  await bar.getByRole("button", { name: "Arrows" }).click();
  for (const title of ["Paper Comet", "Neon Harbor", "Glass Runner"]) {
    await bar.getByRole("button", { name: "Next song" }).click();
    await expect(bar).toContainText(title);
    await expect(page.getByRole("region", { name: title })).toBeVisible();
  }
  await expect(bar.getByRole("button", { name: "No next song" })).toBeDisabled();
});

test("a pause holds while the song comes, and a song that did not come can be asked for again", async ({
  page,
  grooverr,
}) => {
  await grooverr.setUp();
  const held = Promise.withResolvers<void>();
  await page.route("**/grooverr.v1.SongService/GetSongPreview*", async (route) => {
    await held.promise;
    await route.continue();
  });
  await openSong(page, "Made-up Pack", "Paper Comet");
  await page.getByRole("button", { name: "Play this chart" }).click();
  const bar = page.getByRole("region", { name: "Preview" });
  await bar.getByRole("button", { name: "Pause" }).click();
  held.resolve();
  const place = bar.getByRole("slider", { name: "Place in the song" });
  await expect(place).toBeVisible();
  await expect(bar.getByRole("button", { name: "Play", exact: true })).toBeVisible();
  await expect(place).toHaveAttribute("aria-valuetext", /^0:00 of /);
  await bar.getByRole("button", { name: "Close the preview" }).click();

  await page.unroute("**/grooverr.v1.SongService/GetSongPreview*");
  let fails = true;
  await page.route("**/grooverr.v1.SongService/GetSongPreview*", (route) =>
    fails ? route.fulfill({ status: 503, json: { code: "unavailable", message: "no" } }) : route.continue(),
  );
  await page
    .getByRole("table")
    .getByRole("button", { name: /^Glass Runner/ })
    .click();
  await page.getByRole("button", { name: "Play this chart" }).click();
  const play = bar.getByRole("button", { name: "Play", exact: true });
  await expect(play).toBeVisible({ timeout: 15_000 });
  fails = false;
  await play.click();
  await expect.poll(async () => Number(await place.inputValue())).toBeGreaterThan(0.3);
});
