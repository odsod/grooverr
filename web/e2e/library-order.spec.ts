import { expect } from "@playwright/test";

import { logIn, test } from "./server.ts";

const song = (pack: string) => ({ title: `Song of ${pack}`, artist: "Kite Parade", easy: 3, hard: 9, pack });

test.use({ songs: { list: [song("Amber Pack"), song("Blue Pack"), song("Coral Pack")] } });

test("put the series in an order", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  const headings = page.getByRole("heading", { level: 2 });
  await expect(headings).toHaveText([/^Amber Series/, /^Blue Series/, /^Coral Series/]);
  await page.getByRole("link", { name: "Order series" }).click();
  const save = page.getByRole("button", { name: "Save" });
  await expect(page.getByText("The game has this order.")).toBeVisible();
  await expect(save).toBeDisabled();

  await page.getByRole("button", { name: "Add Coral Series" }).click();
  await page.getByRole("button", { name: "Add Amber Series" }).click();
  await expect(page.getByText("Save changes 2 packs.")).toBeVisible();
  const ordered = page.getByRole("region", { name: "First, in this order" }).getByRole("listitem");
  await expect(ordered).toHaveText([/^Coral Series/, /^Amber Series/]);
  await save.click();
  await expect(page.getByText("Saved.")).toBeVisible();
  await page.reload();
  await expect(ordered).toHaveText([/^Coral Series/, /^Amber Series/]);

  // With the keyboard, and then not after all.
  const handle = page.getByRole("button", { name: "Move Amber Series", exact: true });
  await handle.press("Space");
  await expect(page.getByText("Now at line 2 of 2")).toBeAttached();
  // A key does nothing until the line has measured where it is.
  await expect(async () => {
    await handle.press("ArrowUp");
    await expect(page.getByText("Now at line 1 of 2")).toBeAttached({ timeout: 200 });
  }).toPass();
  await handle.press("Space");
  await expect(ordered).toHaveText([/^Amber Series/, /^Coral Series/]);
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(ordered).toHaveText([/^Coral Series/, /^Amber Series/]);

  await page.getByRole("button", { name: "Remove Coral Series" }).click();
  await save.click();
  await expect(page.getByText("Saved.")).toBeVisible();
  await page.getByRole("main").getByRole("link", { name: "Library" }).click();
  await expect(headings).toHaveText([/^Amber Series/, /^Blue Series/, /^Coral Series/]);
});

test("a problem is there before the order is saved", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.route("**/grooverr.v1.SeriesService/OrderSeries", (route) =>
    route.fulfill({
      status: 400,
      json: { code: "failed_precondition", message: "The folder `/packs/Blue Pack` cannot be written." },
    }),
  );
  await page.goto("/library/order");
  await logIn(page);
  await expect(page.getByRole("alert")).toContainText("Blue Pack");
  await expect(page.getByText("The game has this order.")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Save" })).toBeDisabled();
});

test("a Member cannot change the order", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.route("**/grooverr.v1.UserService/GetUser", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), role: "MEMBER" } });
  });
  await page.goto("/library");
  await logIn(page);
  await expect(page.getByRole("heading", { level: 2 }).first()).toBeVisible();
  await expect(page.getByRole("link", { name: "Order series" })).toHaveCount(0);
  await page.goto("/library/order");
  await expect(page.getByText("Only an Editor can change the order")).toBeVisible();
});
