import { expect, type Page } from "@playwright/test";

import { type Grooverr, logIn, PASSWORD, test } from "./server.ts";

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

/** The levels with a heart, such as `Glass Runner 12`. */
async function hearted({ call }: Grooverr): Promise<string[]> {
  const { results } = await call("ChartService/ListCharts", { filter: 'favorited_by("players/me")' });
  if (!Array.isArray(results)) return [];
  return results.map(({ displayName, steps: [{ level }] }) => `${displayName} ${level}`).toSorted();
}

test("players AC-26: songs get hearts at the levels that a person chooses", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library?show=songs");
  await logIn(page);
  await page.getByRole("button", { name: "Select", exact: true }).click();
  await box(page, "Glass Runner").check();
  await box(page, "Paper Comet").check();
  const heart = bar(page).getByRole("button", { name: "Heart" });
  await heart.click();
  const dialog = page.getByRole("dialog", { name: "Hearts for 2 songs" });
  await expect(dialog.getByRole("button", { name: "Hard" })).toHaveAttribute("aria-pressed", "true");
  await dialog.getByLabel("Level of Paper Comet").selectOption("5 Easy");
  await expect(dialog.getByRole("button", { name: "Hard" })).toHaveAttribute("aria-pressed", "false");
  await dialog.getByRole("button", { name: "Give 2 hearts" }).click();
  await expect(heart).toHaveAttribute("aria-pressed", "true");
  await expect.poll(() => hearted(grooverr)).toEqual(["Glass Runner 12", "Paper Comet 5"]);

  // All have one, so a press takes them back.
  await heart.click();
  await expect(heart).toHaveAttribute("aria-pressed", "false");
  await expect.poll(() => hearted(grooverr)).toEqual([]);

  await heart.click();
  await dialog.getByRole("button", { name: "All levels" }).click();
  await dialog.getByRole("button", { name: "Give 4 hearts" }).click();
  await expect
    .poll(() => hearted(grooverr))
    .toEqual(["Glass Runner 12", "Glass Runner 4", "Paper Comet 10", "Paper Comet 5"]);
});

test("players AC-26: charts get hearts without a question", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library?show=charts&min=10");
  await logIn(page);
  await page.getByRole("button", { name: "Select", exact: true }).click();
  await page.getByRole("checkbox", { name: "Select all" }).check();
  await bar(page).getByRole("button", { name: "Heart" }).click();
  await expect.poll(() => hearted(grooverr)).toEqual(["Glass Runner 12", "Paper Comet 10"]);
  await expect(page.getByRole("button", { name: "Heart on Glass Runner" })).toHaveAttribute("aria-pressed", "true");
});

/** The songs of a course with their difficulties, in its order. */
async function inCourse({ call }: Grooverr, name: string): Promise<string[]> {
  const { results } = await call("CourseService/ListCourses", {});
  if (!Array.isArray(results)) return [];
  const course = results.find(({ displayName }) => displayName === name);
  return (course?.entries ?? []).map(
    (entry: { displayName: string; difficulty: string }) => `${entry.displayName} ${entry.difficulty}`,
  );
}

test("players AC-27: songs go in a course at the levels that a person chooses", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library?show=songs");
  await logIn(page);
  await page.getByRole("button", { name: "Select", exact: true }).click();
  await box(page, "Glass Runner").check();
  await box(page, "Paper Comet").check();
  await bar(page).getByRole("button", { name: "Course" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "New course" }).click();
  await dialog.getByLabel("Name of the new course").fill("Friday Night");
  await dialog.getByRole("button", { name: "Choose the levels" }).click();
  await expect(dialog).toHaveAccessibleName("Levels in Friday Night");
  await expect(dialog.getByRole("button", { name: "All levels" })).toHaveCount(0);
  await dialog.getByRole("button", { name: "Easy" }).click();
  await dialog.getByLabel("Level of Paper Comet").selectOption("10 Hard");
  await dialog.getByRole("button", { name: "Add 2 songs" }).click();
  const friday = dialog.getByRole("button", { name: /^Friday Night/ });
  await expect(friday).toHaveText(/2 songs$/);
  await expect(friday).toBeDisabled();
  expect(await inCourse(grooverr, "Friday Night")).toEqual(["Glass Runner EASY", "Paper Comet HARD"]);

  // The same name again is corrected where it was written.
  await dialog.getByRole("button", { name: "New course" }).click();
  await dialog.getByLabel("Name of the new course").fill("Friday Night");
  await dialog.getByRole("button", { name: "Choose the levels" }).click();
  await dialog.getByRole("button", { name: "Add 2 songs" }).click();
  await expect(dialog.getByText("There is a course with this name already")).toBeVisible();
  await expect(dialog.getByLabel("Name of the new course")).toHaveValue("Friday Night");
});

test("players AC-27: charts go in a course without a question, each once", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const { results } = await grooverr.call("SongService/ListSongs", {
    parent: "packs/-",
    filter: 'display_name == "Paper Comet"',
  });
  const song = Array.isArray(results) ? results[0].path : "";
  await grooverr.call("CourseService/CreateCourse", {
    course: { displayName: "Warm-up", entries: [{ song, difficulty: "HARD" }] },
  });
  await page.goto("/library?show=charts&min=10");
  await logIn(page);
  await page.getByRole("button", { name: "Select", exact: true }).click();
  await page.getByRole("checkbox", { name: "Select all" }).check();
  await bar(page).getByRole("button", { name: "Course" }).click();
  const warmUp = page.getByRole("dialog").getByRole("button", { name: /^Warm-up/ });
  await warmUp.click();
  await expect(warmUp).toHaveText(/2 songs$/);
  expect(await inCourse(grooverr, "Warm-up")).toEqual(["Paper Comet HARD", "Glass Runner HARD"]);
});

test("a Member cannot put songs in a course", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await grooverr.call("UserService/CreateUser", { id: "bob", user: { password: PASSWORD } });
  await page.goto("/library?show=songs");
  await logIn(page, "bob");
  await page.getByRole("button", { name: "Select", exact: true }).click();
  await expect(bar(page).getByRole("button", { name: "Playlist" })).toBeVisible();
  await expect(bar(page).getByRole("button", { name: "Course" })).toHaveCount(0);
  // Without a player, nobody knows whose heart it would be.
  await expect(bar(page).getByRole("button", { name: "Heart" })).toHaveCount(0);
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
    // All is on one line, also on a phone.
    const ends = await Promise.all(
      [bar(page).getByRole("status"), bar(page).getByRole("button", { name: "Stop selecting" })].map((part) =>
        part.boundingBox(),
      ),
    );
    expect(ends[0]?.y).toBeLessThan((ends[1]?.y ?? 0) + (ends[1]?.height ?? 0));
    expect((ends[0]?.y ?? 0) + (ends[0]?.height ?? 0)).toBeGreaterThan(ends[1]?.y ?? Infinity);
    // Another search starts again.
    await page.getByRole("searchbox", { name: "Search the library" }).fill("Song 10");
    await expect(page.getByRole("table", { name: "Songs" }).getByRole("checkbox")).toHaveCount(0);
  });
});
