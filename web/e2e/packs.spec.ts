import { expect, type Page } from "@playwright/test";

import { type Grooverr, logIn, PASSWORD, test } from "./server.ts";

test.use({
  songs: {
    list: [
      { title: "Neon Harbor", artist: "Kite Parade", easy: 3, hard: 9, pack: "Late Pack" },
      { title: "Paper Comet", artist: "Ida Volt", easy: 5, hard: 10, pack: "Late Pack" },
      { title: "Glass Runner", artist: "The Low Tides", easy: 4, hard: 12, pack: "Early Pack" },
    ],
  },
});

const packsOf = (page: Page) => page.getByRole("table", { name: "Packs" });
const heartOn = (page: Page, pack: string) => packsOf(page).getByRole("button", { name: `Heart on ${pack}` });

async function names({ call }: Grooverr, method: string, request: object): Promise<string[]> {
  const { results } = await call(method, request);
  return Array.isArray(results) ? results.map(({ displayName }) => String(displayName)) : [];
}

test("players AC-25: a heart on a pack is set, found and taken back", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const withHeart = () => names(grooverr, "PackService/ListPacks", { filter: 'favorited_by("players/me")' });
  await page.goto("/library");
  await logIn(page);
  await heartOn(page, "Late Pack").click();
  await expect(heartOn(page, "Late Pack")).toHaveAttribute("aria-pressed", "true");
  await expect.poll(withHeart).toEqual(["Late Pack"]);

  await page.goto("/library?show=packs");
  await expect(heartOn(page, "Early Pack")).toBeVisible();
  await page.goto("/library?show=packs&heart=true");
  await expect(heartOn(page, "Late Pack")).toBeVisible();
  await expect(heartOn(page, "Early Pack")).toBeHidden();
  await heartOn(page, "Late Pack").click();
  await expect(page.getByText("No packs", { exact: true })).toBeVisible();
  await expect.poll(withHeart).toEqual([]);
});

test("library AC-62: an Admin deletes a pack after a question, and sees why if it fails", async ({
  page,
  grooverr,
}) => {
  await grooverr.setUp();
  const { results } = await grooverr.call("SongService/ListSongs", { parent: "packs/-" });
  const song = Array.isArray(results) && results.find(({ displayName }) => displayName === "Neon Harbor").path;
  const sections = [{ entries: [{ song }] }];
  await grooverr.call("PlaylistService/CreatePlaylist", { playlist: { displayName: "Warm-up", sections } });
  const packs = () => names(grooverr, "PackService/ListPacks", {});

  await page.goto("/library");
  await logIn(page);
  await packsOf(page).getByRole("button", { name: "Late Pack", exact: true }).click();
  const ask = async () => {
    await page.getByRole("button", { name: "Menu of Late Pack" }).click();
    await page.getByRole("menuitem", { name: "Delete…" }).click();
  };
  await ask();
  const dialog = page.getByRole("dialog", { name: "Delete Late Pack?" });
  await expect(dialog).toContainText("The pack with 2 songs and all files in its folder go away");
  await expect(dialog).toContainText("1 of the songs is on a playlist or in a course.");
  await dialog.getByRole("button", { name: "Keep it" }).click();
  await expect(dialog).toBeHidden();
  expect(await packs()).toEqual(["Early Pack", "Late Pack"]);

  const method = "**/grooverr.v1.PackService/DeletePack";
  await page.route(method, (route) =>
    route.fulfill({ status: 400, json: { code: "failed_precondition", message: "The packs cannot be written." } }),
  );
  await ask();
  await dialog.getByRole("button", { name: "Delete the pack" }).click();
  await expect(dialog.getByRole("alert")).toContainText("The packs cannot be written.");
  await page.unroute(method);
  await dialog.getByRole("button", { name: "Delete the pack" }).click();
  await expect(dialog).toBeHidden();
  await expect(packsOf(page).getByRole("button", { name: "Early Pack", exact: true })).toBeVisible();
  await expect(packsOf(page).getByRole("button", { name: "Late Pack", exact: true })).toBeHidden();
  await expect(page.getByRole("alert")).toBeHidden();
  expect(await packs()).toEqual(["Early Pack"]);
  await page.goto("/picks");
  await page.getByRole("link", { name: "Warm-up" }).click();
  await expect(page.getByText("(not in the library)")).toBeVisible();
});

