import { expect, type Page } from "@playwright/test";

import { type Grooverr, logIn, test } from "../e2e/server.ts";
import { takeWindow } from "./frame.ts";
import { demoLibrary, OPEN, SONG_COUNT, useDemoSync } from "./library.ts";
import { useDemoSites } from "./sites.ts";

const FOLDER = "../docs/screenshots";

test.use({
  songs: { list: [] },
  colorScheme: "dark",
  deviceScaleFactor: 2,
  viewport: { width: 1360, height: 850 },
});

test("the pictures of the README", async ({ page, browser, grooverr }) => {
  await grooverr.setUp();
  // The music of the library is silent, so a measurement of its sync says nothing.
  await grooverr.call("LibraryService/UpdateLibrary", {
    path: "library",
    library: { syncMeasurementEnabled: false },
    updateMask: "syncMeasurementEnabled",
  });
  await grooverr.addFiles(await demoLibrary());
  const count = async () =>
    (await grooverr.call("SongService/ListSongs", { parent: "packs/-" })).totalSize;
  await expect.poll(count, { timeout: 30_000 }).toBe(SONG_COUNT);
  await grooverr.addFiles(await plays(grooverr));

  const library = await grooverr.call("PackService/ListPacks", { maxPageSize: 100 });
  // The day of the answers of the sites, because an event says how soon it is.
  await page.clock.setFixedTime("2026-12-31T12:00:00Z");
  await useDemoSites(page, library.results);
  await useDemoSync(page);
  await page.goto("/library");
  await logIn(page);
  await openSong(page);
  await page.getByRole("button", { name: "Play this chart" }).click();
  await page
    .getByRole("region", { name: "Preview" })
    .getByRole("slider", { name: "Place in the song" })
    .fill("24");
  await page.waitForTimeout(800);
  await takeWindow(browser, page, `${FOLDER}/library.png`);
  await page.getByRole("button", { name: "Close the preview" }).click();

  await page.getByRole("link", { name: "Discover", exact: true }).click();
  const packs = page.getByRole("region", { name: "Packs" });
  await packs.getByRole("button", { name: /^In The Golf - FA Fields/ }).click();
  await packs.getByRole("button", { name: /^eye2eye/ }).click();
  await expect(
    page.getByRole("region", { name: "eye2eye" }).getByRole("list", { name: "Levels" }),
  ).toBeVisible();
  // The picture shows the list from its top.
  await page
    .getByText("Active events")
    .evaluate((heading) => heading.closest(".overflow-y-auto")?.scrollTo(0, 0));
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
  const row = page.getByRole("button", { name: new RegExp(`^${OPEN.song}`) }).first();
  await row.click();
  await page
    .getByRole("region", { name: OPEN.song })
    .getByRole("button", { name: /^Challenge / })
    .click();
  // The song is in the picture, also below the long head of its pack.
  await row.evaluate((button) => button.scrollIntoView({ block: "center" }));
}

/** From which share of the points each grade of a passed play is, from four stars to C-. The number of a grade is its place. */
const GRADES = [
  1, 0.99, 0.98, 0.96, 0.94, 0.92, 0.89, 0.86, 0.83, 0.8, 0.76, 0.72, 0.68, 0.64, 0.6, 0.55,
];

/** The evenings of a player who knows singles and learns doubles: from which evening each level is played. */
const HABITS = [
  { type: "DANCE_SINGLE", level: 7, from: 0, start: 0.87 },
  { type: "DANCE_SINGLE", level: 8, from: 0, start: 0.82 },
  { type: "DANCE_SINGLE", level: 9, from: 1, start: 0.76 },
  { type: "DANCE_SINGLE", level: 10, from: 5, start: 0.7 },
  { type: "DANCE_DOUBLE", level: 5, from: 1, start: 0.77 },
  { type: "DANCE_DOUBLE", level: 6, from: 2, start: 0.72 },
  { type: "DANCE_DOUBLE", level: 7, from: 5, start: 0.67 },
  { type: "DANCE_DOUBLE", level: 8, from: 9, start: 0.63 },
];

/** Files as DeadSync writes them after a song, for some weeks of play. */
async function plays({ call }: Grooverr): Promise<Record<string, Buffer>> {
  const day = 24 * 60 * 60 * 1000;
  const start = Date.UTC(2026, 11, 1, 18);
  const files: Record<string, Buffer> = {};
  for (const [place, { type, level, from, start: first }] of HABITS.entries()) {
    const { results } = await call("ChartService/ListCharts", {
      filter: `steps_type == "${type}" && steps.exists(s, s.level == ${level})`,
      orderBy: "display_name",
    });
    if (!Array.isArray(results) || results.length === 0)
      throw new Error(`no ${type} of level ${level}`);
    // Few enough to play each one again and get better.
    const hashes = results.slice(0, 4).map(({ path }) => String(path).slice("charts/".length));
    for (let evening = from; evening < 12; evening += 1) {
      // Not each level each evening, but all on the last one.
      if ((evening + place) % 4 === 3 && evening !== from && evening !== 11) continue;
      const age = evening - from;
      const share =
        first + 0.11 * (1 - Math.exp(-age / 4)) + 0.018 * Math.sin(evening * 2.3 + place * 1.9);
      const hash = hashes[age % hashes.length] ?? "";
      const at = start + evening * 2 * day + place * 4 * 60 * 1000;
      const add = (time: number, file: Buffer) => {
        files[`game/save/profiles/Alice/scores/local/${hash.slice(0, 2)}/${hash}-${time}.bin`] =
          file;
      };
      // A new level often fails first.
      if (age < 2 && from > 0)
        add(at - 30 * 60 * 1000, failedFile(20 + ((evening * 17 + place * 7) % 60)));
      add(at, passedFile(share));
    }
  }
  return files;
}

/*
 * Files from DeadSync's own code, with other numbers in them. From the share of the points on, they have the grade, the two EX
 * scores and the count of each judgment, of which the sixth are the misses.
 */
const PASSED = "Af0ApGJmRAMAAAAAgD+PwvUoXI/uPwUAAAAAAAAAEFZAAAAAAABgU0AIAQAAAAAAAAAAAAAAAAAA";
const FAILED =
  "Af0AOR1xRAMAAAAAgD/NzMzMzMzcPxIAAAAAAAAAEFZAAAAAAABgU0AIAQAAAAAAAAAAAAAAAQAAYEAAAA==";
const SHARE = 14;
const MISSES = SHARE + 32;

function passedFile(share: number): Buffer {
  const file = Buffer.from(PASSED, "base64");
  file.writeDoubleLE(share, SHARE);
  file.writeUInt8(1 + GRADES.findIndex((least) => share >= least), SHARE + 8);
  file.writeDoubleLE(100 * (share - 0.35 * (1 - share) - 0.02), SHARE + 11);
  file.writeUInt8(Math.round((1 - share) * 45), MISSES);
  return file;
}

function failedFile(seconds: number): Buffer {
  const file = Buffer.from(FAILED, "base64");
  file.writeUInt8(12 + (seconds % 13), MISSES);
  // The time of the fail is before the last two bytes.
  file.writeFloatLE(seconds, file.length - 6);
  return file;
}
