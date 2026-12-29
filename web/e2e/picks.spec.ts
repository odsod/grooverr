import { expect } from "@playwright/test";

import { type Grooverr, logIn, test } from "./server.ts";

/** The browser refuses what `Content-Security-Policy` does not allow, and says it only in its console. */
test.beforeEach(({ page }) => {
  page.on("console", (message) => expect(message.text()).not.toContain("Content Security Policy"));
});

/** A heart and a playlist of Alice, a playlist for everybody, and another player with a playlist. */
async function addPicks({ call }: Grooverr) {
  const { results: songs } = await call("SongService/ListSongs", { parent: "packs/-" });
  const { results: charts } = await call("ChartService/ListCharts", { filter: 'display_name == "Neon Harbor"' });
  const song = (name: string) => find(songs, name).path;
  await call("FavoriteService/CreateFavorite", {
    parent: "players/me",
    favorite: { chart: find(charts, "Neon Harbor").path },
  });
  const sections = [
    { entries: [{ song: song("Paper Comet") }] },
    { displayName: "Calm end", entries: [{ song: song("Glass Runner") }, { unresolvedSong: "Gone Pack/Gone Song" }] },
  ];
  await call("PlaylistService/CreatePlaylist", {
    playlist: { displayName: "Warm-up", player: "players/me", sections },
  });
  await call("PlaylistService/CreatePlaylist", { playlist: { displayName: "Party" } });
  const other = await call("PlayerService/CreatePlayer", { player: { displayName: "Bob" } });
  await call("PlaylistService/CreatePlaylist", { playlist: { displayName: "Bob's list", player: other.path } });
}

function find(results: unknown, name: string): { path: string } {
  if (!Array.isArray(results)) throw new Error("no results");
  return results.find(({ displayName }) => displayName === name);
}

test("hearts show, and leave the list when they are taken back", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPicks(grooverr);
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("link", { name: "Picks" }).click();
  await page.getByRole("link", { name: "Hearts 1 chart" }).click();
  const songs = page.getByRole("list", { name: "Songs" }).getByRole("listitem");
  await expect(songs).toHaveCount(1);
  await songs.getByRole("button", { name: "Neon Harbor" }).click();
  await page.getByRole("button", { name: "Heart on this chart" }).click();
  await expect(page.getByText("No hearts in singles yet")).toBeVisible();
  // The chart stays open, so one press takes it back.
  await page.getByRole("button", { name: "Heart on this chart" }).click();
  await expect(songs).toHaveCount(1);
});

test("a playlist shows its songs below its headings, also one that is gone", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPicks(grooverr);
  await page.goto("/picks");
  await logIn(page);
  await expect(page.getByRole("region", { name: "Playlists for everybody" })).toContainText("Party");
  await page.getByRole("link", { name: "Warm-up" }).click();
  const end = page.getByRole("region", { name: "Calm end" });
  await expect(end.getByRole("listitem")).toHaveText([/Glass Runner/, /Gone Song \(not in the library\)/]);
  await page.getByRole("button", { name: "Paper Comet" }).click();
  await expect(page.getByRole("region", { name: "Paper Comet" })).toBeVisible();
  await page.getByRole("heading", { level: 1 }).getByRole("link", { name: "Picks" }).click();
  await expect(page.getByRole("link", { name: "Party" })).toBeVisible();
});

