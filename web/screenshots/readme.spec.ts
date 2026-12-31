import { expect, type Page } from "@playwright/test";

import { type Grooverr, logIn, test } from "../e2e/server.ts";
import { takeWindow } from "./frame.ts";
import { demoLibrary, OPEN, SONG_COUNT } from "./library.ts";
import { useDemoSites } from "./sites.ts";

const FOLDER = "../docs/screenshots";

test.use({ songs: { list: [] }, colorScheme: "dark", deviceScaleFactor: 2, viewport: { width: 1360, height: 850 } });

test("the pictures of the README", async ({ page, browser, grooverr }) => {
  await grooverr.setUp();
  await grooverr.addFiles(await demoLibrary());
  const count = async () => (await grooverr.call("SongService/ListSongs", { parent: "packs/-" })).totalSize;
  await expect.poll(count, { timeout: 30_000 }).toBe(SONG_COUNT);
  await grooverr.addFiles(await plays(grooverr));

  const library = await grooverr.call("PackService/ListPacks", { maxPageSize: 100 });
  // The day of the answers of the sites, because an event says how soon it is.
  await page.clock.setFixedTime("2026-12-31T12:00:00Z");
  await useDemoSites(page, library.results);
  await page.goto("/library");
  await logIn(page);
  await openSong(page);
  await page.getByRole("button", { name: "Play this chart" }).click();
  await page.getByRole("region", { name: "Preview" }).getByRole("slider", { name: "Place in the song" }).fill("48");
  await page.waitForTimeout(800);
  await takeWindow(browser, page, `${FOLDER}/library.png`);
  await page.getByRole("button", { name: "Close the preview" }).click();

  await page.getByRole("link", { name: "Discover", exact: true }).click();
  const packs = page.getByRole("region", { name: "Packs" });
  await packs.getByRole("button", { name: /^In The Golf - FA Fields/ }).click();
  await packs.getByRole("button", { name: /^eye2eye/ }).click();
  await expect(page.getByRole("region", { name: "eye2eye" }).getByRole("list", { name: "Levels" })).toBeVisible();
  // The picture shows the list from its top.
  await page.getByText("Active events").evaluate((heading) => heading.closest(".overflow-y-auto")?.scrollTo(0, 0));
  await page.mouse.move(0, 0);
  await page.waitForTimeout(300);
  await takeWindow(browser, page, `${FOLDER}/discover.png`);

  await page.setViewportSize({ width: 1040, height: 800 });
  await page.getByRole("link", { name: "Scores" }).click();
  await expect(page.getByText(/^\d+ plays$/).first()).toBeVisible();
  await takeWindow(browser, page, `${FOLDER}/scores.png`);
  await page.setViewportSize({ width: 430, height: 800 });
  await page.goto("/library");
  await openSong(page);
  await page.waitForTimeout(300);
  await takeWindow(browser, page, `${FOLDER}/phone.png`, { titleBar: false });
});

async function openSong(page: Page) {
  await page.getByRole("button", { name: OPEN.pack, exact: true }).click();
  await page
    .getByRole("button", { name: new RegExp(`^${OPEN.song}`) })
    .first()
    .click();
  await page
    .getByRole("region", { name: OPEN.song })
    .getByRole("button", { name: /^Hard / })
    .click();
}

/** Files as DeadSync writes them after a song, for some weeks of play. */
async function plays({ call }: Grooverr): Promise<Record<string, Buffer>> {
  // From DeadSync's own code. The number after the first bytes is the share of the points.
  const passed = Buffer.from("Af0ApGJmRAMAAAAAgD+PwvUoXI/uPwUAAAAAAAAAEFZAAAAAAABgU0AIAQAAAAAAAAAAAAAAAAAA", "base64");
  const failed = Buffer.from(
    "Af0AOR1xRAMAAAAAgD/NzMzMzMzcPxIAAAAAAAAAEFZAAAAAAABgU0AIAQAAAAAAAAAAAAAAAQAAYEAAAA==",
    "base64",
  );
  const percent = passed.indexOf(Buffer.from("8fc2f5285c8fee3f", "hex"));
  const { results } = await call("ChartService/ListCharts", {
    filter: "steps.exists(s, s.level >= 5 && s.level <= 12)",
    orderBy: "display_name",
    maxPageSize: 100,
  });
  if (!Array.isArray(results)) throw new Error("no charts");
  // Few enough to play each one again and get better.
  const charts = results.filter((_, index) => index % 4 === 0);
  const day = 24 * 60 * 60 * 1000;
  const start = Date.UTC(2026, 11, 1, 18);
  const files: Record<string, Buffer> = {};
  for (let at = 0; at < 70; at += 1) {
    const hash = String(charts[(at * 11) % charts.length].path).slice("charts/".length);
    const time = start + Math.floor(at / 6) * 2 * day + (at % 6) * 4 * 60 * 1000;
    const isPassed = at % 9 !== 4;
    const file = Buffer.from(isPassed ? passed : failed);
    if (isPassed) file.writeDoubleLE(0.8 + 0.19 * Math.abs(Math.sin(at * 1.7)) * (0.7 + at / 240), percent);
    files[`profiles/Alice/scores/local/${hash.slice(0, 2)}/${hash}-${time}.bin`] = file;
  }
  return files;
}
