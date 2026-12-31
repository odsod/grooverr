import type { Page } from "@playwright/test";

/** Answers in the place of the sites, with packs that nobody has made. No picture asks a real site. */
const SMO = "indexers/stepmania-online/releases";
const REENIGNE = "indexers/reenigne/releases";
const RANKING = "indexers/arrowcloud/rankings/popular-packs-week";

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

/** Always the same numbers of a pack, so that the pictures change only when the page does. */
const publication = ([displayName, songCount]: (typeof PACKS)[number], index: number) => {
  const middle = 6 + ((index * 5) % 9);
  const plays = Math.round(900 / (index + 1.4));
  const weeks = Array.from({ length: 12 }, (_, week) =>
    Math.round((plays / 6) * (0.6 + week / 24 + 0.3 * Math.abs(Math.sin(week * 0.9 + index)))),
  );
  return {
    path: `publications/${index + 1}`,
    displayName,
    releases: [`${index % 3 === 2 ? REENIGNE : SMO}/${index + 1}`],
    songCount,
    publishTime: "2026-11-20T12:00:00Z",
    tags: [["stream", "technical"], ["all-around"], ["mods", "fun"]][index % 3],
    levels: Array.from({ length: 9 }, (_, step) => ({
      stepsType: "DANCE_SINGLE",
      level: middle - 4 + step,
      chartCount: Math.max(1, Math.round((songCount * (5 - Math.abs(step - 4))) / 8)),
    })),
    rankingEntries: [
      {
        path: `${RANKING}/entries/${index + 1}`,
        displayName,
        type: "PACK",
        position: index + 1,
        playCount: plays,
        playerCount: weeks.at(-1),
        weeklyPlayCounts: weeks.map((players) => players * 5),
        weeklyPlayerCounts: weeks,
      },
    ],
  };
};
const PUBLICATIONS = PACKS.map(publication);

const EVENTS = [
  ["Harbor Cup 2026", "CURRENT", "Online", 3, 1, 1240],
  ["Winter Marathon 2026", undefined, "Online", 2, 0, 612],
  ["Lantern Open 2026", undefined, "Step Harbor", 1, 1, 205],
].map(
  ([displayName, state, location, publicationCount, libraryPublicationCount, publicationWeeklyPlayCount], index) => ({
    path: `events/${index + 1}`,
    displayName,
    state,
    year: 2026,
    location,
    publicationCount,
    libraryPublicationCount,
    publicationWeeklyPlayCount,
  }),
);

const STEP_ARTISTS = (
  [
    ["Juno Field", 14, 3, 1310, ["technical", "stream"]],
    ["Oda North", 9, 1, 860, ["stream"]],
    ["Kite Parade", 6, 0, 422, ["all-around", "fun"]],
    ["Mira Vale", 11, 2, 305, ["mods", "fun"]],
  ] as const
).map(([displayName, publicationCount, libraryPublicationCount, publicationWeeklyPlayCount, tags], index) => ({
  path: `step-artists/${index + 1}`,
  displayName,
  publicationCount,
  libraryPublicationCount,
  publicationWeeklyPlayCount,
  tags,
  latestPublishTime: `2026-12-${20 - index}T12:00:00Z`,
}));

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
  path: `publications/2/songs/${index + 1}`,
  displayName,
  artist,
  releases: [`${SMO}/song-${index + 1}`],
  weeklyPlayCount: Math.round(310 / (index + 1)),
  lengthSeconds: 98 + index * 7,
  minBpm: bpm,
  maxBpm: bpm,
  releasePreview: `${SMO}/song-${index + 1}/preview`,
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
    list([{ path: RANKING, displayName: "Popular packs this week", entryType: "PACK", entryCount: 10, periodDays: 7 }]),
  );
  await on("PublicationService/ListPublications", ({ filter }) =>
    list(String(filter).startsWith("pack ==") && filter !== "pack == null" ? [] : PUBLICATIONS),
  );
  await on("PublicationService/GetPublication", ({ path }) => PUBLICATIONS.find((each) => each.path === path) ?? {});
  await on("PublicationService/GetPublicationStats", ({ path }) => ({
    path,
    indexerStats: [{ indexer: "indexers/arrowcloud", startTime: "2026-12-23T12:00:00Z", charts: [] }],
  }));
  await on("PublicationSongService/ListPublicationSongs", () => list(SONGS));
  await on("PublicationSongService/GetPublicationSong", ({ path }) => SONGS.find((song) => song.path === path) ?? {});
  await on("ReleaseService/GetRelease", ({ path }) => ({ path, type: "PACK", sizeBytes: "74000000" }));
  await on("EventService/ListEvents", () => list(EVENTS));
  await on("StepArtistService/ListStepArtists", () => list(STEP_ARTISTS));
}