test("the picks of another player are one press away, and so is the way back", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPicks(grooverr);
  await page.goto("/picks");
  await logIn(page);
  await expect(page.getByRole("link", { name: "Warm-up" })).toBeVisible();
  await page.getByRole("main").getByRole("button", { name: "Alice" }).click();
  await page.getByRole("menuitemradio", { name: "Bob" }).click();
  await expect(page.getByRole("link", { name: "Bob's list" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Warm-up" })).toBeHidden();
  await expect(page.getByRole("link", { name: "Party" })).toBeVisible();
  await page.getByRole("main").getByRole("button", { name: "Bob" }).click();
  await page.getByRole("menuitemradio", { name: "Alice" }).click();
  await expect(page.getByRole("link", { name: "Warm-up" })).toBeVisible();
  await expect(page).toHaveURL(/\/picks$/);
});

test("the plus shows which playlists have a song, and one press changes it", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPicks(grooverr);
  await page.goto("/library?show=songs&q=comet");
  await logIn(page);
  await page.getByRole("list", { name: "Songs" }).getByRole("button", { name: "Paper Comet" }).click();
  await page.getByRole("button", { name: "Add to a playlist or a course" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("button", { name: "Warm-up" })).toHaveAttribute("aria-pressed", "true");
  const party = dialog.getByRole("button", { name: "Party" });
  await expect(party).toHaveAttribute("aria-pressed", "false");
  await party.click();
  await expect(party).toHaveText(/1 song$/);
  await party.click();
  await expect(party).toHaveText(/0 songs$/);
  await expect(party).toHaveAttribute("aria-pressed", "false");

  await dialog.getByRole("button", { name: "New playlist" }).click();
  await dialog.getByLabel("Name of the new playlist").fill("Sprint");
  await dialog.getByRole("button", { name: "Make the playlist" }).click();
  await expect(dialog.getByRole("button", { name: "Sprint 1 song" })).toHaveAttribute("aria-pressed", "true");
  // Escape closes only the dialog.
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(page.getByRole("region", { name: "Paper Comet" })).toBeVisible();
});

test("a new playlist for everybody starts empty, and a name that is taken says so", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPicks(grooverr);
  await page.goto("/picks");
  await logIn(page);
  await page.getByRole("button", { name: "New" }).click();
  await page.getByRole("menuitem", { name: "Playlist", exact: true }).click();
  await page.getByLabel("Name of the new playlist").fill("Party");
  await page.getByRole("checkbox", { name: "For everybody" }).check();
  await page.getByRole("button", { name: "Make the playlist" }).click();
  await expect(page.getByText("There is a playlist with this name already")).toBeVisible();
  await page.getByLabel("Name of the new playlist").fill("Slow night");
  await page.getByRole("button", { name: "Make the playlist" }).click();
  await expect(page.getByRole("heading", { name: "Slow night" })).toBeVisible();
  await expect(page.getByText("No songs yet")).toBeVisible();
});

test("change the order, the songs and the headings of a playlist, and take it back", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPicks(grooverr);
  await page.goto("/picks");
  await logIn(page);
  await page.getByRole("link", { name: "Warm-up" }).click();
  await page.getByRole("button", { name: "Edit" }).click();
  const saved = async () => {
    const { results } = await grooverr.call("PlaylistService/ListPlaylists", {
      view: "FULL",
      filter: 'display_name == "Warm-up"',
    });
    return JSON.stringify(results);
  };

  // Up by one line: the song goes above the heading.
  await page.getByRole("button", { name: "Move Glass Runner", exact: true }).hover();
  await page.mouse.down();
  const heading = await page.getByRole("button", { name: "Move Calm end", exact: true }).boundingBox();
  if (!heading) throw new Error("the heading does not show");
  await page.mouse.move(heading.x + 10, heading.y + 10, { steps: 5 });
  await expect(page.getByText("Now at line 2 of 4")).toBeAttached();
  await page.mouse.up();
  await expect(page.getByText("Moved Glass Runner")).toBeVisible();
  await expect.poll(saved).toMatch(/Glass Runner.*Calm end/);

  await page.getByLabel("Heading Calm end").fill("Slow end");
  await page.keyboard.press("Enter");
  await expect.poll(saved).toContain("Slow end");
  // The line whose song is gone can go too, and come back as it was.
  await page.getByRole("button", { name: "Remove Gone Pack/Gone Song" }).click();
  await expect.poll(saved).not.toContain("Gone Song");
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(saved).toContain("Gone Pack/Gone Song");
  await page.getByRole("button", { name: "Done" }).click();
  await expect(page.getByRole("region", { name: "Slow end" }).getByRole("listitem")).toHaveCount(1);
});

test("rename a playlist, and delete it after a question", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPicks(grooverr);
  await page.goto("/picks");
  await logIn(page);
  await page.getByRole("link", { name: "Warm-up" }).click();
  await page.getByRole("button", { name: "More" }).click();
  await page.getByRole("menuitem", { name: "Rename" }).click();
  await page.getByRole("textbox", { name: "Name" }).fill("Cool-down");
  await page.getByRole("dialog").getByRole("button", { name: "Rename" }).click();
  await expect(page.getByRole("heading", { name: "Cool-down" })).toBeVisible();
  await expect(page.getByRole("dialog")).toBeHidden();
  await page.getByRole("button", { name: "More" }).click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  await page.getByRole("button", { name: "Delete the playlist" }).click();
  await expect(page.getByRole("heading", { name: "Picks" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Party" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Cool-down" })).toBeHidden();
});

test("make a course from a playlist, add a level to it, and delete it", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPicks(grooverr);
  await page.goto("/picks");
  await logIn(page);
  await page.getByRole("button", { name: "New" }).click();
  await page.getByRole("menuitem", { name: "Course" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Name of the new course").fill("Friday");
  await expect(dialog.getByText("The playlist has no songs with this level.")).toBeVisible();
  // Paper Comet has level 10, and is the only one on the list that does.
  await dialog.getByLabel("Level").fill("10");
  await expect(dialog.getByText("1 song, at random.")).toBeVisible();
  await dialog.getByRole("button", { name: "Make the course" }).click();
  await expect(page.getByRole("heading", { name: "Friday" })).toBeVisible();
  const songs = page.getByRole("list", { name: "Songs" }).getByRole("listitem");
  await expect(songs).toHaveText([/Paper Comet.*Hard 10/]);

  await page.goto("/picks/hearts");
  await page.getByRole("button", { name: "Neon Harbor" }).click();
  await page.getByRole("button", { name: "Add to a playlist or a course" }).click();
  const friday = dialog.getByRole("region", { name: "Courses" }).getByRole("button", { name: "Friday" });
  await friday.click();
  await expect(friday).toHaveAttribute("aria-pressed", "true");
  await expect(friday).toContainText("2 songs");
  await page.keyboard.press("Escape");

  await page.getByRole("link", { name: "Picks" }).first().click();
  await page.getByRole("link", { name: "Friday 2 songs" }).click();
  await expect(songs).toHaveText([/Paper Comet/, /Neon Harbor/]);
  await page.getByRole("button", { name: "Delete the course" }).click();
  await dialog.getByRole("button", { name: "Delete" }).click();
  await expect(page.getByRole("link", { name: "Warm-up" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Friday" })).toBeHidden();
});
