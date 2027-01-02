import { expect, type Page } from "@playwright/test";

import { type Grooverr, PASSWORD, test } from "./server.ts";

const profile = (name: string, guid: string) =>
  Buffer.from(`[userprofile]\nDisplayName=${name}\nPlayerInitials=\nGuid=${guid}\n`);
const PROFILES = {
  "deadsync/save/profiles/one/profile.ini": profile("Ann", "0a0a0a0a-0000-4000-8000-000000000001"),
  "deadsync/save/profiles/two/profile.ini": profile("Bob", "0a0a0a0a-0000-4000-8000-000000000002"),
};

async function makeFirstUser(page: Page, { url }: Grooverr) {
  await page.goto(url);
  await page.getByLabel("Name").fill("alice");
  await page.getByLabel("Password").fill(PASSWORD);
  await page.getByRole("button", { name: "Start" }).click();
}

/** Puts a problem into the answers of Detect, as in a container without a mount or with the folder of another user. */
async function addProblem(page: Page, reason: string, message: string) {
  await page.route(/Service\/Detect(Games|SongFolders)/, async (route) => {
    const response = await route.fetch();
    const answer: object = await response.json();
    await route.fulfill({ response, json: { ...answer, problems: [{ reason, message }] } });
  });
}

const use = (page: Page) => page.getByRole("list", { name: "What to use" });

test("existing-library AC-3: one form, a list to confirm and a player lead to the songs", async ({
  page,
  grooverr,
}) => {
  await grooverr.addFiles({ ...PROFILES, "old/song packs/Old Pack/Old Song/song.sm": Buffer.from("#TITLE:Old Song;") });
  await makeFirstUser(page, grooverr);
  await expect(use(page).getByRole("listitem")).toHaveCount(3);
  await expect(use(page)).toContainText("DeadSync · 2 players");
  // What the person takes away is not added.
  await use(page).getByRole("listitem").filter({ hasText: "song packs" }).getByRole("checkbox").uncheck();
  await page.getByRole("button", { name: "Use this" }).click();

  await expect(page.getByRole("heading", { name: "Who are you?" })).toBeVisible();
  // Who stops here goes on here.
  await page.goto(`${grooverr.url}/library`);
  await page.getByRole("list", { name: "Players" }).getByRole("button", { name: "Ann" }).click();
  await expect(page).toHaveURL(/\/library$/);
  await expect(page.getByRole("status")).toHaveText("1 pack");
  await page.getByRole("link", { name: "Picks", exact: true }).click();
  await expect(page.getByRole("link", { name: "Hearts" })).toBeVisible();
});

test("somebody who is none of the players is asked one time", async ({ page, grooverr }) => {
  await grooverr.addFiles(PROFILES);
  await makeFirstUser(page, grooverr);
  await page.getByRole("button", { name: "Use this" }).click();
  await page.getByRole("button", { name: "None of them" }).click();
  await expect(page.getByRole("status")).toHaveText("1 pack");
  await page.reload();
  await expect(page.getByRole("status")).toHaveText("1 pack");
});

test("what was not added stays in the list with the reason", async ({ page, grooverr }) => {
  await grooverr.addFiles(PROFILES);
  await page.route("**/grooverr.v1.SongFolderService/CreateSongFolder", (route) =>
    route.fulfill({ status: 400, json: { code: "internal", message: "The disk is full." } }),
  );
  await makeFirstUser(page, grooverr);
  await page.getByRole("button", { name: "Use this" }).click();
  await expect(page.getByText("The disk is full.")).toBeVisible();
  await expect(use(page).getByRole("listitem")).toHaveCount(1);
  await page.unrouteAll();
  await page.getByRole("button", { name: "Use this" }).click();
  await expect(page.getByRole("heading", { name: "Who are you?" })).toBeVisible();
});

test.describe("without a game and songs", () => {
  test.use({ songs: { list: [] } });

  test("existing-library AC-17: an empty folder gets a new song folder", async ({ page, grooverr }) => {
    await makeFirstUser(page, grooverr);
    await expect(page.getByText("Nothing is there.")).toBeVisible();
    await expect(use(page).getByRole("checkbox", { name: "A new song folder" })).toBeChecked();
    await page.getByRole("button", { name: "Use this" }).click();
    await expect(page.getByText("The library has no packs yet.")).toBeVisible();
    await expect(page.getByLabel("Prompt for a coding agent")).toBeVisible();
  });

  test("existing-library AC-17: a folder with something else shows what is in it", async ({ page, grooverr }) => {
    await grooverr.addFiles({ "photos/cat.jpg": Buffer.from("") });
    await makeFirstUser(page, grooverr);
    await expect(page.getByRole("list", { name: "What is there" })).toContainText("/photos");
    // Perhaps it is the wrong folder, so nothing is proposed.
    await expect(use(page).getByRole("checkbox", { name: "A new song folder" })).not.toBeChecked();
    await expect(page.getByRole("button", { name: "Use this" })).toBeDisabled();

    await grooverr.addFiles(PROFILES);
    await page.getByRole("button", { name: "Look again" }).click();
    await expect(use(page)).toContainText("DeadSync · 2 players");
  });

  for (const [what, reason, message] of [
    ["no mount", "STORAGE_NOT_KEPT", "All in `/data` is lost with the container."],
    ["the folder of another user", "NOT_WRITABLE", "`/data` belongs to the user 1000, and Grooverr runs as 1001."],
  ] as const)
    test(`existing-library AC-17: ${what} says so, and offers no new folder`, async ({ page, grooverr }) => {
      await addProblem(page, reason, message);
      await makeFirstUser(page, grooverr);
      await expect(page.getByRole("alert")).toHaveText([message]);
      await expect(use(page)).toBeHidden();
      await expect(page.getByRole("button", { name: "Look again" })).toBeVisible();
    });
});
