import { expect, type Page } from "@playwright/test";

import { logIn, test } from "./server.ts";

const headings = (page: Page) => page.getByRole("table", { name: "Charts" }).getByRole("columnheader");
const openMenu = (page: Page) => headings(page).getByRole("button", { name: "Columns" }).click();

test("AC-36: hide, show and move columns, and find them so after a reload", async ({ page, grooverr, isMobile }) => {
  await grooverr.setUp();
  await page.goto("/library?show=charts&sort=level");
  await logIn(page);
  const first = page.getByRole("table", { name: "Charts" }).getByRole("row").nth(1);
  await openMenu(page);
  const menu = page.getByRole("dialog", { name: "Columns" });
  await expect(menu.getByRole("button", { name: "Set back" })).toBeDisabled();
  await menu.getByRole("switch", { name: "Plays like" }).click();
  await menu.getByRole("switch", { name: "Steps" }).click();
  const shows = async () => {
    // A phone has no room for a column, so the line below the name has the same facts.
    if (isMobile) await expect(first).toContainText(/150\sBPM · average\s[\d.]+ · peak\s[\d.]+ · \d+\ssteps/);
    else
      await expect(headings(page)).toHaveText([
        /Level/,
        /Song/,
        /^Plays\s*$/,
        /BPM/,
        /Length/,
        /Average/,
        /Peak/,
        /Steps/,
        "",
      ]);
  };
  await shows();
  await page.reload();
  await shows();

  // The same with only the keyboard. The list behind the menu does not take the keys.
  await headings(page).getByRole("button", { name: "Columns" }).focus();
  await page.keyboard.press("Enter");
  await menu.getByRole("switch", { name: "Length" }).focus();
  await page.keyboard.press("Space");
  await menu.getByRole("button", { name: "Move Peak" }).focus();
  await page.keyboard.press("Space");
  await expect(page.getByText(/Now at line 6 of/)).toBeAttached();
  // The list takes the arrows only a moment after it says that the line is picked up, from a timer. No person is that quick.
  await page.evaluate(() => new Promise((resolve) => setTimeout(resolve)));
  for (const line of [5, 4, 3]) {
    await page.keyboard.press("ArrowUp");
    await expect(page.getByText(`Now at line ${line} of`)).toBeAttached();
  }
  await page.keyboard.press("Space");
  await expect(page).toHaveURL(/show=charts&sort=level$/);
  if (isMobile) await expect(first).toContainText(/peak\s[\d.]+ · 150\sBPM · average\s[\d.]+ · \d+\ssteps/);
  else await expect(headings(page)).toHaveText([/Level/, /Song/, /^Plays\s*$/, /Peak/, /BPM/, /Average/, /Steps/, ""]);

  await menu.getByRole("button", { name: "Set back" }).click();
  await page.keyboard.press("Escape");
  await expect(menu).toBeHidden();
  if (!isMobile)
    await expect(headings(page)).toHaveText([
      /Level/,
      /Song/,
      /Plays like/,
      /^Plays\s*$/,
      /BPM/,
      /Length/,
      /Average/,
      /Peak/,
      "",
    ]);
  else await expect(first).toContainText(/150\sBPM · average\s[\d.]+ · peak\s[\d.]+$/);
});

test("AC-37: nothing scrolls sideways on a small phone", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.setViewportSize({ width: 360, height: 740 });
  await page.goto("/library?show=charts");
  await logIn(page);
  await expect(page.getByRole("table", { name: "Charts" })).toContainText("150 BPM");
  for (const address of ["/library?show=charts", "/library?show=songs", "/library?q=pack", "/library"]) {
    await page.goto(address);
    await expect(page.getByRole("table").first()).toBeVisible();
    const tooWide = () =>
      page
        .getByRole("table")
        .evaluateAll((tables) => tables.filter((each) => each.scrollWidth > each.clientWidth).length);
    await expect.poll(tooWide).toBe(0);
  }
});

test("AC-39: a song shows the range of its charts, and a press on the bars opens it", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.setViewportSize({ width: 1900, height: 900 });
  await page.goto("/library?show=songs");
  await logIn(page);
  const song = page.getByRole("table", { name: "Songs" }).getByRole("row").nth(1);
  const average = song.getByRole("img", { name: /^Average: / });
  await expect(average).toHaveAccessibleName(/^Average: \w+ [\d.]+/);
  await average.click();
  await expect(page).toHaveURL(/chart=charts/);
  await expect(song).toHaveAttribute("aria-current", "true");
});