test("library AC-63: an Admin deletes one song, and the others of its pack stay", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library?show=songs&q=comet");
  await logIn(page);
  await page.getByRole("table", { name: "Songs" }).getByRole("button", { name: "Paper Comet" }).click();
  await page.getByRole("button", { name: "Menu of Paper Comet" }).click();
  await page.getByRole("menuitem", { name: "Delete…" }).click();
  const dialog = page.getByRole("dialog", { name: "Delete Paper Comet?" });
  await expect(dialog).toContainText("The files of the song go away");
  await dialog.getByRole("button", { name: "Delete the song" }).click();
  await expect(page.getByRole("region", { name: "Paper Comet" })).toBeHidden();
  await expect(page.getByText("No songs", { exact: true })).toBeVisible();
  await expect
    .poll(() => names(grooverr, "SongService/ListSongs", { parent: "packs/-" }))
    .toEqual(["Glass Runner", "Neon Harbor"]);
});

test("library AC-64: an Editor cannot delete, and a Member cannot change anything", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await grooverr.call("UserService/CreateUser", { id: "bob", user: { password: PASSWORD } });
  const become = (role: string) =>
    grooverr.call("UserService/UpdateUserAccess", { path: "users/bob/access", userAccess: { role } });
  await become("EDITOR");
  await page.goto("/library");
  await logIn(page, "bob");
  await packsOf(page).getByRole("button", { name: "Late Pack", exact: true }).click();
  await page.getByRole("button", { name: "Menu of Late Pack" }).click();
  await expect(page.getByRole("menuitem")).toHaveText(["Edit…"]);
  // Without a player, nobody knows whose heart it would be.
  await expect(heartOn(page, "Late Pack")).toHaveCount(0);

  await become("MEMBER");
  await page.reload();
  await expect(page.getByRole("table", { name: "Songs of Late Pack" })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Menu of / })).toHaveCount(0);
});

test("library AC-65, AC-66: a pack gets another name, series and year, and its originals back", async ({
  page,
  grooverr,
}) => {
  await grooverr.setUp();
  const late = async () => {
    const { results } = await grooverr.call("PackService/ListPacks", { filter: 'folder_name == "Late Pack"' });
    const { displayName, seriesDisplayName, year } = Array.isArray(results) ? results[0] : {};
    return [displayName, seriesDisplayName, year];
  };
  const before = await late();
  expect(before).toEqual(["Late Pack", "Late Series", undefined]);
  await page.goto("/library");
  await logIn(page);
  await packsOf(page).getByRole("button", { name: "Late Pack", exact: true }).click();
  const choose = async (pack: string, item: string) => {
    await page.getByRole("button", { name: `Menu of ${pack}` }).click();
    await page.getByRole("menuitem", { name: item }).click();
  };
  await choose("Late Pack", "Edit…");
  const dialog = page.getByRole("dialog", { name: "Edit Late Pack" });
  await expect(dialog.getByLabel("Series")).toHaveValue("Late Series");
  await dialog.getByLabel("Name").fill("Night Pack");
  await dialog.getByLabel("Series").fill("Early Series");
  await dialog.getByLabel("Year").fill("2019");

  const method = "**/grooverr.v1.PackService/UpdatePack";
  await page.route(method, (route) =>
    route.fulfill({ status: 400, json: { code: "failed_precondition", message: "The packs cannot be written." } }),
  );
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog.getByRole("alert")).toContainText("The packs cannot be written.");
  await page.unroute(method);
  await dialog.getByRole("button", { name: "Save" }).click();
  await expect(dialog).toBeHidden();
  await expect(packsOf(page).getByRole("button", { name: "Night Pack", exact: true })).toBeVisible();
  await expect(packsOf(page).getByRole("button", { name: "Late Series" })).toHaveCount(0);
  await expect(packsOf(page).getByText("Corrected", { exact: true })).toBeVisible();
  expect(await late()).toEqual(["Night Pack", "Early Series", 2019]);

  await choose("Night Pack", "Edit…");
  const again = page.getByRole("dialog", { name: "Edit Night Pack" });
  for (const field of ["Name", "Series", "Year"]) await again.getByLabel(field).fill("");
  await again.getByRole("button", { name: "Save" }).click();
  await expect(again).toBeHidden();
  expect(await late()).toEqual(["Late Pack", undefined, undefined]);

  await choose("Late Pack", "Restore originals…");
  await page.getByRole("dialog").getByRole("button", { name: "Restore", exact: true }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(packsOf(page).getByText("Corrected", { exact: true })).toHaveCount(0);
  expect(await late()).toEqual(before);
});

