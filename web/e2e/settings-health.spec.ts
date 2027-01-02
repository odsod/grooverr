import { expect } from "@playwright/test";

import { logIn, PASSWORD, test } from "./server.ts";

const issue = (id: string, resource: string, problem: object) => ({ path: `health-issues/${id}`, resource, problem });

test("AC-40: all is well, until an Admin must correct something", async ({ page, browser, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/settings/health");
  await logIn(page);
  await expect(page.getByText("All is well")).toBeVisible();
  await expect(page.getByRole("button", { name: /^Health/ })).toBeHidden();

  const results = [
    issue("a", "sites/etterna-online", { reason: "SITE_CHANGED", message: "The site has a new page." }),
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
  await page.getByRole("link", { name: "Library", exact: true }).click();
  await page.getByRole("button", { name: "Health, 1 to correct" }).click();
  const panel = page.getByRole("dialog", { name: "Health" });
  await expect(panel).toContainText("The site has a new page.");
  await expect(panel).not.toContainText("Deep Pack");

  // A Member cannot correct it.
  await grooverr.call("UserService/CreateUser", { id: "bob", user: { password: PASSWORD } });
  const other = await (await browser.newContext()).newPage();
  const asked = other.waitForResponse("**/grooverr.v1.DownloadService/ListDownloads*");
  await other.goto(`${grooverr.url}/library`);
  await logIn(other, "bob");
  await asked;
  await expect(other.getByRole("button", { name: "Downloads", exact: true })).toBeVisible();
  await expect(other.getByRole("button", { name: /^Health/ })).toBeHidden();

  await panel.getByRole("link", { name: "Sites" }).click();
  await expect(panel).toBeHidden();
  await expect(page.getByRole("heading", { name: "Sites" })).toBeVisible();
});

test("a player who is gone from a site leads to the person who has the link", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const gone = { reason: "SITE_PROFILE_MISSING", message: "Kite is not there any more." };
  const results = [issue("a", "sites/arrowcloud/profiles/kite-1", gone)];
  await page.route("**/grooverr.v1.HealthIssueService/ListHealthIssues", (route) =>
    route.fulfill({ json: { results, totalSize: 1 } }),
  );
  let siteProfiles: string[] = [];
  await page.route("**/grooverr.v1.PlayerService/GetPlayer", (route) =>
    route.fulfill({ json: { path: "players/alice", displayName: "Alice", siteProfiles } }),
  );
  await page.goto("/settings/health");
  await logIn(page);
  const main = page.getByRole("main");
  await expect(main.getByRole("link", { name: "People" })).toBeVisible();
  siteProfiles = ["sites/arrowcloud/profiles/kite-1"];
  await page.reload();
  await expect(main.getByRole("link", { name: "Account" })).toBeVisible();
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
