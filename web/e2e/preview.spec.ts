import { expect, type Page } from "@playwright/test";

import { logIn, SLOW_TIDE, test, tone } from "./server.ts";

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
  const songs = page.getByRole("list", { name: "Songs of Made-up Pack" });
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
