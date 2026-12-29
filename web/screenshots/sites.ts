import type { Page } from "@playwright/test";

/** Answers in the place of the sites, with packs that nobody has made. No picture asks a real site. */
const SMO = "indexers/stepmania-online/releases";
const ZIV = "indexers/zenius-i-vanisher/releases";
const RANKING = "indexers/arrowcloud/rankings/popular-packs";

const PACKS = [
  ["Harbor Lights", 24, 312],
  ["Slow Lantern", 6, 74],
  ["Basement Arcade 3", 41, 655],
  ["Polar Night Runners", 18, 240],
  ["Sugar Voltage", 30, 398],
  ["Marathon Weather", 8, 176],
  ["Paper Moon Sessions", 16, 205],
  ["Cassette Summer", 22, 290],
  ["Ten Minutes of Rain", 10, 164],
  ["Concrete Ballroom", 35, 520],
] as const;

const release = ([displayName, songCount, megabytes]: (typeof PACKS)[number], index: number) => ({
  path: `${index % 3 === 2 ? ZIV : SMO}/${index + 1}`,
  displayName,
  type: "PACK",
  songCount,
  sizeBytes: String(megabytes * 1_000_000),
  readTime: new Date().toISOString(),
});
const RELEASES = PACKS.map(release);

/** The songs of the pack that is open in the picture. */
const SONGS = (
  [
    ["Afterglow Avenue", "Juno Field", 134, 11],
    ["Candle Engine", "Kite Parade", 152, 13],
    ["Drift Signal", "Ada Reef", 128, 9],
    ["Hollow Moonlight", "Ida Volt", 170, 14],
    ["Sleeper Car", "Otto Lind", 116, 8],
    ["Wake the Harbor", "Mira Vale", 145, 12],
  ] as const
).map(([displayName, artist, bpm, level], index) => ({
  path: `${SMO}/song-${index + 1}`,
  displayName,
  type: "SONG",
  artist,
  packRelease: RELEASES[1]?.path,
  packDisplayName: RELEASES[1]?.displayName,
  lengthSeconds: 98 + index * 7,
  minBpm: bpm,
  maxBpm: bpm,
  hasPreview: true,
  steps: ["BEGINNER", "EASY", "MEDIUM", "HARD", "CHALLENGE"].map((difficulty, slot) => ({
    stepsType: "DANCE_SINGLE",
    difficulty,
    level: Math.max(1, level - (4 - slot) * 3 + (slot < 2 ? 1 : 0)),
  })),
}));

const list = (results: object[]) => ({ results, totalSize: results.length });

export async function useDemoSites(page: Page) {
  const on = (method: string, answer: (request: Record<string, unknown>) => object) =>
    page.route(`**/grooverr.v1.${method}`, (route) => route.fulfill({ json: answer(route.request().postDataJSON()) }));
  await on("RankingService/ListRankings", () =>
    list([
      { path: RANKING, displayName: "Popular packs", entryType: "PACK", entryCount: 5 },
      {
        path: `${RANKING}-week`,
        displayName: "Popular packs this week",
        entryType: "PACK",
        entryCount: 5,
        periodDays: 7,
      },
    ]),
  );
  await on("RankingEntryService/ListRankingEntries", ({ parent }) =>
    list(
      RELEASES.slice(0, 5).map(({ path, displayName, songCount }, index) => ({
        path: `${String(parent)}/entries/${index + 1}`,
        displayName,
        type: "PACK",
        position: index + 1,
        songCount,
        releases: [path],
      })),
    ),
  );
  await on("ReleaseService/ListReleases", ({ filter }) =>
    list(String(filter).startsWith("pack_release") ? SONGS : RELEASES.slice(5)),
  );
  await on("ReleaseService/GetRelease", ({ path }) => SONGS.find((song) => song.path === path) ?? {});
}