test("library AC-67, AC-68: the sizes lead to the largest pack, and the question says what it frees", async ({
  page,
  grooverr,
}) => {
  await grooverr.addFiles({ "packs/Early Pack/notes.bin": Buffer.alloc(5_000_000) });
  await grooverr.setUp();
  await page.goto("/settings/library");
  await logIn(page);
  const card = page.getByRole("region", { name: "Library" });
  await expect(card).toContainText(/2 packs · 3 songs · 5 MB · [\d.]+ [GMT]B free/, { timeout: 15_000 });
  await card.getByRole("link", { name: "5 MB" }).click();
  const rows = packsOf(page).getByRole("button", { name: /^(Early|Late) Pack$/ });
  await expect(rows).toHaveText(["Early Pack", "Late Pack"]);
  // In an order, the packs have no series between them.
  await expect(packsOf(page).getByText("Early Series")).toHaveCount(0);

  await rows.first().click();
  await page.getByRole("button", { name: "Menu of Early Pack" }).click();
  await page.getByRole("menuitem", { name: "Delete…" }).click();
  await expect(page.getByRole("dialog")).toContainText("This frees 5 MB.");
  await page.getByRole("button", { name: "Keep it" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await packsOf(page).getByRole("button", { name: /^Pack/ }).click();
  await expect(rows).toHaveText(["Early Pack", "Late Pack"]);
  await packsOf(page).getByRole("button", { name: /^Pack/ }).click();
  await expect(rows).toHaveText(["Late Pack", "Early Pack"]);
});

test("library AC-76: an Admin deletes the videos, and new downloads keep none", async ({ page, grooverr }) => {
  const folder = "packs/Late Pack/Neon Harbor";
  await grooverr.addFiles({ [`${folder}/bg.png`]: Buffer.from("."), [`${folder}/video.mp4`]: Buffer.alloc(5_000_000) });
  await grooverr.setUp();
  await page.goto("/settings/library");
  await logIn(page);
  const card = page.getByRole("region", { name: "Library" });
  await expect(card).toContainText("1 video is on the disk. It takes 5 MB.", { timeout: 15_000 });
  const keep = card.getByRole("switch", { name: "Keep videos of new downloads" });
  await expect(keep).toBeChecked();
  await keep.click();
  await expect(keep).not.toBeChecked();
  await expect(card).toContainText("1 video is on the disk.");

  await card.getByRole("button", { name: "Delete videos…" }).click();
  const question = page.getByRole("dialog", { name: "Delete 1 video?" });
  await expect(question).toContainText("This frees 5 MB.");
  await question.getByRole("button", { name: "Keep them" }).click();
  await expect(question).toBeHidden();
  await expect(card).toContainText("1 video is on the disk.");

  await card.getByRole("button", { name: "Delete videos…" }).click();
  await question.getByRole("button", { name: "Delete the videos" }).click();
  await expect(question).toBeHidden();
  await expect(card).not.toContainText("on the disk. It takes");
  await expect(keep).not.toBeChecked();
});

test("library AC-69: an almost full disk is a health issue that leads to the largest packs", async ({
  page,
  grooverr,
}) => {
  await grooverr.setUp();
  const message = "The disk of `/data/packs` has only 3.2 GB free.";
  const problem = { reason: "STORAGE_LOW", directory: "/data/packs", message };
  const results = [{ path: "health-issues/storage-low-1", resource: "library", problem }];
  await page.route("**/grooverr.v1.HealthIssueService/ListHealthIssues*", (route) =>
    route.fulfill({ json: { results, totalSize: 1 } }),
  );
  await page.goto("/settings/health");
  await logIn(page);
  const list = page.getByRole("list", { name: "To correct" });
  await expect(list).toContainText("The disk is almost full");
  await expect(list).toContainText(message);
  await list.getByRole("link", { name: "Largest packs" }).click();
  await expect(page).toHaveURL(/show=packs&sort=-size_bytes/);
  // Also on a phone, where no column has room.
  await expect(packsOf(page).getByText("<1 MB").filter({ visible: true }).first()).toBeVisible();
});
