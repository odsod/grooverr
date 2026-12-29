import { expect } from "@playwright/test";

import { logIn, test } from "./server.ts";

test("add somebody with a player, change what they can do, and delete them", async ({ page, browser, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: "alice" }).click();
  await page.getByRole("menuitem", { name: "People" }).click();
  const people = page.getByRole("list", { name: "People" }).getByRole("listitem");
  await expect(people).toHaveCount(1);
  // Nobody takes their own rights away by mistake.
  await expect(page.getByLabel("Role of alice")).toBeDisabled();

  await page.getByLabel("Name to log in with").fill("bob");
  await page.getByLabel("Name to show").fill("Bob");
  await page.getByLabel("First password").fill("short");
  await page.getByRole("button", { name: "Add" }).click();
  await expect(page.getByLabel("First password")).toHaveAttribute("aria-invalid", "true");
  await page.getByLabel("First password").fill("a long password of bob");
  await page.getByRole("button", { name: "Add" }).click();
  await expect(people).toHaveCount(2);
  await expect(page.getByLabel("Player of Bob").getByRole("option", { selected: true })).toHaveText("Bob");
  await expect(page.getByLabel("Role of Bob").getByRole("option", { selected: true })).toHaveText("Member");

  const phone = await browser.newContext();
  const other = await phone.newPage();
  const enter = async (password: string) => {
    await other.goto(`${grooverr.url}/settings/people`);
    await other.getByLabel("Name").fill("bob");
    await other.getByLabel("Password").fill(password);
    await other.getByRole("button", { name: "Log in" }).click();
  };
  await enter("a long password of bob");
  await expect(other.getByText("Only for an Admin")).toBeVisible();
  await other.getByRole("button", { name: "Bob" }).click();
  await expect(other.getByRole("menuitem", { name: "Account" })).toBeVisible();
  await expect(other.getByRole("menuitem", { name: "People" })).toBeHidden();

  await page.getByRole("button", { name: "More for Bob" }).click();
  await page.getByRole("menuitem", { name: "New password" }).click();
  await page.getByRole("dialog").getByLabel("Password").fill("another long password");
  await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("dialog")).toBeHidden();
  await enter("another long password");
  await expect(other.getByText("Only for an Admin")).toBeVisible();

  await page.getByLabel("Role of Bob").selectOption("Admin");
  await expect.poll(async () => (await grooverr.call("UserService/GetUser", { path: "users/bob" })).role).toBe("ADMIN");
  await page.getByLabel("Player of Bob").selectOption("Does not dance");
  await expect
    .poll(async () => (await grooverr.call("UserService/GetUser", { path: "users/bob" })).player)
    .toBeUndefined();
  await other.reload();
  await expect(other.getByRole("list", { name: "People" })).toContainText("bob · you");
  await phone.close();

  await page.getByRole("button", { name: "More for Bob" }).click();
  await page.getByRole("menuitem", { name: "Delete" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Delete" }).click();
  await expect(people).toHaveCount(1);
  // The player stays, for who comes back.
  await expect(page.getByLabel("Player of alice").getByRole("option", { name: "Bob" })).toBeAttached();
});
