import { expect } from "@playwright/test";

import { type Grooverr, logIn, PASSWORD, test } from "./server.ts";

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
  const songs = page
    .getByRole("table", { name: "Songs" })
    .getByRole("row")
    .filter({ has: page.getByRole("cell") });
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
  const end = page.getByRole("rowgroup", { name: "Calm end" });
  await expect(end.getByRole("row")).toHaveText(["Calm end", /Glass Runner/, /Gone Song \(not in the library\)/]);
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
  await page.getByRole("table", { name: "Songs" }).getByRole("button", { name: "Paper Comet" }).click();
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

  // Again if the text did not get in: for 50 ms after a drop, the library of the list clears each selection. A person is slower.
  const calmEnd = page.getByLabel("Heading Calm end");
  await expect(async () => {
    await calmEnd.fill("Slow end");
    await expect(calmEnd).toHaveValue("Slow end", { timeout: 100 });
  }).toPass();
  await page.keyboard.press("Enter");
  await expect.poll(saved).toContain("Slow end");
  // The line whose song is gone can go too, and come back as it was.
  await page.getByRole("button", { name: "Remove Gone Pack/Gone Song" }).click();
  await expect.poll(saved).not.toContain("Gone Song");
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(saved).toContain("Gone Pack/Gone Song");
  await page.getByRole("button", { name: "Done" }).click();
  await expect(page.getByRole("rowgroup", { name: "Slow end" }).getByRole("row")).toHaveText(["Slow end", /Gone Song/]);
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
  const songs = page
    .getByRole("table", { name: "Songs" })
    .getByRole("row")
    .filter({ has: page.getByRole("cell") });
  await expect(songs).toHaveText([/Hard 10.*Paper Comet/]);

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
  await page.getByRole("button", { name: "More" }).click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  await dialog.getByRole("button", { name: "Delete the course" }).click();
  await expect(page.getByRole("link", { name: "Warm-up" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Friday" })).toBeHidden();
});

test("a change of a course does not wait for a slow read, and all of them are kept", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const { results: songs } = await grooverr.call("SongService/ListSongs", { parent: "packs/-" });
  const entries = ["Paper Comet", "Neon Harbor"].map((name) => ({ song: find(songs, name).path, difficulty: "HARD" }));
  const { path } = await grooverr.call("CourseService/CreateCourse", { course: { displayName: "Friday", entries } });
  const saved = async () => JSON.stringify(await grooverr.call("CourseService/GetCourse", { path }));
  await page.goto(`/picks/${String(path)}`);
  await logIn(page);
  await page.getByRole("button", { name: "Edit" }).click();
  await expect(page.getByLabel("Level of Neon Harbor")).toBeVisible();

  // From here, the page gets no charts.
  const charts = "**/grooverr.v1.ChartService/ListCharts";
  await page.route(charts, () => {});
  await page.getByRole("button", { name: "Add a surprise" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Add" }).click();
  await expect.poll(saved).toContain("minLevel");
  await page.getByRole("button", { name: "Remove Any song" }).click();
  await expect.poll(saved).not.toContain("minLevel");
  await page.getByRole("button", { name: "Remove Paper Comet" }).click();
  await expect.poll(saved).not.toContain("Paper Comet");

  // A new name while a change of the songs is on its way.
  await page.route("**/grooverr.v1.CourseService/UpdateCourse", async (route) => {
    await new Promise((done) => setTimeout(done, 500));
    await route.continue();
  });
  await page.getByRole("button", { name: "Undo" }).click();
  await page.getByRole("button", { name: "More" }).click();
  await page.getByRole("menuitem", { name: "Name and lives" }).click();
  await page.getByLabel("Name", { exact: true }).fill("Saturday");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("dialog")).toBeHidden();
  await expect.poll(saved).toMatch(/Saturday.*Paper Comet/);
  await page.unroute(charts);
});

test("change the order, the levels, the songs and the lives of a course", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPicks(grooverr);
  const { results: songs } = await grooverr.call("SongService/ListSongs", { parent: "packs/-" });
  const entries = ["Paper Comet", "Neon Harbor"].map((name) => ({ song: find(songs, name).path, difficulty: "HARD" }));
  const { path } = await grooverr.call("CourseService/CreateCourse", { course: { displayName: "Friday", entries } });
  const saved = async () => JSON.stringify(await grooverr.call("CourseService/GetCourse", { path }));

  await page.goto("/picks");
  await logIn(page);
  await page.getByRole("link", { name: "Friday 2 songs" }).click();
  await page.getByRole("button", { name: "Edit" }).click();
  await page.getByRole("button", { name: "Move Neon Harbor", exact: true }).focus();
  await page.keyboard.press("Space");
  await expect(page.getByText("Now at line 2 of 2")).toBeAttached();
  // The list measures its lines first. At the top, one more press changes nothing.
  await expect(async () => {
    await page.keyboard.press("ArrowUp");
    await expect(page.getByText("Now at line 1 of 2")).toBeAttached({ timeout: 200 });
  }).toPass();
  await page.keyboard.press("Space");
  await expect.poll(saved).toMatch(/Neon Harbor.*Paper Comet/);

  const level = page.getByLabel("Level of Neon Harbor");
  const other = level.getByRole("option", { selected: false }).first();
  await level.selectOption((await other.textContent()) ?? "");
  await expect.poll(saved).not.toMatch(/Neon Harbor[^}]*HARD/);

  await page.getByRole("button", { name: "Add a surprise" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("From level").fill("6");
  await dialog.getByLabel("To level").fill("9");
  await dialog.getByRole("combobox").selectOption({ index: 1 });
  await dialog.getByRole("button", { name: "Add" }).click();
  await expect.poll(saved).toMatch(/"minLevel":6,"maxLevel":9,"rule":"Made-up Pack\/\*"/);

  await page.getByRole("button", { name: "Remove Paper Comet" }).click();
  await expect.poll(saved).not.toContain("Paper Comet");
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(saved).toContain("Paper Comet");
  await page.getByRole("button", { name: "Done" }).click();
  await expect(
    page
      .getByRole("table", { name: "Songs" })
      .getByRole("row")
      .filter({ has: page.getByRole("cell") }),
  ).toHaveText([/Neon Harbor/, /Paper Comet/, /6-9.*Any song/]);

  const setLives = async (choice: string) => {
    await page.getByRole("button", { name: "More" }).click();
    await page.getByRole("menuitem", { name: "Name and lives" }).click();
    await dialog.getByLabel("Name", { exact: true }).fill("Saturday");
    await dialog.getByLabel("The course ends").selectOption(choice);
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog).toBeHidden();
  };
  await setLives("when 3 lives are gone");
  await expect(page.getByRole("heading", { name: "Saturday" })).toBeVisible();
  await expect(page.getByText("3 lives")).toBeVisible();
  await setLives("when the life bar is empty");
  await expect(page.getByText("3 lives")).toBeHidden();
});

