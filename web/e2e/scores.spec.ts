import { expect } from "@playwright/test";

import { type Grooverr, logIn, test } from "./server.ts";

/** Two files that DeadSync's own code wrote: 95.5 % on 1 December 2026, and a day later one that failed. */
const PLAYS = [
  { time: 1796155200000, file: "Af0ApGJmRAMAAAAAgD+PwvUoXI/uPwUAAAAAAAAAEFZAAAAAAABgU0AIAQAAAAAAAAAAAAAAAAAA" },
  { time: 1796245200000, file: "Af0AOR1xRAMAAAAAgD/NzMzMzMzcPxIAAAAAAAAAEFZAAAAAAABgU0AIAQAAAAAAAAAAAAAAAQAAYEAAAA==" },
];

/** The name of the file says the chart: the first play is of level 9 in singles, and the second of level 6 in doubles. */
async function addPlays(grooverr: Grooverr) {
  await addPlaysOf(grooverr, [PLAYS[0], PLAYS[1]]);
}

/** Each play is of one chart of the song: level 9 in singles, level 6 in doubles, and level 3 in singles. */
async function addPlaysOf(
  { call, addFiles }: Grooverr,
  plays: ({ time: number; file: string } | undefined)[],
  profile = "game/save/profiles/Alice",
) {
  const filter = 'display_name == "Neon Harbor"';
  const { results } = await call("ChartService/ListCharts", { filter, orderBy: "-level" });
  if (!Array.isArray(results)) throw new Error("no charts");
  const hashes = results.map(({ path }) => String(path).slice("charts/".length));
  const files = plays.flatMap((play, index) => {
    if (!play) return [];
    const { time, file } = play;
    const hash = hashes[index] ?? "";
    return [[`${profile}/scores/local/${hash.slice(0, 2)}/${hash}-${time}.bin`, Buffer.from(file, "base64")]];
  });
  await addFiles(Object.fromEntries(files));
}

test("the plays of a player, and those of one level", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPlays(grooverr);
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("link", { name: "Scores" }).click();
  await expect(page.getByText("2 plays")).toBeVisible();
  await expect(page.getByRole("rowgroup", { name: "2026-12-02" })).toContainText("Failed");
  await expect(page.getByRole("rowgroup", { name: "2026-12-01" })).toContainText("95.50 %");
  await expect(page.getByRole("rowgroup", { name: "2026-12-01" })).toContainText("1 of 1 passed");

  await page.getByRole("button", { name: "Singles, Level 9: 1 of 1 passed" }).click();
  await expect(page.getByText("1 play", { exact: true })).toBeVisible();
  await expect(page.getByRole("rowgroup", { name: "2026-12-02" })).toBeHidden();
  await page
    .getByRole("row")
    .filter({ hasText: /Neon Harbor.*95.50/ })
    .getByRole("button", { name: "Neon Harbor" })
    .click();
  await expect(page.getByRole("region", { name: "Neon Harbor" })).toBeVisible();
  await page.reload();
  await expect(page.getByText("1 play", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Singles, Level 9: 1 of 1 passed" }).click();
  await expect(page.getByText("2 plays")).toBeVisible();

  await page.getByRole("button", { name: "Doubles, Level 6: 0 of 1 passed" }).click();
  await expect(page.getByText("1 play", { exact: true })).toBeVisible();
  await page
    .getByRole("row")
    .filter({ hasText: /Neon Harbor.*Failed/ })
    .getByRole("button", { name: "Neon Harbor" })
    .click();
  // The panel has the levels in doubles, and not those in singles.
  const levels = page.getByRole("region", { name: "Neon Harbor" }).getByRole("button", { name: /^(Easy|Hard) / });
  await expect(levels).toHaveText(["Hard 6"]);
});

test("the plays of one source, and the column that names it", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPlaysOf(grooverr, [PLAYS[0]]);
  // A copy of the profile is the same person.
  const { results } = await grooverr.call("PlayerService/ListPlayers", {});
  const [player] = Array.isArray(results) ? results : [];
  const guid = String(player?.path).slice("players/".length);
  const profile = "dev/save/profiles/Copy";
  await grooverr.addFiles({
    [`${profile}/profile.ini`]: Buffer.from(`[userprofile]\nDisplayName=Alice\nPlayerInitials=\nGuid=${guid}\n`),
  });
  await addPlaysOf(grooverr, [undefined, PLAYS[1]], profile);
  const { dataDirectories } = await grooverr.call("LibraryService/GetLibrary", { path: "library" });
  const [data] = Array.isArray(dataDirectories) ? dataDirectories : [];
  await grooverr.call("GameService/CreateGame", {
    game: { type: "DEADSYNC", directory: `${String(data)}/dev`, displayName: "Dev" },
  });
  await page.goto("/scores");
  await logIn(page);
  await expect(page.getByText("2 plays")).toBeVisible();
  await page.getByRole("button", { name: "All sources" }).click();
  await page.getByRole("menuitemradio", { name: "Dev" }).click();
  await expect(page.getByText("1 play", { exact: true })).toBeVisible();
  await expect(page.getByRole("table", { name: "Plays" })).toContainText("Failed");
  await page.reload();
  await page.getByRole("button", { name: "Dev", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "All sources" }).click();
  await expect(page.getByText("2 plays")).toBeVisible();

  await page.getByRole("button", { name: "Columns" }).click();
  await page.getByRole("switch", { name: "Source" }).click();
  await page.keyboard.press("Escape");
  const plays = page.getByRole("table", { name: "Plays" });
  if ((page.viewportSize()?.width ?? 0) > 800) await expect(plays.getByRole("cell", { name: "Game" })).toBeVisible();
});

