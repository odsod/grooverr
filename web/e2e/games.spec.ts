import { expect, type Page, type Request } from "@playwright/test";

import { type Grooverr, logIn, SLOW_TIDE, test } from "./server.ts";
import { makeUpSites, zipOf } from "./sites.ts";

const PROFILE = (name: string, guid: string) =>
  Buffer.from(`[userprofile]\nDisplayName=${name}\nPlayerInitials=\nGuid=${guid}\n`);

/** One more game with a player, and a song folder in it. */
const SECOND = {
  "deadsync-dev/save/profiles/one/profile.ini": PROFILE("Ally", "0a0a0a0a-0000-4000-8000-000000000001"),
  "deadsync-dev/songs/Dev Pack/Slow Tide/song.sm": Buffer.from(SLOW_TIDE),
};

/** One of ITGmania, where Grooverr changes nothing. */
const ITGMANIA = {
  "itgmania/Save/LocalProfiles/00000000/Editable.ini": Buffer.from("[Editable]\nDisplayName=Cleo\n"),
  "itgmania/Save/LocalProfiles/00000000/Stats.xml": Buffer.from(
    "<Stats>\n<GeneralData>\n<DisplayName>Cleo</DisplayName>\n<Guid>0123456789abcdef</Guid>\n</GeneralData>\n</Stats>\n",
  ),
};

const isCreate = (request: Request) => request.url().endsWith("/CreateDownload");

async function open(page: Page, path: string) {
  await page.goto(path);
  await logIn(page);
}

const addPlaylist = ({ call }: Grooverr) =>
  call("PlaylistService/CreatePlaylist", { playlist: { displayName: "Warm up" } });

test("existing-library AC-13: with one game and one song folder, no page but Settings names them", async ({
  page,
  grooverr,
}) => {
  await grooverr.setUp();
  await addPlaylist(grooverr);
  await open(page, "/library");
  const words = /song folder|\bin the game\b|\bsources?\b/i;
  await page.getByRole("button", { name: "Made-up Pack", exact: true }).click();
  await expect(page.getByRole("region", { name: "Sync" })).toBeVisible();
  await expect(page.getByRole("main")).not.toContainText(words);
  await page.goto("/library?show=packs");
  await expect(page.getByRole("toolbar", { name: "Filters" })).toBeVisible();
  await expect(page.getByRole("main")).not.toContainText(words);
  await page.goto("/picks");
  await expect(page.getByRole("link", { name: "Warm up" })).toHaveText(/^Warm up\s*0 songs$/);
  await page.getByRole("button", { name: "New" }).click();
  await page.getByRole("menuitem", { name: "Playlist", exact: true }).click();
  await expect(page.getByLabel("Name of the new playlist")).toBeVisible();
  await expect(page.getByLabel("In the game")).toBeHidden();
  await page.goto("/scores");
  await expect(page.getByText("No plays yet")).toBeVisible();
  await expect(page.getByRole("button", { name: "All sources" })).toBeHidden();
});

test("existing-library AC-13: with two, each pack and list says which one it is in", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await addPlaylist(grooverr);
  await grooverr.addFiles(SECOND);
  await open(page, "/settings/library");

  await page.getByRole("button", { name: "Add a game" }).click();
  const dialog = page.getByRole("dialog");
  // The game is added first, and then its songs are offered.
  await dialog.getByRole("button", { name: /^Add DeadSync/ }).click();
  await expect(dialog).toContainText("It has songs of its own.");
  await dialog.getByRole("button", { name: /^Add deadsync-dev songs/i }).click();
  await expect(dialog.getByRole("list", { name: "Found" })).toBeHidden();
  await dialog.getByRole("button", { name: "Done" }).click();
  const second = page.getByRole("region", { name: "Games" }).getByRole("region").last();
  await second.getByRole("button", { name: /^More for/ }).click();
  await page.getByRole("menuitem", { name: "Edit…" }).click();
  await dialog.getByLabel("Name").fill("Dev");
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("region", { name: "Dev", exact: true })).toBeVisible();

  await page.goto("/picks");
  await expect(page.getByRole("link", { name: "Warm up" })).toHaveText(/^Warm up\s*Game · 0 songs$/);
  await page.getByRole("button", { name: "New" }).click();
  await page.getByRole("menuitem", { name: "Playlist", exact: true }).click();
  await page.getByLabel("Name of the new playlist").fill("For tests");
  await page.getByRole("checkbox", { name: "For everybody" }).check();
  await page.getByLabel("In the game").selectOption("Dev");
  await page.getByRole("button", { name: "Make the playlist" }).click();
  await expect(page.getByRole("heading", { name: "For tests" })).toBeVisible();
  await expect(page.getByRole("status").first()).toHaveText("Dev · 0 songs");

  await page.goto("/library?show=packs");
  await page.getByRole("button", { name: "Song folder" }).click();
  await page.getByRole("menuitemradio", { name: /deadsync-dev songs/i }).click();
  const packs = page.getByRole("table", { name: "Packs" });
  await expect(packs).not.toContainText("Made-up Pack");
  await packs.getByRole("button", { name: "Dev Pack", exact: true }).click();
  await expect(page.getByText(/In the song folder deadsync-dev songs/i)).toBeVisible();

  // Many songs at once go to the game that a person chooses, too.
  await page.getByRole("button", { name: "Select", exact: true }).click();
  await page.getByRole("checkbox", { name: "Select all" }).check();
  await page.getByRole("region", { name: "Selected" }).getByRole("button", { name: "Course" }).click();
  await dialog.getByRole("button", { name: "New course" }).click();
  await dialog.getByLabel("Name of the new course").fill("Tests");
  await dialog.getByLabel("In the game").selectOption("Dev");
  await dialog.getByRole("button", { name: "Choose the levels" }).click();
  await dialog.getByRole("button", { name: /^Add \d+ songs?$/ }).click();
  await expect(dialog.getByRole("button", { name: /^Tests/ })).toContainText("Dev · ");
});

