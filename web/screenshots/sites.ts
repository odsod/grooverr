import type { Page } from "@playwright/test";

/** What the sites said on 2026-12-31. No picture asks a real site, so the pictures change only when the page does. */
import catalogue from "./catalogue.json" with { type: "json" };

const { events, songs, stepArtists, totals } = catalogue;

type LibraryPack = { path: string; displayName: string };

export async function useDemoSites(page: Page, packs: LibraryPack[]) {
  const publications = [...catalogue.publications, ...catalogue.morePublications].map((each) => {
    const pack = packs.find(({ displayName }) => displayName === each.displayName)?.path;
    // Each pack of the library is from the first site that has it.
    return { ...each, pack, packRelease: pack && each.releases[0] };
  });
  const on = (method: string, answer: (request: Record<string, unknown>) => object) =>
    page.route(`**/grooverr.v1.${method}`, (route) =>
      route.fulfill({ json: answer(route.request().postDataJSON()) }),
    );
  await on("PublicationService/ListPublications", ({ filter = "" }) => {
    if (filter === "")
      return {
        results: publications.slice(0, catalogue.publications.length),
        totalSize: totals.publications,
      };
    const [, song] = /^has_song\("(.+)"\)$/.exec(String(filter)) ?? [];
    const results = publications.filter(
      ({ pack }) => pack && (song === undefined || song.startsWith(`${pack}/`)),
    );
    return { results, totalSize: results.length };
  });
  await on(
    "PublicationService/GetPublication",
    ({ path }) => publications.find((each) => each.path === path) ?? {},
  );
  await on("PublicationService/GetPublicationStats", ({ path }) => ({
    path,
    siteStats: [{ site: "sites/arrowcloud", startTime: "2026-12-24T12:00:00Z", charts: [] }],
  }));
  await on("PublicationSongService/ListPublicationSongs", () => ({
    results: songs,
    totalSize: totals.songs,
  }));
  await on(
    "PublicationSongService/GetPublicationSong",
    ({ path }) => songs.find((song) => song.path === path) ?? {},
  );
  await on("ReleaseService/GetRelease", ({ path }) => ({
    path,
    type: "PACK",
    sizeBytes: "127801432",
  }));
  await on("EventService/ListEvents", () => ({ results: events, totalSize: totals.events }));
  await on("StepArtistService/ListStepArtists", () => ({
    results: stepArtists,
    totalSize: totals.stepArtists,
  }));
}
