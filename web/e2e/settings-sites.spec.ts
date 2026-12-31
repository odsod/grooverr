import { expect, type Page } from "@playwright/test";

import { logIn, PASSWORD, test } from "./server.ts";

const openSites = async (page: Page, name: string) => {
  await page.getByRole("button", { name }).click();
  await page.getByRole("menuitem", { name: "Sites" }).click();
  await expect(page.getByRole("heading", { name: "Settings Sites" })).toBeVisible();
};

test("order the sites, and turn them off", async ({ page, grooverr }) => {
  await grooverr.setUp();
  const saved = async () => JSON.stringify(await grooverr.call("IndexerService/ListIndexers", {}));
  await page.goto("/library");
  await logIn(page);
  await openSites(page, "alice");
  const downloads = page.getByRole("list").filter({ has: page.getByRole("button", { name: /^Move/ }) });
  const names = downloads.getByRole("listitem").getByRole("heading");
  const [first = "", second = ""] = await names.allTextContents();

  // On a keyboard, as a person without a mouse does it.
  await page.getByRole("button", { name: `Move ${second}` }).focus();
  await page.keyboard.press("Space");
  await expect(async () => {
    await page.keyboard.press("ArrowUp");
    await expect(page.getByText(/^Now at line 1 of/)).toBeAttached({ timeout: 200 });
  }).toPass();
  await page.keyboard.press("Space");
  await expect(names.first()).toHaveText(second);
  await expect.poll(saved).toMatch(new RegExp(`"displayName":"${second}".*"displayName":"${first}"`));
  await page.reload();
  await expect(names.first()).toHaveText(second);

  for (const site of await page.getByRole("switch").all()) await site.click();
  await expect.poll(saved).not.toContain('"enabled":true');
  await page.getByRole("link", { name: "Discover" }).click();
  await expect(page.getByText("All sites are off")).toBeVisible();
});

test("test a site that fails and then works", async ({ page, grooverr }) => {
  await grooverr.setUp();
  let works = false;
  // The answers are made up, so that no test asks a site.
  const down = {
    state: "SUSPENDED",
    problems: [{ reason: "SITE_DOWN", message: "The site does not answer." }],
    retryTime: "2099-01-01T12:00:00Z",
  };
  const site = () => ({
    path: "indexers/a",
    displayName: "Step Harbor",
    siteUrl: "https://example.com",
    enabled: true,
    provides: ["RELEASES"],
    priority: 25,
    ...(works ? { state: "ACTIVE" } : down),
  });
  await page.route("**/grooverr.v1.IndexerService/ListIndexers", (route) =>
    route.fulfill({ json: { results: [site()], totalSize: 1 } }),
  );
  await page.route("**/grooverr.v1.IndexerService/TestIndexer", (route) => {
    works = true;
    return route.fulfill({ json: site() });
  });
  await page.goto("/settings/sites");
  await logIn(page);
  await expect(page.getByRole("alert")).toContainText("Step Harbor: The site does not answer.");
  await expect(page.getByRole("alert")).toContainText("Grooverr asks again");
  await page.getByRole("button", { name: "Test" }).click();
  await expect(page.getByText("It works.")).toBeVisible();
  await expect(page.getByRole("alert")).toBeHidden();
});

test("a Member sees the sites and cannot change them", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await grooverr.call("UserService/CreateUser", { id: "bo", user: { password: PASSWORD } });
  await page.goto("/settings/sites");
  await page.getByLabel("Name").fill("bo");
  await page.getByLabel("Password").fill(PASSWORD);
  await page.getByRole("button", { name: "Log in" }).click();
  await expect(page.getByText("Only an Admin can change this.")).toBeVisible();
  for (const site of await page.getByRole("switch").all()) await expect(site).toBeDisabled();
  await expect(page.getByRole("button", { name: /^Move/ }).first()).toBeDisabled();
});