test("discovery AC-41: with two song folders, a person chooses once where downloads go", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const sites = await makeUpSites(page, grooverr);
  sites.loseSongs();
  await open(page, "/discover");
  const choice = page.getByLabel("Download to");
  await expect(page.getByRole("button", { name: /^Get all songs of/ })).toBeVisible();
  await expect(choice).toBeHidden();
  const nas = await grooverr.call("SongFolderService/CreateSongFolder", {
    songFolder: { directory: await folderOf(grooverr, "nas"), displayName: "NAS" },
  });
  await page.reload();
  await expect(choice).not.toHaveValue(String(nas.path));
  const first = await choice.inputValue();
  await choice.selectOption("NAS");
  await page.reload();
  await expect(choice).toHaveValue(String(nas.path));

  // The rest of a pack goes to the songs that are there.
  const rest = page.waitForRequest(isCreate);
  await page
    .getByRole("button", { name: /^Get all songs of/ })
    .first()
    .click();
  expect((await rest).postDataJSON()).toMatchObject({ download: { songFolder: first } });

  await page.unrouteAll({ behavior: "wait" });
  await page.getByRole("button", { name: /^Downloads/ }).click();
  const panel = page.getByRole("dialog", { name: "Downloads" });
  const buffer = zipOf({ "Tide Pack/Slow Tide/song.sm": SLOW_TIDE });
  await panel.locator("input[type=file]").setInputFiles({ name: "tides.zip", mimeType: "application/zip", buffer });
  const line = panel.getByRole("listitem").filter({ hasText: "tides.zip" });
  await expect(line).toContainText("To NAS");
  await expect(line).toContainText("In library");
});

test("order, edit and take away a song folder", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await grooverr.addFiles({ "more/Next Pack/Slow Tide/song.sm": Buffer.from(SLOW_TIDE) });
  await open(page, "/settings/library");
  const folders = page.getByRole("region", { name: "Song folders" });
  await page.getByRole("button", { name: "Add a song folder" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Folder").fill("/nowhere/songs");
  await dialog.getByRole("button", { name: "Add", exact: true }).click();
  await expect(dialog.getByLabel("Folder")).toHaveAttribute("aria-invalid", "true");
  await dialog.getByRole("button", { name: "Add more" }).click();
  await expect(dialog).toBeHidden();
  const names = folders.getByRole("heading", { level: 3 });
  await expect(names).toHaveText(["Packs", "more"]);

  await folders.getByRole("button", { name: "More for more" }).click();
  await page.getByRole("menuitem", { name: "Move up" }).click();
  await expect(names).toHaveText(["more", "Packs"]);
  await folders.getByRole("button", { name: "More for more" }).click();
  await page.getByRole("menuitem", { name: "Take away…" }).click();
  await dialog.getByRole("button", { name: "Take it away" }).click();
  await expect(names).toHaveText(["Packs"]);
});

test("join two players who are one person, and separate them again", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await grooverr.addFiles(SECOND);
  await grooverr.call("GameService/CreateGame", {
    game: { type: "DEADSYNC", directory: await folderOf(grooverr, "deadsync-dev"), displayName: "Dev" },
  });
  await open(page, "/settings/people");
  const who = page.getByLabel("Who is Ally in Dev");
  await expect(who.getByRole("option", { selected: true })).toHaveText("Ally · Dev");
  await who.selectOption("Alice · Game");
  await expect(page.getByLabel("Player of alice").getByRole("option")).toHaveCount(3);
  await expect(who).toBeEnabled();
  await who.selectOption("Somebody else");
  await expect(who.getByRole("option", { selected: true })).toHaveText("Ally · Dev");
});

