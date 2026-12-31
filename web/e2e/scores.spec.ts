import { expect } from "@playwright/test";

import { type Grooverr, logIn, test } from "./server.ts";

/** Two files that DeadSync's own code wrote: 95.5 % on 1 December 2026, and a day later one that failed. */
const PLAYS = [
  { time: 1796155200000, file: "Af0ApGJmRAMAAAAAgD+PwvUoXI/uPwUAAAAAAAAAEFZAAAAAAABgU0AIAQAAAAAAAAAAAAAAAAAA" },
  { time: 1796245200000, file: "Af0AOR1xRAMAAAAAgD/NzMzMzMzcPxIAAAAAAAAAEFZAAAAAAABgU0AIAQAAAAAAAAAAAAAAAQAAYEAAAA==" },
];

/** The name of the file says the chart: the first play is of level 9 in singles, and the second of level 6 in doubles. */
async function addPlays({ call, addFiles }: Grooverr) {
  const filter = 'display_name == "Neon Harbor"';
  const { results } = await call("ChartService/ListCharts", { filter, orderBy: "-level" });
  if (!Array.isArray(results)) throw new Error("no charts");
  const hashes = results.map(({ path }) => String(path).slice("charts/".length));
  const files = PLAYS.map(({ time, file }, index) => {
    const hash = hashes[index] ?? "";
    return [`profiles/Alice/scores/local/${hash.slice(0, 2)}/${hash}-${time}.bin`, Buffer.from(file, "base64")];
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
  await expect(page.getByRole("region", { name: "2026-12-02" })).toContainText("Failed");
  await expect(page.getByRole("region", { name: "2026-12-01" })).toContainText("95.50 %");
  await expect(page.getByRole("region", { name: "2026-12-01" })).toContainText("1 of 1 passed");

  await page.getByRole("button", { name: "Singles, Level 9: 1 of 1 passed" }).click();
  await expect(page.getByText("1 play", { exact: true })).toBeVisible();
  await expect(page.getByRole("region", { name: "2026-12-02" })).toBeHidden();
  await page.getByRole("button", { name: /Neon Harbor Singles 95.50/ }).click();
  await expect(page.getByRole("region", { name: "Neon Harbor" })).toBeVisible();
  await page.reload();
  await expect(page.getByText("1 play", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Singles, Level 9: 1 of 1 passed" }).click();
  await expect(page.getByText("2 plays")).toBeVisible();

  await page.getByRole("button", { name: "Doubles, Level 6: 0 of 1 passed" }).click();
  await expect(page.getByText("1 play", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: /Neon Harbor Doubles Failed/ }).click();
  // The panel has the levels in doubles, and not those in singles.
  const levels = page.getByRole("region", { name: "Neon Harbor" }).getByRole("button", { name: /^(Easy|Hard) / });
  await expect(levels).toHaveText(["Hard 6"]);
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