test("AC-11, AC-12: each level has a line, and the first pass at a higher level has a mark", async ({
  page,
  grooverr,
}) => {
  await grooverr.setUp();
  const [passed] = PLAYS;
  if (!passed) throw new Error("no play");
  // Level 3 on 1 December, and level 9 a day later.
  await addPlaysOf(grooverr, [{ ...passed, time: passed.time + 86_400_000 }, undefined, passed]);
  await page.goto("/scores");
  await logIn(page);
  const singles = page.getByRole("region", { name: "Singles" });
  await expect(singles.getByRole("list", { name: "Level 3" })).toHaveText("Level 3, 2026-12-01: 96 %");
  await expect(singles.getByRole("list", { name: "Level 9" })).toHaveText(
    "Level 9, 2026-12-02: 96 %, first pass at this level",
  );
  await expect(page.getByRole("rowgroup", { name: "2026-12-02" })).toContainText("First pass at level 9");
  await expect(page.getByRole("rowgroup", { name: "2026-12-02" })).toContainText("1 new level");
  await expect(page.getByRole("rowgroup", { name: "2026-12-01" })).not.toContainText("First pass");
});

test("a player without a play", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/scores");
  await logIn(page);
  await expect(page.getByText("No plays yet")).toBeVisible();
});

test("a user without a player learns how to get one", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const access = { path: "users/alice/access", userAccess: {}, updateMask: "player" };
  await grooverr.call("UserService/UpdateUserAccess", access);
  await page.goto("/scores");
  await logIn(page);
  await expect(page.getByText("Your user is not linked to a player.")).toBeVisible();
  await page.getByRole("main").getByRole("link", { name: "People" }).click();
  await expect(page).toHaveURL(/settings\/people/);
});

test("the plays of all players are a column of the charts, and an order", async ({ page, grooverr, isMobile }) => {
  await grooverr.setUp();
  await addPlays(grooverr);
  await page.goto("/library?show=charts");
  await logIn(page);
  const table = page.getByRole("table", { name: "Charts" });
  await expect(table).toBeVisible();
  // A phone has no room for the heading that sorts.
  if (isMobile) await page.goto("/library?show=charts&sort=-play_count");
  else
    await expect(async () => {
      await table.getByRole("button", { name: /^Plays\s*[↑↓]?$/ }).click();
      await expect(page).toHaveURL(/sort=-play_count$/, { timeout: 500 });
    }).toPass();
  const first = table
    .getByRole("row")
    .filter({ has: page.getByRole("cell") })
    .first();
  await expect(first).toContainText("Neon Harbor");
  await expect(first).toContainText(isMobile ? /1\splay/ : /150/);
});

test("AC-22: a play that only a site has says when the site received it", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const play = {
    path: "players/alice/plays/1",
    type: "CHART",
    displayName: "Neon Harbor",
    unresolvedChart: "aa",
    level: 9,
    receiveTime: new Date(2026, 11, 1, 20, 15).toISOString(),
    sites: ["sites/arrowcloud"],
    passed: true,
    scorePercent: 97.25,
  };
  const both = {
    ...play,
    path: "players/alice/plays/2",
    playTime: new Date(2026, 11, 2, 20).toISOString(),
    games: ["games/deadsync-1"],
  };
  await page.route("**/grooverr.v1.PlayService/ListPlays", (route) =>
    route.fulfill({ json: { results: [both, play], totalSize: 2 } }),
  );
  await page.goto("/scores");
  await logIn(page);
  const day = page.getByRole("rowgroup", { name: "2026-12-01" });
  await expect(day).toContainText("ArrowCloud received it at 20:15");
  await expect(day).toContainText("97.25 %");
  // Nobody knows the speed of the music, nor when it was danced.
  await expect(day).not.toContainText("0x");
  await expect(day.getByRole("time")).toHaveCount(1);
  // The other one is also from the game, which knows when it was danced.
  const other = page.getByRole("rowgroup", { name: "2026-12-02" });
  await expect(other.getByLabel("Also on ArrowCloud")).toBeVisible();
  await expect(other).not.toContainText("received it");
});
