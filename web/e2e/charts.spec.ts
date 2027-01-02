import { expect, type Page } from "@playwright/test";

import { logIn, PASSWORD, SLOW_TIDE, test } from "./server.ts";

/** The browser refuses what `Content-Security-Policy` does not allow, and says it only in its console. */
test.beforeEach(({ page }) => {
  page.on("console", (message) => expect(message.text()).not.toContain("Content Security Policy"));
});

const openMenu = (page: Page) => page.getByRole("banner").getByRole("button", { name: "alice" }).click();

/** Without the heading. */
const charts = (page: Page) =>
  page.getByRole("table", { name: "Charts" }).getByRole("rowgroup").last().getByRole("row");

test("the first person makes the first user in one form, and gets to the songs", async ({ page, grooverr }) => {
  await page.goto(grooverr.url);
  await expect(page.getByRole("heading", { name: "Welcome" })).toBeVisible();
  await page.getByLabel("Name").fill("alice");
  await page.getByLabel("Password").fill("short");
  await page.getByRole("button", { name: "Start" }).click();
  await expect(page.getByLabel("Password")).toHaveAttribute("aria-invalid", "true");
  await page.getByLabel("Password").fill(PASSWORD);
  await page.getByRole("button", { name: "Start" }).click();
  // What Grooverr found, and no more questions, because there is no game.
  await page.getByRole("button", { name: "Use this" }).click();
  await expect(page).toHaveURL(/\/library$/);
  await openMenu(page);
  await expect(page.getByText("Admin", { exact: true })).toBeVisible();
});

test("if the first login fails, the login takes the place of the form for the first user", async ({
  page,
  grooverr,
}) => {
  const login = "**/grooverr.v1.SessionService/CreateSession";
  await page.route(login, (route) => route.abort());
  await page.goto(grooverr.url);
  // A phone adds a space after a word.
  await page.getByLabel("Name").fill("alice ");
  await page.getByLabel("Password").fill(PASSWORD);
  await page.getByRole("button", { name: "Start" }).click();
  await expect(page.getByRole("heading", { name: "Log in" })).toBeVisible();
  await page.unroute(login);
  await logIn(page, "alice ");
  await expect(page).toHaveURL(/\/setup$/);
});

test("a login leads to the page that was asked for", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library?show=charts&min=9");
  await expect(page).toHaveURL(/\/login/);
  await page.getByLabel("Name").fill("alice");
  await page.getByLabel("Password").fill("wrong horse");
  await page.getByRole("button", { name: "Log in" }).click();
  await expect(page.getByRole("alert")).toContainText("The name or the password is wrong");
  await logIn(page);
  await expect(page).toHaveURL(/\/library\?/);
  await expect(charts(page)).toHaveCount(3);
});

test("a login does not lead to another site", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/login?next=https://example.com/");
  await logIn(page);
  await expect(page).toHaveURL(`${grooverr.url}/library`);
});

test("a logout in one tab ends the other tab too", async ({ page, context, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library?show=charts");
  await logIn(page);
  await expect(charts(page)).toHaveCount(6);
  const other = await context.newPage();
  await other.goto("/library?show=charts");
  await expect(charts(other)).toHaveCount(6);

  await openMenu(page);
  await page.getByRole("menuitem", { name: "Log out" }).click();
  await expect(page).toHaveURL(/\/login$/);
  await other.getByLabel("Search the library").fill("neon");
  await expect(other).toHaveURL(/\/login\?next=/);
});

test("a logout that fails says so", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library");
  await logIn(page);
  await page.route("**/grooverr.v1.SessionService/DeleteSession*", (route) => route.abort());
  await openMenu(page);
  await page.getByRole("menuitem", { name: "Log out" }).click();
  await expect(page.getByRole("alert")).toBeVisible();
  await expect(page).toHaveURL(/\/library/);
});

test("find a chart with the filter, and set a heart that the server keeps", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.goto("/library?show=charts");
  await logIn(page);
  await page.getByRole("toolbar", { name: "Filters" }).getByRole("button", { name: "Level" }).click();
  await page.getByRole("menuitemcheckbox", { name: "9", exact: true }).click();
  await page.getByRole("menuitemcheckbox", { name: "12", exact: true }).click();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "Level 9–12" })).toBeVisible();
  await page.getByLabel("Search the library").fill("glass");
  await expect(charts(page)).toHaveCount(1);
  await page.getByRole("button", { name: "Heart on Glass Runner" }).click();
  await expect(page.getByRole("button", { name: "Heart on Glass Runner" })).toHaveAttribute("aria-pressed", "true");
  const count = async () => (await grooverr.call("FavoriteService/ListFavorites", { parent: "players/me" })).totalSize;
  await expect.poll(count).toBe(1);
  await page.reload();
  await expect(page.getByRole("button", { name: "Heart on Glass Runner" })).toHaveAttribute("aria-pressed", "true");
});