test("AC-8: a Member changes a playlist for everybody, and sees no tools for courses", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPicks(grooverr);
  await grooverr.call("UserService/CreateUser", { id: "bo", user: { password: PASSWORD } });
  await page.goto("/library?show=songs&q=comet");
  await logIn(page, "bo");
  await page.getByRole("table", { name: "Songs" }).getByRole("button", { name: "Paper Comet" }).click();
  await page.getByRole("button", { name: "Add to a playlist or a course" }).click();
  const party = page.getByRole("dialog").getByRole("button", { name: "Party" });
  await party.click();
  await expect(party).toHaveText(/1 song$/);
  await page.keyboard.press("Escape");
  await page.getByRole("link", { name: "Picks" }).first().click();
  await page.getByRole("link", { name: "Party" }).click();
  await page.getByRole("button", { name: "Edit" }).click();
  await page.getByRole("button", { name: "Remove Paper Comet" }).click();
  await expect(page.getByText("No songs yet")).toBeVisible();
});

for (const kind of ["playlist", "course"]) {
  test(`two quick changes of a ${kind} both stay, and the undo takes back the last one`, async ({ page, grooverr }) => {
    await grooverr.setUp();
    const { results: songs } = await grooverr.call("SongService/ListSongs", { parent: "packs/-" });
    const entries = ["Paper Comet", "Neon Harbor", "Glass Runner"].map((name) => ({ song: find(songs, name).path }));
    const isCourse = kind === "course";
    const made = isCourse
      ? { course: { displayName: "Quick", entries: entries.map((each) => ({ ...each, difficulty: "HARD" })) } }
      : { playlist: { displayName: "Quick", sections: [{ entries }] } };
    const service = isCourse ? "CourseService" : "PlaylistService";
    const { path } = await grooverr.call(`${service}/Create${isCourse ? "Course" : "Playlist"}`, made);
    const saved = async () => {
      const answer = JSON.stringify(await grooverr.call(`${service}/Get${isCourse ? "Course" : "Playlist"}`, { path }));
      return ["Paper Comet", "Neon Harbor", "Glass Runner"].filter((name) => answer.includes(name));
    };
    await page.goto(`/picks/${String(path)}`);
    await logIn(page);
    await page.getByRole("button", { name: "Edit" }).click();
    await expect(page.getByRole("button", { name: "Remove Paper Comet" })).toBeVisible();
    // The second press is the next thing that the browser does, before any timer.
    await page.evaluate(
      async (names) => {
        const next = new MessageChannel();
        next.port1.start();
        for (const name of names) {
          document.querySelector<HTMLElement>(`[aria-label="Remove ${name}"]`)?.click();
          const isNext = new Promise((resolve) => next.port1.addEventListener("message", resolve, { once: true }));
          next.port2.postMessage("");
          await isNext;
        }
      },
      ["Paper Comet", "Neon Harbor"],
    );
    await expect.poll(saved).toEqual(["Glass Runner"]);
    await expect(page.getByRole("button", { name: /^Remove / })).toHaveCount(1);
    await page.getByRole("button", { name: "Undo" }).click();
    await expect.poll(saved).toEqual(["Neon Harbor", "Glass Runner"]);
  });
}

