import { expect, type Page } from "@playwright/test";

import { type Grooverr, logIn, silentMp3, test } from "./server.ts";

// Each test writes its own songs, because only these need music with a beat.
test.use({ songs: { list: [] } });

const RATE = 22_050;
const PACK = "Neon Harbor Mix";
const FOLDER = `packs/${PACK}`;

/** Ten seconds of WAV with a short sound after each of these times. At 0.5 they are on the beats of the songs. */
function clicks(every: number): Buffer {
  const data = Buffer.alloc(RATE * 10 * 2);
  for (let place = 0; place < RATE * 10; place++) {
    const seconds = (place / RATE) % every;
    data.writeInt16LE(Math.trunc(Math.sin(seconds * 4000 * Math.PI) * Math.exp(-seconds * 60) * 20_000), place * 2);
  }
  const header = Buffer.alloc(44);
  header.write("RIFF", 0);
  header.writeUInt32LE(36 + data.length, 4);
  header.write("WAVEfmt ", 8);
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(1, 20);
  header.writeUInt16LE(1, 22);
  header.writeUInt32LE(RATE, 24);
  header.writeUInt32LE(RATE * 2, 28);
  header.writeUInt16LE(2, 32);
  header.writeUInt16LE(16, 34);
  header.write("data", 36);
  header.writeUInt32LE(data.length, 40);
  return Buffer.concat([header, data]);
}

const ON_BEAT = clicks(0.5);
/** No beat of the song fits these, so nobody can say where the arrows belong. */
const OFF_BEAT = clicks(0.43);

/** A larger offset is an earlier arrow. Each level has a song of its own, because equal arrows are one chart. */
function files(title: string, offset: string, level: number, music: Buffer | undefined): Record<string, Buffer> {
  const arrows = ["1000", "0100", "0010", "0001"].map((_, row, all) => all[(row * level + level) % 4]).join("\n");
  const extra = Array.from({ length: level }, () => "1001\n0000\n0110\n0000").join("\n,\n");
  const simfile = `#TITLE:${title};
#ARTIST:Kite Parade;
#MUSIC:song.wav;
#OFFSET:${offset};
#BPMS:0=120;
#STOPS:;
#NOTES:
dance-single:
:
Hard:
${level}:
0,0,0,0,0:
${arrows}
,
${extra}
;
`;
  const folder = `${FOLDER}/${title}`;
  return { [`${folder}/song.sm`]: Buffer.from(simfile), ...(music && { [`${folder}/song.wav`]: music }) };
}

const AMBER = files("Amber Tide", "0.020", 3, ON_BEAT);
const COLD = files("Cold Lantern", "0.030", 4, ON_BEAT);
const GLASS = files("Glass Motorway", "-0.020", 5, ON_BEAT);
const DRIFT = files("Drift Protocol", "0.000", 6, ON_BEAT);
const NINTH = files("Ninth Floor", "0.009", 7, OFF_BEAT);
const SLOW = files("Slow Thunder", "0.009", 8, undefined);

const MARKED = { [`${FOLDER}/Pack.ini`]: Buffer.from(`[Group]\nVersion=1\nDisplayTitle=${PACK}\nSyncOffset=NULL\n`) };

/** Opens the pack, when all its songs are checked. */
async function openPack(page: Page, grooverr: Grooverr, songs: Record<string, Buffer>) {
  await grooverr.setUp();
  await grooverr.addFiles(songs);
  const count = Object.keys(songs).filter((path) => /\.(sm|dwi)$/.test(path)).length;
  await expect
    .poll(async () => (await listSongs(grooverr)).filter((song) => song.syncMeasurement).length, { timeout: 15_000 })
    .toBe(count);
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: PACK, exact: true }).click();
  return page.getByRole("table", { name: "Packs" }).getByRole("region", { name: "Sync" });
}

type SongJson = { displayName: string; offsetSeconds: number; syncMeasurement?: { offsetSeconds: number } };

async function listSongs(grooverr: Grooverr): Promise<SongJson[]> {
  const { results = [] } = await grooverr.call("SongService/ListSongs", { parent: "packs/-", includeCopies: true });
  return Array.isArray(results) ? results : [];
}

async function offsets(grooverr: Grooverr): Promise<Record<string, number>> {
  return Object.fromEntries((await listSongs(grooverr)).map((song) => [song.displayName, song.offsetSeconds]));
}

async function labelOf(grooverr: Grooverr): Promise<unknown> {
  const { results } = await grooverr.call("PackService/ListPacks", {});
  return Array.isArray(results) ? results[0]?.sync : undefined;
}

