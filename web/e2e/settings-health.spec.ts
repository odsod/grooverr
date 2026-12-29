import { expect } from "@playwright/test";

import { logIn, test } from "./server.ts";

const issue = (id: string, resource: string, problem: object) => ({ path: `health-issues/${id}`, resource, problem });

test("all is well, until something must be corrected", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/settings/health");
  await logIn(page);
  await expect(page.getByText("All is well")).toBeVisible();
  await expect(page.getByText("Something is wrong")).toBeHidden();

  const results = [
    issue("a", "indexers/zenius-i-vanisher", { reason: "INDEXER_CHANGED", message: "The site has a new page." }),
    issue("b", "packs/made-up", {
      reason: "SONGS_IGNORED",
      message: "One song is too deep.",
      directory: "/packs/Deep Pack",
    }),
  ];
  await page.route("**/grooverr.v1.HealthIssueService/ListHealthIssues", (route) =>
    route.fulfill({ json: { results, totalSize: 2 } }),
  );
  await page.reload();
  const list = page.getByRole("list", { name: "To correct" });
  await expect(list).toContainText("The site has a new page.");
  await expect(page.getByRole("list", { name: "Good to know" })).toContainText(
    "The game leaves out songs of Deep Pack",
  );
  // Only what must be corrected counts for the sign.
  await page.getByRole("button", { name: "alice Something is wrong" }).click();
  await expect(page.getByRole("menuitem", { name: "Health 1" })).toBeVisible();
  await page.keyboard.press("Escape");
  await list.getByRole("link", { name: "Sites" }).click();
  await expect(page.getByRole("heading", { name: "Sites" })).toBeVisible();
});

test("see who changed what", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await grooverr.call("PlaylistService/CreatePlaylist", { playlist: { displayName: "Warm-up" } });
  await grooverr.call("UserService/CreateUser", { id: "bob", user: { displayName: "Bob" } });
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: "alice" }).click();
  await page.getByRole("menuitem", { name: "Activity" }).click();
  const lines = page.getByRole("list", { name: "Activity" }).getByRole("listitem");
  await expect(lines.first()).toContainText("alice added the person Bob");
  await expect(lines.nth(1)).toContainText("alice added the playlist Warm-up");
  await expect(lines.filter({ hasText: "login" })).toHaveCount(0);
  await page.getByRole("button", { name: "Everybody" }).click();
  await page.getByRole("menuitemradio", { name: "Bob" }).click();
  await expect(page.getByText("Nothing yet")).toBeVisible();
});