test("the keyboard moves in the list, opens a chart and sets a heart", async ({ page, grooverr, isMobile }) => {
  test.skip(isMobile, "a phone has no keyboard");
  await grooverr.setUp();
  await page.goto("/library?show=charts");
  await logIn(page);
  await expect(charts(page)).toHaveCount(6);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("j");
  await expect(page.getByRole("region", { name: "Glass Runner" })).toBeVisible();
  await page.keyboard.press("f");
  const heart = page.getByRole("button", { name: "Heart on this chart" });
  await expect(heart).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("f");
  await expect(heart).toHaveAttribute("aria-pressed", "false");
  await page.keyboard.press("/");
  await page.keyboard.type("jk");
  await expect(page.getByLabel("Search the library")).toHaveValue("jk");
  await page.keyboard.press("?");
});

test.describe("a long list", () => {
  const songs = Array.from({ length: 600 }, (_, index) => {
    const title = `Song ${String(index).padStart(3, "0")}`;
    return { title, artist: "Tester", easy: 3, hard: 9 };
  });
  test.use({ songs: { list: songs } });

  test("has only what shows in the page, and loads the rest on the way", async ({ page, grooverr }) => {
    await grooverr.setUp();
    await page.goto("/library?show=charts");
    await logIn(page);
    await expect(page.getByRole("tab", { name: "Charts 1,200" })).toBeVisible();
    await page.getByTestId("charts").evaluate((list) => list.scrollTo(0, list.scrollHeight));
    await expect(page.getByText("Song 599").last()).toBeVisible();
    expect(await charts(page).count()).toBeLessThan(60);
  });
});

test("the server gives the files of the page, and leaves the API alone", async ({ request, grooverr: _grooverr }) => {
  const page = await request.get("/library?show=charts&min=9");
  expect(page.headers()).toMatchObject({ "content-type": "text/html; charset=utf-8", "cache-control": "no-cache" });
  const again = await request.get("/", { headers: { "If-None-Match": page.headers().etag ?? "" } });
  expect(again.status()).toBe(304);

  const script = /assets\/index-[^"]+\.js/.exec(await page.text())?.[0] ?? "no script";
  const headers = (await request.get(script)).headers();
  expect(headers).toMatchObject({ "content-encoding": "gzip", "cache-control": "public, max-age=31536000, immutable" });
  // An old page must not get HTML for a script that is gone.
  expect((await request.get("/assets/index-old.js")).status()).toBe(404);
  expect((await request.get("/grooverr.v1.UserService/NoSuchMethod")).headers()["content-type"]).not.toContain("html");
});

test("a page that found no server works again with one press", async ({ page, grooverr }) => {
  await grooverr.setUp();
  await page.route("**/grooverr.v1.*/**", (route) => route.abort());
  await page.goto("/library?show=charts");
  await expect(page.getByRole("alert")).toContainText("Grooverr does not answer");
  await page.unrouteAll();
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByRole("button", { name: "Log in" })).toBeVisible();
});

test("AC-70: a song shows its copies in other packs, and a press opens one", async ({ page, grooverr, isMobile }) => {
  await grooverr.setUp();
  const more = SLOW_TIDE.replace(
    /#NOTES:[^]*/,
    (chart) => `${chart}${chart.replace("Hard:\n6:", "Challenge:\n11:").replace("1001", "1100")}`,
  );
  await grooverr.addFiles({
    "packs/Harbor Mix/Slow Tide/song.sm": Buffer.from(SLOW_TIDE),
    "packs/Reef Mix/Slow Tide/song.sm": Buffer.from(more),
  });
  await page.goto("/library?q=harbor+mix&show=charts");
  await logIn(page);
  await charts(page).filter({ hasText: "Slow Tide" }).click();
  const details = page.getByRole("region", { name: "Slow Tide" });
  // On a phone, the facts are folded.
  if (isMobile) await details.getByRole("button", { name: "More" }).click();
  const copies = details.getByRole("region", { name: "Copies in other packs" });
  await expect(copies.getByRole("button")).toHaveCount(1);
  await expect(copies.getByRole("button")).toHaveText(/Reef Mix.*Hard 6.*Challenge 11/);
  await copies.getByRole("button", { name: /Reef Mix/ }).click();
  // The same chart is open, now of the other pack.
  await expect(page).toHaveURL(/reef-mix/);
  await expect(details.getByRole("button", { name: "Hard 6" }).first()).toHaveAttribute("aria-current", "true");
  await expect(copies.getByRole("button")).toHaveText(/Harbor Mix/);

  await page.goto("/library?q=neon&show=charts");
  await charts(page).filter({ hasText: "Neon Harbor" }).first().click();
  const alone = page.getByRole("region", { name: "Neon Harbor" });
  if (isMobile) await alone.getByRole("button", { name: "More" }).click();
  await expect(alone.getByText("Peak notes per second")).toBeVisible();
  await expect(alone.getByText("Copies in other packs")).toBeHidden();
});
