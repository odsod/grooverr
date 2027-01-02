import type { Browser, Page } from "@playwright/test";

/** Room for the shadow around the window. */
const MARGIN = { top: 28, side: 44, bottom: 60 };
const TITLE_BAR = 32;

/**
 * Takes a picture of the page as a window on a desktop: a title bar, round corners and a shadow. What is around it is transparent, so
 * it fits a light and a dark README. A phone has no title bar.
 */
export async function takeWindow(
  browser: Browser,
  page: Page,
  path: string,
  { titleBar = true } = {},
) {
  const size = page.viewportSize();
  if (!size) throw new Error("the page has no size");
  const picture = (await page.screenshot()).toString("base64");
  const bar = titleBar ? TITLE_BAR : 0;
  const frame = await browser.newPage({
    viewport: {
      width: size.width + 2 * MARGIN.side,
      height: size.height + bar + MARGIN.top + MARGIN.bottom,
    },
    deviceScaleFactor: 2,
  });
  await frame.setContent(`<style>
      body { margin: ${MARGIN.top}px ${MARGIN.side}px; }
      main { width: ${size.width}px; border-radius: ${titleBar ? 8 : 28}px; overflow: hidden; position: relative;
        box-shadow: 0 14px 36px #0008, 0 3px 10px #0006; }
      main::after { content: ""; position: absolute; inset: 0; border-radius: inherit; box-shadow: inset 0 0 0 1px #fff3; }
      header { height: ${bar}px; background: #292c30; color: #fcfcfc; font: 14px/${bar}px "Noto Sans", sans-serif; text-align: center; }
      svg { position: absolute; right: 10px; top: 8px; }
      img { display: block; width: 100%; }
    </style>
    <main>
      ${titleBar ? `<header>Grooverr${BUTTONS}</header>` : ""}
      <img src="data:image/png;base64,${picture}">
    </main>`);
  await frame.locator("img").evaluate((image: HTMLImageElement) => image.decode());
  await frame.screenshot({ path, omitBackground: true });
  await frame.close();
}

/** Minimize, maximize and close. */
const BUTTONS = `<svg width="72" height="16" fill="none" stroke="#fcfcfc" stroke-width="1.2">
  <path d="M3 6l5 5 5-5M31 10l5-5 5 5"/><circle cx="64" cy="8" r="8" fill="#fcfcfc" stroke="none"/><path d="M61 5l6 6m0-6l-6 6" stroke="#292c30"/>
</svg>`;
