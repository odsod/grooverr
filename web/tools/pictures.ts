// Pictures of all fixtures in both modes, to see what a change does to the look (web/AGENTS.md).
//
// `pnpm pictures before`, make the change, and `pnpm pictures after`. The second makes one sheet with all that differs.
import { spawn } from "node:child_process";
import { globSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { resolve } from "node:path";

import { chromium } from "@playwright/test";

const FOLDER = resolve(import.meta.dirname, "../../target/pictures");
const COSMOS = "http://localhost:9482/cosmos.fixtures.json";
type Fixture = { filePath: string; cleanPath: string[]; rendererUrl: string };

const run = process.argv[2];
if (run !== "before" && run !== "after") throw new Error("say `before` or `after`");

const cosmos = spawn("node_modules/.bin/cosmos", { stdio: "ignore" });
const browser = await chromium.launch();
try {
  const fixtures = await waitForFixtures();
  rmSync(`${FOLDER}/${run}`, { recursive: true, force: true });
  mkdirSync(`${FOLDER}/${run}`, { recursive: true });
  await Promise.all((["dark", "light"] as const).map((mode) => takePictures(fixtures, mode)));
  console.log(run === "before" ? `${fixtures.length} fixtures are in ${FOLDER}/before` : await makeSheet());
} finally {
  await browser.close();
  cosmos.kill();
}

async function waitForFixtures(): Promise<Fixture[]> {
  for (let tries = 0; tries < 100; tries += 1) {
    try {
      const answer: { fixtures: Fixture[] } = await (await fetch(COSMOS)).json();
      // The fixtures come from a second server, which starts later.
      if (answer.fixtures[0]) await fetch(answer.fixtures[0].rendererUrl);
      return answer.fixtures;
    } catch {
      await new Promise((done) => setTimeout(done, 100));
    }
  }
  throw new Error("Cosmos did not start");
}

async function takePictures(fixtures: Fixture[], colorScheme: "dark" | "light") {
  const page = await browser.newPage({ colorScheme, viewport: { width: 720, height: 360 }, reducedMotion: "reduce" });
  for (const { cleanPath, rendererUrl } of fixtures) {
    await page.goto(rendererUrl);
    await page.locator(".backdrop").first().waitFor();
    await page.evaluate(() => document.fonts.ready);
    const path = `${FOLDER}/${run}/${cleanPath.slice(1).join("-")}-${colorScheme}.png`;
    await page.screenshot({ path, fullPage: true, animations: "disabled", caret: "hide" });
  }
}

/** Shows each picture that is new, gone or different, as it was and as it is. */
async function makeSheet(): Promise<string> {
  const names = new Set(globSync("{before,after}/*.png", { cwd: FOLDER }).map((path) => path.replace(/^\w+\//, "")));
  const rows = [...names].toSorted().flatMap((name) => {
    const [before, after] = [picture("before", name), picture("after", name)];
    return before === after ? [] : [`<tr><th>${name}</th><td>${before}</td><td>${after}</td></tr>`];
  });
  if (rows.length === 0) return "Nothing looks different.";
  const page = await browser.newPage({ viewport: { width: 1700, height: 400 } });
  await page.setContent(`<table><tr><th></th><th>Before</th><th>After</th></tr>${rows.join("")}</table>`);
  await page.screenshot({ path: `${FOLDER}/sheet.png`, fullPage: true });
  return `${rows.length} pictures differ: ${FOLDER}/sheet.png`;
}

function picture(folder: string, name: string): string {
  try {
    return `<img src="data:image/png;base64,${readFileSync(`${FOLDER}/${folder}/${name}`, "base64")}">`;
  } catch {
    return "none";
  }
}
