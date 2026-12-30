import { crc32 } from "node:zlib";

import type { Page, Route } from "@playwright/test";

import { type Grooverr, tone } from "./server.ts";

const SMO = "indexers/stepmania-online/releases";
const ZIV = "indexers/zenius-i-vanisher/releases";
const POPULAR = "indexers/arrowcloud/rankings/popular-packs";
const TOP = "indexers/zenius-i-vanisher/rankings/top-official";
const TOP_USER = "indexers/zenius-i-vanisher/rankings/top-user";

type Release = Record<string, unknown> & { path: string; displayName: string };

const pack = (id: string, displayName: string, songCount: number): Release => ({
  path: `${SMO}/${id}`,
  displayName,
  type: "PACK",
  songCount,
  sizeBytes: "45000000",
  readTime: "2026-03-01T12:00:00Z",
});

const SONGS: Release[] = ["Silver Kite", "Slow Lantern"].map((displayName, index) => ({
  path: `${SMO}/song-${index + 1}`,
  displayName,
  type: "SONG",
  artist: "Mira Vale",
  packRelease: `${SMO}/pack-1`,
  packDisplayName: "Lantern Nights",
  lengthSeconds: 95,
  minBpm: 140,
  maxBpm: 140,
  hasPreview: true,
  steps: ["BEGINNER", "EASY", "MEDIUM", "HARD", "CHALLENGE"].map((difficulty, slot) => ({
    stepsType: "DANCE_SINGLE",
    difficulty,
    level: slot * 3,
  })),
}));

/** Made-up songs of the Zenius top rankings. */
const TOP_SONGS: Release[] = (
  [
    ["song-40", "Sunset Arcade", "Mira Vale", "Lantern Nights"],
    ["song-1", "Neon Parade", "Kite Parade", "Copper Garden"],
    ["song-7", "Quiet Harbor", "Oda North", "Copper Garden"],
  ] as const
).map(([id, displayName, artist, packDisplayName]) => ({
  path: `${ZIV}/${id}`,
  displayName,
  type: "SONG",
  artist,
  packDisplayName,
  lengthSeconds: 95,
  minBpm: 140,
  maxBpm: 140,
  hasPreview: true,
  steps: ["BEGINNER", "EASY", "MEDIUM", "HARD", "CHALLENGE"].map((difficulty, slot) => ({
    stepsType: "DANCE_SINGLE",
    difficulty,
    level: slot * 3,
  })),
}));

const answer = (value: object) => (route: Route) => route.fulfill({ json: value });