test("the undo goes away when somebody else changed the playlist", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPicks(grooverr);
  await page.clock.install();
  await page.goto("/picks");
  await logIn(page);
  await page.getByRole("link", { name: "Warm-up" }).click();
  await page.getByRole("button", { name: "Edit" }).click();
  await page.getByRole("button", { name: "Remove Glass Runner" }).click();
  const undo = page.getByRole("button", { name: "Undo" });
  await expect(undo).toBeVisible();
  const { results: songs } = await grooverr.call("SongService/ListSongs", { parent: "packs/-" });
  const path = `playlists/${new URL(page.url()).pathname.split("/").at(-1) ?? ""}`;
  await grooverr.call("PlaylistService/AddPlaylistSong", { path, song: find(songs, "Neon Harbor").path });
  // The page reads it again when the person comes back to it after some time.
  await page.clock.fastForward("01:00");
  await page.evaluate(() => window.dispatchEvent(new Event("visibilitychange")));
  await expect(page.getByRole("button", { name: "Remove Neon Harbor" })).toBeVisible();
  await expect(undo).toBeHidden();
});

test("the keyboard moves a line and opens no song, and a heading keeps the focus with a new name", async ({
  page,
  grooverr,
}) => {
  await grooverr.setUp();
  await addPicks(grooverr);
  await page.goto("/picks");
  await logIn(page);
  await page.getByRole("link", { name: "Warm-up" }).click();
  await page.getByRole("button", { name: "Edit" }).click();
  await page.getByRole("button", { name: "Move Paper Comet", exact: true }).focus();
  await page.keyboard.press("Space");
  await expect(async () => {
    await page.keyboard.press("ArrowDown");
    await expect(page.getByText(/^Now at line [2-4] of 4/)).toBeAttached({ timeout: 200 });
  }).toPass();
  await page.keyboard.press("Space");
  await expect(page.getByText("Moved Paper Comet")).toBeVisible();
  await expect(page).not.toHaveURL(/chart=/);

  await page.getByLabel("Heading Calm end").fill("Slow end");
  await page.keyboard.press("Tab");
  await expect(page.getByRole("button", { name: "Remove Slow end" })).toBeFocused();
  // The next line gets the focus of the one that goes.
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Remove Slow end" })).toBeHidden();
  await expect(page.getByRole("button", { name: /^Remove / }).and(page.locator(":focus"))).toBeVisible();
});

test("a number can be typed anew, as on a phone", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPicks(grooverr);
  await page.goto("/picks");
  await logIn(page);
  await page.getByRole("button", { name: "New" }).click();
  await page.getByRole("menuitem", { name: "Course" }).click();
  const level = page.getByLabel("Level");
  await level.press("End");
  await level.press("Backspace");
  await expect(level).toHaveValue("");
  await level.press("9");
  await expect(level).toHaveValue("9");
});

test("hearts without a player say how to get one, and a heart that fails says why", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.route("**/grooverr.v1.FavoriteService/CreateFavorite", (route) =>
    route.fulfill({ status: 503, json: { code: "unavailable", message: "The profiles cannot be written." } }),
  );
  await page.goto("/library?show=songs&q=comet");
  await logIn(page);
  await page.getByRole("table", { name: "Songs" }).getByRole("button", { name: "Paper Comet" }).click();
  await page.getByRole("button", { name: "Heart on this chart" }).click();
  await expect(page.getByRole("alert")).toBeVisible();

  const access = { path: "users/alice/access", userAccess: {}, updateMask: "player" };
  await grooverr.call("UserService/UpdateUserAccess", access);
  await page.goto("/picks/hearts");
  await expect(page.getByText("Your user is not linked to a player.")).toBeVisible();
});
