import { expect, type Page } from "@playwright/test";

import { logIn, PASSWORD, test } from "./server.ts";
import { makeUpSites } from "./sites.ts";

const openAccount = async (page: Page) => {
  await page.getByRole("button", { name: "alice" }).click();
  await page.getByRole("menuitem", { name: "Account" }).click();
};

test("change the name and the password, which ends all other logins", async ({ page, browser, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  await openAccount(page);
  await page.getByLabel("Name to show").fill("Alice R");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("button", { name: "Alice R" })).toBeVisible();
  await expect(page.getByText("Saved.")).toBeVisible();

  const phone = await browser.newContext();
  const other = await phone.newPage();
  await other.goto(`${grooverr.url}/library`);
  await logIn(other);
  await expect(other.getByRole("heading", { name: "Library" })).toBeVisible();
  await page.reload();
  const logins = page.getByRole("region", { name: "Logged in on" }).getByRole("listitem");
  // The browser, the other one, and the test itself.
  await expect(logins).toHaveCount(3);
  await expect(logins.first()).toContainText("This browser");
  // Two can have the same name.
  await expect(logins.getByRole("button", { name: /^Log out .+, since \d/ })).toHaveCount(2);

  await page.getByLabel("New password").fill("short");
  await page.getByRole("button", { name: "Change password" }).click();
  await expect(page.getByLabel("New password")).toHaveAttribute("aria-invalid", "true");
  await page.getByLabel("New password").fill("a new long password");
  await page.getByRole("button", { name: "Change password" }).click();
  await expect(page.getByText("Your password is changed.")).toBeVisible();
  await expect(logins).toHaveCount(1);
  await other.reload();
  await expect(other.getByLabel("Password")).toBeVisible();
  await phone.close();
});

test("discovery_ac38 a Member sees whose work Grooverr is made from, also a site that is off", async ({
  page,
  grooverr,
}) => {
  await grooverr.setUp();
  await grooverr.call("UserService/CreateUser", { id: "bo", user: { password: PASSWORD } });
  await grooverr.call("SiteService/UpdateSite", {
    path: "sites/itgdb",
    site: { enabled: false },
    updateMask: "enabled",
  });
  const { totalSize } = await grooverr.call("SiteService/ListSites", {});
  await page.goto("/settings/account");
  await logIn(page, "bo");

  const thanks = page.getByRole("region", { name: "Thanks" });
  const links = [
    { displayName: "DeadSync", pageUrl: "https://www.deadsync.dance" },
    { displayName: "Buy its author a coffee", pageUrl: "https://www.buymeacoffee.com/PerfectTaste" },
    { displayName: "ArrowCloud", pageUrl: "https://arrowcloud.dance/" },
    { displayName: "ITGdb", pageUrl: "https://itgdb.net/" },
  ];
  for (const { displayName, pageUrl } of links) {
    const link = thanks.getByRole("link", { name: displayName, exact: true });
    await expect(link).toHaveAttribute("href", pageUrl);
    await expect(link).toHaveAttribute("target", "_blank");
  }
  // The two of DeadSync, and one for each site.
  await expect(thanks.getByRole("link")).toHaveCount(2 + Number(totalSize));
  await thanks.scrollIntoViewIfNeeded();
  await expect(thanks).toBeInViewport();
});

test("make a key for an agent, use it, and delete it", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/settings/account");
  await logIn(page);
  await page.getByLabel("What uses it").fill("Laptop agent");
  await page.getByLabel("What it can do").selectOption("Editor");
  await page.getByRole("button", { name: "Make a key" }).click();
  const text = await page.getByLabel("The new key").inputValue();
  expect(text).toContain(`GROOVERR_URL=${grooverr.url}`);
  const key = /API_KEY=(\S+)/.exec(text)?.[1] ?? "";
  const status = async () => {
    const headers = { "Content-Type": "application/json", Authorization: `Bearer ${key}` };
    return (await fetch(`${grooverr.url}/grooverr.v1.PackService/ListPacks`, { method: "POST", headers, body: "{}" }))
      .status;
  };
  expect(await status()).toBe(200);
  await page.getByRole("button", { name: "Done" }).click();
  await expect(page.getByLabel("The new key")).toBeHidden();

  const keys = page.getByRole("list", { name: "Keys" });
  await expect(keys).toContainText("Laptop agentEditor");
  await keys.getByRole("button", { name: "Delete Laptop agent" }).click();
  await page.getByRole("button", { name: "Keep it" }).click();
  await expect(keys).toContainText("Laptop agent");
  await keys.getByRole("button", { name: "Delete Laptop agent" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Delete", exact: true }).click();
  await expect(keys).toBeHidden();
  expect(await status()).toBe(401);
});

test.describe("with a series that has a number", () => {
  test.use({
    songs: { list: [{ title: "Neon Harbor", artist: "Kite Parade", easy: 3, hard: 9, pack: "01 Early Pack" }] },
  });

  test("show the numbers of the series", async ({ page, grooverr }) => {
    await grooverr.setUp();
    await page.goto("/library");
    await logIn(page);
    await expect(page.getByRole("button", { name: /^Early Series/ })).toBeVisible();
    await openAccount(page);
    await page.getByRole("switch", { name: /^Numbers of series/ }).click();
    await page.getByRole("link", { name: "Library" }).click();
    await expect(page.getByRole("button", { name: /^1 Early Series/ })).toBeVisible();
    await page.reload();
    await expect(page.getByRole("button", { name: /^1 Early Series/ })).toBeVisible();
  });
});

test("who forgot the password sees at the login how to get a new one", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library");
  const command = page.getByText("grooverr reset-password alice");
  await expect(command).toBeHidden();
  await page.getByText("Forgot the password?").click();
  await expect(command).toBeVisible();
  await page.getByRole("link", { name: "The guide" }).click();
  await expect(page.getByText("docker compose exec grooverr grooverr reset-password alice")).toBeVisible();
});

test("link your player on a site, and take the link away", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await makeUpSites(page, grooverr);
  await page.goto("/settings/account");
  await logIn(page);
  await page.getByLabel("Name on ArrowCloud").fill("Kite");
  await page.getByRole("button", { name: "Find" }).click();
  const found = page.getByRole("list", { name: "Players on ArrowCloud" }).getByRole("listitem");
  // Two have this name, and the numbers and the page say who is who.
  await expect(found).toHaveCount(2);
  await expect(found.last()).toContainText("3 plays");
  await expect(found.first().getByRole("link")).toHaveAttribute("href", "https://example.com/kite-1");
  await found.first().getByRole("button", { name: "Link Kite" }).click();
  await expect(page.getByText("1,234 plays, the last on 28 Feb 2026")).toBeVisible();
  await expect(page.getByRole("button", { name: "Refresh" })).toBeEnabled();
  await page.getByRole("button", { name: "Unlink" }).click();
  await expect(page.getByLabel("Name on ArrowCloud")).toBeVisible();
});