test("a game that Grooverr only reads says what it keeps, and offers nothing that fails", async ({
  page,
  grooverr,
}) => {
  await grooverr.setUp();
  await grooverr.addFiles(ITGMANIA);
  await grooverr.call("GameService/CreateGame", {
    game: { type: "ITGMANIA", directory: await folderOf(grooverr, "itgmania"), displayName: "Cabinet" },
  });
  await open(page, "/settings/library");
  const game = page.getByRole("region", { name: "Cabinet" });
  await expect(game).toContainText("ITGmania · 1 player · Read-only");
  await expect(game).toContainText("DisableUploadDir=0");

  await page.goto("/settings/people");
  await page.getByLabel("Player of alice").selectOption("Cleo");
  await expect(page.getByLabel("Player of alice")).toBeEnabled();
  await page.goto("/library");
  await page.getByRole("button", { name: "Made-up Pack", exact: true }).click();
  await expect(page.getByRole("region", { name: "Sync" })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Heart on/ })).toBeHidden();
  await page.goto("/picks");
  await page.getByRole("button", { name: "New" }).click();
  await expect(page.getByRole("menuitem", { name: "Playlist", exact: true })).toBeDisabled();
});

test("existing-library AC-18: with all read-only, no button fails", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await makeUpSites(page, grooverr);
  const { results } = await grooverr.call("PackService/ListPacks", {});
  const [pack] = Array.isArray(results) ? results : [];
  await grooverr.call("FavoriteService/CreateFavorite", {
    parent: "players/me",
    favorite: { pack: String(pack?.path) },
  });
  await addPlaylist(grooverr);
  // Only root can mount something as read-only, so the answers say it here. The system test has the real mount.
  await page.route(/List(Games|GameProfiles|SongFolders)$/, async (route) => {
    const response = await route.fetch();
    const answer: { results?: object[] } = await response.json();
    const closed = answer.results?.map((each) => ({ ...each, writable: false }));
    await route.fulfill({ response, json: { ...answer, results: closed } });
  });
  await open(page, "/settings/library");
  await expect(page.getByText("Grooverr changes nothing in what is read-only.")).toHaveCount(1);
  await expect(page.getByRole("region", { name: "Packs" })).toContainText("Read-only");

  await page.goto("/library");
  // What is there shows.
  await expect(page.getByRole("button", { name: "Heart on Made-up Pack" })).toBeDisabled();
  await expect(page.getByRole("link", { name: "Order series" })).toBeHidden();
  await page.getByRole("button", { name: "Made-up Pack", exact: true }).click();
  const sync = page.getByRole("region", { name: "Sync" });
  await expect(sync).toContainText(/\w/);
  await expect(sync.getByRole("button")).toBeHidden();
  await expect(page.getByRole("button", { name: "Menu of Made-up Pack" })).toBeHidden();
  await page.getByRole("button", { name: "Select", exact: true }).click();
  await expect(page.getByRole("region", { name: "Selected" }).getByRole("button")).toHaveAccessibleName(
    "Stop selecting",
  );
  await page.goto("/picks");
  await expect(page.getByRole("link", { name: "Warm up" })).toBeVisible();
  await expect(page.getByRole("button", { name: "New" })).toBeHidden();
  await page.getByRole("link", { name: "Warm up" }).click();
  await expect(page.getByText("No songs yet")).toBeVisible();
  await expect(page.getByRole("button", { name: "Edit" })).toBeHidden();
  await page.goto("/discover?show=packs");
  await expect(page.getByText("So each pack has a link to its site.")).toBeVisible();
  const found = page.getByRole("table", { name: "Packs" });
  await expect(found.locator("a[target=_blank]").first()).toHaveAccessibleName(/ on /);
  await expect(found.getByRole("button", { name: /^Get / })).toBeHidden();
});

/** The path of a folder in what Grooverr can see. */
async function folderOf({ call }: Grooverr, name: string): Promise<string> {
  const { dataDirectories } = await call("LibraryService/GetLibrary", { path: "library" });
  const [data] = Array.isArray(dataDirectories) ? dataDirectories : [];
  return `${String(data)}/${name}`;
}