/** Opens a song of the pack, with all its facts also on a phone. */
async function openSong(page: Page, title: string, isMobile: boolean) {
  await page
    .getByRole("table", { name: `Songs of ${PACK}` })
    .getByRole("button", { name: title })
    .click();
  const details = page.getByRole("region", { name: title, exact: true });
  if (isMobile) await details.getByRole("button", { name: "More" }).click();
  return details.getByRole("region", { name: "Sync" });
}

test("AC-49: each song of a pack gets its own offset, and the originals can come back", async ({ page, grooverr }) => {
  const sync = await openPack(page, grooverr, { ...AMBER, ...COLD, ...GLASS, ...DRIFT });
  const before = await offsets(grooverr);
  await expect(sync).toContainText("3 of 4 songs out of sync");
  await sync.getByRole("button", { name: "Fix sync…" }).click();
  const dialog = page.getByRole("dialog", { name: `Fix the sync of ${PACK}` });
  await expect(dialog.getByRole("list", { name: "Out of sync" }).getByRole("checkbox")).toHaveCount(3);
  await dialog.getByRole("button", { name: "Fix 3 songs" }).click();
  await expect(sync).toContainText("Fixed the sync of 3 songs. In the game, choose “Reload Songs/Courses”.");

  const after = await offsets(grooverr);
  const moved = Object.keys(before).filter((title) => before[title] !== after[title]);
  expect(moved.toSorted()).toEqual(["Amber Tide", "Cold Lantern", "Glass Motorway"]);
  expect(await labelOf(grooverr)).toBe("NULL_SYNC");
  await expect(sync).toContainText("3 songs fixed", { timeout: 15_000 });

  await page.getByRole("button", { name: `Menu of ${PACK}` }).click();
  await page.getByRole("menuitem", { name: "Restore originals…" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Restore", exact: true }).click();
  await expect(sync).toContainText("3 of 4 songs out of sync", { timeout: 15_000 });
  expect(await offsets(grooverr)).toEqual(before);
  expect(await labelOf(grooverr)).toBe("SYNC_UNKNOWN");
});

test("AC-55: one song of a pack that is not in sync asks first, and one of a pack that is does not", async ({
  page,
  grooverr,
  isMobile,
}) => {
  await openPack(page, grooverr, { ...AMBER, ...COLD });
  const sync = await openSong(page, "Amber Tide", isMobile);
  await sync.getByRole("button", { name: "Fix sync" }).click();
  const question = page.getByRole("dialog", { name: "Fix the whole pack?" });
  await expect(question).toContainText("9 ms late in ITGmania");
  expect((await offsets(grooverr))["Amber Tide"]).toBe(0.02);
  await question.getByRole("button", { name: "Only this song" }).click();
  await expect(page.getByText("Fixed the sync of 1 song.")).toBeVisible();
  await expect(sync).toContainText("In sync · fixed", { timeout: 15_000 });
  const fixed = await offsets(grooverr);
  expect(fixed["Amber Tide"]).toBeLessThan(0.01);
  expect(fixed["Cold Lantern"]).toBe(0.03);
  expect(await labelOf(grooverr)).toBe("SYNC_UNKNOWN");

  // To go back to what the maker wrote, at any time.
  await sync.getByRole("button", { name: "Restore original…" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Restore", exact: true }).click();
  await expect.poll(async () => (await offsets(grooverr))["Amber Tide"]).toBe(0.02);
});

test("AC-55: a song of a pack that says NULL gets an offset of its own at once", async ({
  page,
  grooverr,
  isMobile,
}) => {
  await openPack(page, grooverr, { ...MARKED, ...AMBER });
  const sync = await openSong(page, "Amber Tide", isMobile);
  await sync.getByText("Details").click();
  await expect(sync.getByRole("button", { name: "Set" })).toBeDisabled();
  await sync.getByLabel("Your own").fill("0.009");
  await expect(sync).toContainText("Moves the arrows 11 ms later.");
  await sync.getByRole("button", { name: "Set" }).click();
  await expect(page.getByText("Fixed the sync of 1 song.")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect((await offsets(grooverr))["Amber Tide"]).toBe(0.009);
});

test("AC-56: a pack names the songs that a person must listen to", async ({ page, grooverr }) => {
  const sync = await openPack(page, grooverr, { ...AMBER, ...NINTH, ...SLOW });
  await sync.getByRole("button", { name: "Fix sync…" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText(
    "Listen to these 2 songs yourself: Ninth Floor (not sure), Slow Thunder (cannot check).",
  );
  await dialog.getByRole("button", { name: "Fix 1 song" }).click();
  await expect(sync).toContainText("1 song fixed · 1 not sure · 1 cannot be checked", { timeout: 15_000 });
  const after = await offsets(grooverr);
  expect([after["Ninth Floor"], after["Slow Thunder"]]).toEqual([0.009, 0.009]);
});

test("AC-57: the words of experts are only behind a press", async ({ page, grooverr, isMobile }) => {
  const words = /\bNULL\b|\bITG\b|offset|Pack\.ini/i;
  const pack = await openPack(page, grooverr, { ...AMBER, ...DRIFT });
  const song = await openSong(page, "Amber Tide", isMobile);
  await expect(song).toContainText(/Arrows \d+ ms early/);
  expect(await song.innerText()).not.toMatch(words);
  await song.getByText("Details").click();
  await expect(song).toContainText("Offset in the file");
  await expect(song).toContainText("Pack.ini");

  await expect(pack).toContainText("1 of 2 songs out of sync");
  expect(await pack.innerText()).not.toMatch(words);
  await pack.getByRole("button", { name: "Fix sync…" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("not in time with the music");
  expect(await dialog.innerText()).not.toMatch(words);
  await dialog.getByRole("button", { name: "Advanced" }).click();
  await expect(dialog).toContainText("Pack.ini: SyncOffset not set → NULL");
  await dialog.getByLabel("New offset of Amber Tide").fill("x");
  await expect(dialog.getByRole("button", { name: "Fix 1 song" })).toBeDisabled();
  await dialog.getByRole("button", { name: "9 ms off (ITG)" }).click();
  await dialog.getByLabel("Change Drift Protocol").check();
  await expect(dialog.getByLabel("New offset of Drift Protocol")).toHaveValue("−0.009");
});

test("AC-58, AC-59, AC-61: the details say the format and bitrate of the music, and the format of the simfile", async ({
  page,
  grooverr,
  isMobile,
}) => {
  await openPack(page, grooverr, NINTH);
  const sync = await openSong(page, "Ninth Floor", isMobile);
  await sync.getByText("Details").click();
  await expect(sync.getByRole("definition").nth(0)).toHaveText("WAV");
  await expect(sync.getByRole("definition").nth(1)).toHaveText("353 kbit/s");
  await expect(sync.getByRole("definition").nth(2)).toHaveText("SM");
});

test("AC-58: an MP3 with the name of an Ogg says what it is", async ({ page, grooverr, isMobile }) => {
  const silent = Object.entries(files("Silent Pier", "0.000", 9, silentMp3()));
  const renamed = silent.map(([path, file]) =>
    path.endsWith(".sm")
      ? [path, Buffer.from(file.toString().replace("song.wav", "song.ogg"))]
      : [path.replace(".wav", ".ogg"), file],
  );
  await openPack(page, grooverr, Object.fromEntries(renamed));
  const sync = await openSong(page, "Silent Pier", isMobile);
  await expect(sync).toContainText("Cannot check");
  await sync.getByText("Details").click();
  await expect(sync.getByRole("definition").first()).toHaveText("MP3");
});

test("a pack that is right, but does not say so, is fixed without a change of its songs", async ({
  page,
  grooverr,
}) => {
  const sync = await openPack(page, grooverr, DRIFT);
  await expect(sync).toContainText("In sync, but 9 ms late in ITGmania");
  await sync.getByRole("button", { name: "Fix sync…" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Fix for ITGmania" }).click();
  await expect(sync).toContainText("Fixed the pack for ITGmania.");
  await expect.poll(() => labelOf(grooverr)).toBe("NULL_SYNC");
  expect((await offsets(grooverr))["Drift Protocol"]).toBe(0);
});

test("the songs are fixed, but the pack cannot be written", async ({ page, grooverr }) => {
  const sync = await openPack(page, grooverr, AMBER);
  await page.route("**/grooverr.v1.PackService/UpdatePack", (route) =>
    route.fulfill({ status: 400, json: { code: "failed_precondition", message: "`Pack.ini` cannot be written." } }),
  );
  await sync.getByRole("button", { name: "Fix sync…" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Fix 1 song" }).click();
  const problem = sync.getByRole("alert");
  await expect(problem).toContainText("The songs are fixed, but the pack is not");
  await expect(problem).toContainText("`Pack.ini` cannot be written.");
  await page.unroute("**/grooverr.v1.PackService/UpdatePack");
  await problem.getByRole("button", { name: "Try again" }).click();
  await expect(sync).toContainText("Fixed the sync of 1 song.");
  expect(await labelOf(grooverr)).toBe("NULL_SYNC");
});

test("a Member sees the sync, and no buttons to fix it", async ({ page, grooverr, isMobile }) => {
  await page.route("**/grooverr.v1.UserService/GetUser", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), role: "MEMBER" } });
  });
  const pack = await openPack(page, grooverr, { ...AMBER, ...DRIFT });
  await expect(pack).toContainText("1 of 2 songs out of sync");
  await expect(pack.getByRole("button")).toHaveCount(0);
  const song = await openSong(page, "Amber Tide", isMobile);
  await expect(song).toContainText("Details");
  await expect(song.getByRole("button")).toHaveCount(0);
});

test("find the songs that are out of sync", async ({ page, grooverr }) => {
  await openPack(page, grooverr, { ...AMBER, ...DRIFT });
  await page.getByRole("button", { name: "Filters" }).click();
  await page.getByRole("button", { name: "Sync", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "Out of sync" }).click();
  const songs = page.getByRole("table", { name: "Songs", exact: true });
  await expect(songs.getByRole("button", { name: "Amber Tide" })).toBeVisible();
  await expect(songs.getByRole("button", { name: "Drift Protocol" })).toHaveCount(0);
});

test("AC-60: find songs by the format and the bitrate of their music", async ({ page, grooverr }) => {
  const silent = Object.entries(files("Silent Pier", "0.000", 9, silentMp3()));
  const named = silent.map(([path, file]) =>
    path.endsWith(".sm")
      ? [path, Buffer.from(file.toString().replace("song.wav", "song.mp3"))]
      : [path.replace(".wav", ".mp3"), file],
  );
  await openPack(page, grooverr, { ...DRIFT, ...Object.fromEntries(named) });
  await page.getByRole("button", { name: "Filters" }).click();
  await page.getByRole("button", { name: "Music", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "MP3" }).click();
  const songs = page.getByRole("table", { name: "Songs", exact: true });
  await expect(songs.getByRole("button", { name: "Silent Pier" })).toBeVisible();
  await expect(songs.getByRole("button", { name: "Drift Protocol" })).toHaveCount(0);
  await expect(page.getByRole("tab", { name: "Charts" })).toHaveCount(0);

  const row = songs.getByRole("row").filter({ hasText: "Silent Pier" });
  await expect(row).not.toContainText("128");
  await songs.getByRole("button", { name: "Columns" }).click();
  const menu = page.getByRole("dialog", { name: "Columns" });
  await menu.getByRole("switch", { name: "Music" }).click();
  await menu.getByRole("switch", { name: "Bitrate" }).click();
  await page.keyboard.press("Escape");
  await expect(row).toContainText(/MP3.*128/);

  await page.goto("/library?bitrate=256");
  await expect(songs.getByRole("button", { name: "Drift Protocol" })).toBeVisible();
  await expect(songs.getByRole("button", { name: "Silent Pier" })).toHaveCount(0);
});

test("AC-61: find songs by the format of their simfile, also those that the game cannot read", async ({
  page,
  grooverr,
}) => {
  const old = { [`${FOLDER}/Old Song/song.dwi`]: Buffer.from("#TITLE:Old Song;#BPM:120;#SINGLE:BASIC:1:8000;") };
  await openPack(page, grooverr, { ...DRIFT, ...old });
  await page.getByRole("button", { name: "Filters" }).click();
  await page.getByRole("button", { name: "Simfile", exact: true }).click();
  await page.getByRole("menuitemradio", { name: "DWI" }).click();
  const songs = page.getByRole("table", { name: "Songs", exact: true });
  const row = songs.getByRole("row").filter({ hasText: "ConvertSong" });
  await expect(row).toHaveCount(1);
  await expect(songs.getByRole("button", { name: "Drift Protocol" })).toHaveCount(0);

  await expect(row).not.toContainText("DWI");
  await songs.getByRole("button", { name: "Columns" }).click();
  await page.getByRole("dialog", { name: "Columns" }).getByRole("switch", { name: "Simfile" }).click();
  await page.keyboard.press("Escape");
  await expect(row).toContainText("DWI");

  await page.goto("/library?simfile=sm");
  await expect(songs.getByRole("button", { name: "Drift Protocol" })).toBeVisible();
  await expect(row).toHaveCount(0);
});

test("AC-53: an Admin turns the check off and on", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/settings/library");
  await logIn(page);
  const check = page.getByRole("switch", { name: "Check if songs are in sync" });
  await expect(check).toBeChecked();
  await check.click();
  await expect(check).not.toBeChecked();
  await expect(page.getByText("Off. What was found before stays.")).toBeVisible();
  await grooverr.addFiles(AMBER);
  await expect.poll(async () => (await listSongs(grooverr)).length, { timeout: 15_000 }).toBe(1);
  await page.reload();
  await expect(check).not.toBeChecked();
  expect((await listSongs(grooverr))[0]?.syncMeasurement).toBeUndefined();

  await check.click();
  await expect(check).toBeChecked();
  await expect
    .poll(async () => (await listSongs(grooverr))[0]?.syncMeasurement !== undefined, { timeout: 15_000 })
    .toBe(true);
});
