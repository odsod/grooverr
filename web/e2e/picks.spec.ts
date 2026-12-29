import { expect } from "@playwright/test";

import { type Grooverr, logIn, test } from "./server.ts";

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
  await expect(page.getByText("No hearts yet")).toBeVisible();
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