/** Puts made-up answers in the place of all sites, so that no test asks one. */
export async function useMadeUpSites(page: Page, { call }: Grooverr) {
  // The program itself must not ask one either.
  const { results: indexers } = await call("IndexerService/ListIndexers", {});
  if (!Array.isArray(indexers)) throw new Error("no indexers");
  for (const { path } of indexers) await call("IndexerService/UpdateIndexer", { path, indexer: { enabled: false } });

  // For the page they are on.
  await page.route("**/grooverr.v1.IndexerService/ListIndexers", async (route) => {
    const answered: { results: object[] } = await (await route.fetch()).json();
    return route.fulfill({
      json: { ...answered, results: answered.results.map((site) => ({ ...site, enabled: true })) },
    });
  });

  const lantern = { ...pack("pack-1", "Lantern Nights", 2), copyReleases: [`${ZIV}/pack-7`] };
  const garden = pack("pack-2", "Copper Garden", 12);
  const packs = [lantern, garden];
  const on = (method: string, handler: (route: Route, request: Record<string, unknown>) => unknown) =>
    page.route(`**/grooverr.v1.${method}`, async (route) => {
      await handler(route, route.request().postDataJSON());
    });
  await on("RankingService/ListRankings", (route) =>
    answer({
      results: [
        { path: POPULAR, displayName: "Popular packs", entryType: "PACK", entryCount: 1 },
        {
          path: `${POPULAR}-week`,
          displayName: "Popular packs this week",
          entryType: "PACK",
          entryCount: 1,
          periodDays: 7,
        },
        { path: TOP, displayName: "Official songs", entryType: "SONG", entryCount: 2 },
        { path: TOP_USER, displayName: "User songs", entryType: "SONG", entryCount: 1 },
      ],
    })(route),
  );
  const weeklyPlays = [18, 25, 33, 41, 55, 72, 88, 110, 145, 210, 304, 905];
  const weeklyPlayers = [9, 12, 15, 18, 24, 31, 38, 47, 58, 72, 89, 129];
  const entry = { displayName: "Lantern Nights", type: "PACK", position: 1, songCount: 2 };
  await on("RankingEntryService/ListRankingEntries", (route, { parent }) => {
    if (parent === TOP)
      return answer({
        results: [
          {
            path: `${TOP}/entries/40`,
            displayName: "Sunset Arcade",
            type: "SONG",
            position: 1,
            artist: "Mira Vale",
            packDisplayName: "Lantern Nights",
            score: 48920,
            releases: [`${ZIV}/song-40`],
          },
          {
            path: `${TOP}/entries/1`,
            displayName: "Neon Parade",
            type: "SONG",
            position: 2,
            artist: "Kite Parade",
            packDisplayName: "Copper Garden",
            score: 42384,
            releases: [`${ZIV}/song-1`],
          },
        ],
        totalSize: 2,
      })(route);
    if (parent === TOP_USER)
      return answer({
        results: [
          {
            path: `${TOP_USER}/entries/7`,
            displayName: "Quiet Harbor",
            type: "SONG",
            position: 1,
            artist: "Oda North",
            packDisplayName: "Copper Garden",
            score: 26543,
            releases: [`${ZIV}/song-7`],
          },
        ],
        totalSize: 1,
      })(route);
    return answer({
      results: [
        parent === POPULAR
          ? {
              ...entry,
              displayName: "Copper Garden",
              path: `${POPULAR}/entries/2`,
              songCount: 12,
              score: 6433.24,
              releases: [packs[1]?.path],
              weeklyPlayCounts: weeklyPlays,
              weeklyPlayerCounts: weeklyPlayers,
            }
          : {
              ...entry,
              path: `${POPULAR}-week/entries/1`,
              playCount: 905,
              playerCount: 129,
              releases: [lantern.path, ...lantern.copyReleases],
              weeklyPlayCounts: weeklyPlays,
              weeklyPlayerCounts: weeklyPlayers,
            },
      ],
      totalSize: 1,
    })(route);
  });
  await on("ReleaseService/ListReleases", (route, { filter }) => {
    if (String(filter).startsWith("pack_release")) return answer({ results: SONGS, totalSize: 2 })(route);
    if (!String(filter).startsWith("search"))
      return answer({ results: packs, totalSize: packs.length, unreachable })(route);
    const words = /"(.*)"/.exec(String(filter))?.[1]?.toLowerCase() ?? "";
    const results = [...packs, ...SONGS].filter((each) => each.displayName.toLowerCase().includes(words));
    return answer({ results, totalSize: results.length, unreachable: ["indexers/zenius-i-vanisher"] })(route);
  });
  await on("ReleaseService/GetRelease", (route, { path }) =>
    answer([...SONGS, ...TOP_SONGS].find((song) => song.path === path) ?? {})(route),
  );

  const previewed: unknown[] = [];
  await on("ReleaseService/GetReleasePreview", (route, { path }) => {
    previewed.push(path);
    // As from a site, the charts have no paths.
    const steps = ["EASY", "HARD"].map((difficulty, index) => ({
      stepsType: "DANCE_SINGLE",
      difficulty,
      level: index * 6 + 3,
      columnCount: 4,
      notes: [{ type: "TAP", startOffsetSeconds: 4, column: index, quantization: 4 }],
    }));
    return answer({ path, audioUrl: "/media/made-up/audio", steps })(route);
  });
  await page.route("**/media/made-up/audio", (route) => route.fulfill({ contentType: "audio/wav", body: tone() }));

  const unreachable: string[] = [];
  const refreshed: unknown[] = [];
  await on("IndexerService/RefreshIndexer", (route, { path }) => {
    refreshed.push(path);
    return answer({ path })(route);
  });

  // A queue whose downloads go one step further with each look at it.
  const steps = [
    { state: "PENDING" },
    { state: "DOWNLOADING", downloadedBytes: "18000000", sizeBytes: "45000000" },
    { state: "FAILED", problems: [{ reason: "SITE_DOWN", message: "The site does not answer." }] },
  ];
  let download: { release: string; step: number } | undefined;
  const show = () =>
    download && {
      path: "downloads/1",
      displayName: "Lantern Nights",
      type: "RELEASE",
      release: download.release,
      ...steps[Math.min(download.step, steps.length - 1)],
    };
  await on("DownloadService/CreateDownload", (route, request) => {
    const release = /indexers\/[^"]+/.exec(JSON.stringify(request))?.[0] ?? "";
    download = { release, step: 0 };
    return answer(show() ?? {})(route);
  });
  await on("DownloadService/ListDownloads", async (route) => {
    if (!download) return route.continue();
    const results = [show()];
    download.step += 1;
    return answer({ results, totalSize: 1 })(route);
  });
  return {
    /** The release that a person chose to get. */
    wanted: () => download?.release,
    refreshed: () => refreshed,
    /** The songs that a site had to give for a preview. */
    previewed: () => previewed,
    addPack: (name: string) => packs.push(pack(`pack-${packs.length + 1}`, name, 5)),
    failOn: (site: string) => unreachable.push(site),
  };
}

/** A zip file without compression, as small as the format allows. */
export function zipOf(files: Record<string, string>): Buffer {
  const parts: Buffer[] = [];
  const directory: Buffer[] = [];
  let offset = 0;
  for (const [path, text] of Object.entries(files)) {
    const [name, content] = [Buffer.from(path), Buffer.from(text)];
    const facts = Buffer.alloc(26);
    facts.writeUInt16LE(20, 0);
    facts.writeUInt32LE(crc32(content), 10);
    facts.writeUInt32LE(content.length, 14);
    facts.writeUInt32LE(content.length, 18);
    facts.writeUInt16LE(name.length, 22);
    const place = Buffer.alloc(14);
    place.writeUInt32LE(offset, 10);
    const local = Buffer.concat([Buffer.from("PK\x03\x04"), facts, name, content]);
    directory.push(Buffer.concat([Buffer.from("PK\x01\x02\x14\x00"), facts, place, name]));
    parts.push(local);
    offset += local.length;
  }
  const list = Buffer.concat(directory);
  const end = Buffer.alloc(18);
  end.writeUInt16LE(directory.length, 4);
  end.writeUInt16LE(directory.length, 6);
  end.writeUInt32LE(list.length, 8);
  end.writeUInt32LE(offset, 12);
  return Buffer.concat([...parts, list, Buffer.from("PK\x05\x06"), end]);
}
