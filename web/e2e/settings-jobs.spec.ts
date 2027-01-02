import { expect } from "@playwright/test";

import { logIn, SONG_FOLDER, test } from "./server.ts";

const time = (minutesAgo: number) => new Date(Date.now() - minutesAgo * 60_000).toISOString();

test("AC-44: a sign shows while the library is read, and goes away", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const job = { path: "jobs/900", type: "SONG_FOLDER_REFRESH", resource: SONG_FOLDER, createTime: time(2) };
  const old = { ...job, path: "jobs/800", state: "SUCCEEDED", endTime: time(1), newSongCount: 7, doneCount: 7 };
  let running: object[] = [{ ...job, state: "RUNNING", doneCount: 120, totalCount: 500 }];
  await page.route("**/grooverr.v1.JobService/ListJobs*", (route) => {
    const request = decodeURIComponent(route.request().url()) + (route.request().postData() ?? "");
    const results = request.includes("!=") ? [old] : running;
    return route.fulfill({ json: { results, totalSize: results.length } });
  });
  await page.goto("/library");
  await logIn(page);
  const sign = page.getByRole("button", { name: "Background work", exact: true });
  await sign.click();
  const panel = page.getByRole("dialog", { name: "Background work" });
  await expect(panel.getByRole("list", { name: "Now" })).toContainText("120 of 500 songs");
  await expect(panel.getByRole("list", { name: "Before" })).toContainText("7 songs new");

  // The panel stays until the person closes it.
  running = [];
  await expect(panel).toContainText("All is done.");
  await page.keyboard.press("Escape");
  await expect(sign).toBeHidden();
});

test("the page has what Grooverr did by itself, and what somebody asked for", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await grooverr.call("SongFolderService/RefreshSongFolder", { path: SONG_FOLDER });
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: "alice" }).click();
  await page.getByRole("menuitem", { name: "Background work" }).click();
  const lines = page.getByRole("list", { name: "Background work" }).getByRole("listitem");
  await expect(lines.filter({ hasText: "Checked the sync of songs" })).toContainText("3 songs");
  const reads = lines.filter({ hasText: "Read the library" });
  await expect(reads).toHaveCount(2);
  await expect(reads.nth(0)).toContainText("Read the library because somebody asked");
  await expect(reads.nth(0)).toContainText("Nothing new");
  await expect(reads.nth(1)).toContainText("3 songs new");
});
