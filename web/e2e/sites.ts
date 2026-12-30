import { crc32 } from "node:zlib";

import type { Page, Route } from "@playwright/test";

import { type Grooverr, tone } from "./server.ts";

const SMO = "indexers/stepmania-online";
const ZIV = "indexers/zenius-i-vanisher";
const CLOUD = "indexers/arrowcloud";
const WEEK = `${CLOUD}/rankings/popular-packs-week`;
const POPULAR = `${CLOUD}/rankings/popular-packs`;
const TOP = `${ZIV}/rankings/top-official`;
const TOP_USER = `${ZIV}/rankings/top-user`;
const ARTISTS = "indexers/itgcontent/rankings/step-artists";

type Json = Record<string, unknown>;
type Named = Json & { path: string; displayName: string };

const level = (at: number, chartCount: number) => ({ stepsType: "DANCE_SINGLE", level: at, chartCount });
const weeklyPlayCounts = [18, 25, 33, 41, 55, 72, 88, 110, 145, 210, 304, 905];
const weeklyPlayerCounts = [9, 12, 15, 18, 24, 31, 38, 47, 58, 72, 89, 129];

/** A pack that only one site has, and that says little. */
const plain = (id: string, displayName: string): Named => ({
  path: `publications/${id}`,
  displayName,
  releases: [`${SMO}/releases/${id}`],
});

/** The packs of the made-up sites, in the order of their dates. */
const PACKS: Named[] = [
  {
    path: "publications/lantern-nights",
    displayName: "Lantern Nights",
    releases: [`${SMO}/releases/pack-1`, `${ZIV}/releases/pack-7`],
    songCount: 2,
    publishTime: "2026-02-20T12:00:00Z",
    event: "events/lantern-cup-2026",
    stepArtists: ["step-artists/m-vale", "step-artists/oda-north"],
    tags: ["stream", "technical"],
    levels: [level(3, 2), level(6, 4), level(9, 12), level(10, 7), level(12, 2)],
    weeklyPlayCount: 905,
    songsKnown: true,
    rankingEntries: [
      {
        path: `${WEEK}/entries/1`,
        displayName: "Lantern Nights",
        type: "PACK",
        position: 1,
        playCount: 905,
        playerCount: 129,
        weeklyPlayCounts,
        weeklyPlayerCounts,
      },
    ],
  },
  {
    path: "publications/copper-garden",
    displayName: "Copper Garden",
    releases: [`${SMO}/releases/pack-2`],
    songCount: 12,
    publishTime: "2026-02-10T12:00:00Z",
    // Not one of the common ones.
    tags: ["waltz"],
    levels: [level(1, 12), level(3, 12), level(5, 11), level(7, 6)],
    weeklyPlayCount: 74,
    songsKnown: true,
    rankingEntries: [
      {
        path: `${WEEK}/entries/2`,
        displayName: "Copper Garden",
        type: "PACK",
        position: 2,
        playCount: 74,
        playerCount: 31,
        weeklyPlayCounts: [90, 74],
        weeklyPlayerCounts: [40, 31],
      },
      { path: `${POPULAR}/entries/2`, displayName: "Copper Garden", type: "PACK", position: 1, score: 6433.24 },
    ],
  },
  // No site knows how many songs it has, nor its levels.
  plain("quiet-attic", "Quiet Attic"),
  {
    ...plain("lantern-cup-extras", "Lantern Cup Extras"),
    event: "events/lantern-cup-2026",
    stepArtists: ["step-artists/m-vale"],
    tags: ["stream"],
    levels: [level(8, 5)],
    songCount: 5,
    publishTime: "2025-03-01T12:00:00Z",
    weeklyPlayCount: 41,
    rankingEntries: [
      {
        path: `${POPULAR}/entries/9`,
        displayName: "Lantern Cup Extras",
        type: "PACK",
        position: 9,
        weeklyPlayCounts: [12, 41],
        weeklyPlayerCounts: [6, 17],
      },
    ],
    owned: true,
  },
];

const steps = ["BEGINNER", "EASY", "MEDIUM", "HARD", "CHALLENGE"].map((difficulty, slot) => ({
  stepsType: "DANCE_SINGLE",
  difficulty,
  level: slot * 3,
}));
const song = (pack: string, release: string, displayName: string, artist: string, rankings: object[] = []): Named => ({
  path: `publications/${pack}/songs/${displayName.toLowerCase().replaceAll(" ", "-")}`,
  displayName,
  artist,
  releases: [release],
  releasePreview: `${release}/preview`,
  lengthSeconds: 95,
  minBpm: 140,
  maxBpm: 140,
  steps,
  minLevel: 0,
  maxLevel: 12,
  rankingEntries: rankings,
});
const top = (ranking: string, position: number, score: number) => ({
  path: `${ranking}/entries/${position}`,
  type: "SONG",
  position,
  score,
});
const SONGS: Named[] = [
  song("lantern-nights", `${SMO}/releases/song-1`, "Silver Kite", "Mira Vale"),
  song("lantern-nights", `${SMO}/releases/song-2`, "Slow Lantern", "Mira Vale"),
  song("lantern-nights", `${ZIV}/releases/song-40`, "Sunset Arcade", "Mira Vale", [top(TOP, 1, 48920)]),
  {
    ...song("copper-garden", `${ZIV}/releases/song-41`, "Neon Parade", "Kite Parade", [top(TOP, 2, 42384)]),
    steps: [{ stepsType: "DANCE_DOUBLE", difficulty: "HARD", level: 13 }],
    minLevel: 13,
    maxLevel: 13,
  },
  song("copper-garden", `${ZIV}/releases/song-7`, "Quiet Harbor", "Oda North", [top(TOP_USER, 1, 26543)]),
  // No site offers it by itself, and only the range of its levels is known.
  {
    ...song("copper-garden", `${SMO}/releases/pack-2`, "Paper Moon", "Oda North", [top(TOP_USER, 2, 20011)]),
    steps: [],
    minLevel: 5,
    maxLevel: 11,
  },
  {
    path: "publications/copper-garden/songs/tin-roof",
    displayName: "Tin Roof",
    releases: [`${SMO}/releases/pack-2`],
    rankingEntries: [],
  },
];

const EVENTS = [
  {
    path: "events/lantern-cup-2026",
    displayName: "Lantern Cup 2026",
    state: "CURRENT",
    year: 2026,
    startDate: "2026-02-20",
    endDate: "2026-04-20",
    organizer: "Kite Club",
    location: "Online",
    pageUrl: "https://example.com/cup",
  },
  { path: "events/tide-meet", displayName: "Tide Meet", state: "UPCOMING", year: 2026 },
  { path: "events/lantern-cup-2025", displayName: "Lantern Cup 2025", state: "PAST", year: 2025 },
];

const STEP_ARTISTS = [
  { path: "step-artists/m-vale", displayName: "M. Vale", knownAliases: ["MVale"] },
  { path: "step-artists/oda-north", displayName: "Oda North" },
];

const RANKINGS = [
  { path: POPULAR, displayName: "Popular packs", entryType: "PACK", entryCount: 1 },
  { path: WEEK, displayName: "Popular packs this week", entryType: "PACK", entryCount: 2, periodDays: 7 },
  {
    path: TOP,
    displayName: "Official songs",
    entryType: "SONG",
    entryCount: 2,
    description: "In the order of downloads.",
  },
  {
    path: TOP_USER,
    displayName: "User songs",
    entryType: "SONG",
    entryCount: 1,
    description: "In the order of downloads.",
  },
  { path: ARTISTS, displayName: "Step artists", entryType: "STEP_ARTIST", entryCount: 2 },
];

const answer = (value: object) => (route: Route) => route.fulfill({ json: value });
const listOf = (results: object[], unreachable: string[] = []) =>
  answer({ results, totalSize: results.length, unreachable });
/** The text in the quotes of a part of a filter, such as that of `search("...")`. */
const inFilter = (filter: string, part: RegExp) => new RegExp(`${part.source}"([^"]*)"`).exec(filter)?.[1];
const hasWords = ({ displayName }: Named, words = "") => displayName.toLowerCase().includes(words.toLowerCase());
const placeIn = (ranking: string, { rankingEntries }: Json): number | undefined =>
  Array.isArray(rankingEntries)
    ? rankingEntries.find(({ path }) => String(path).startsWith(`${ranking}/entries/`))?.position
    : undefined;

/** The part of the filters that the flows use. A song has the event and the tags of its pack. */
function fits(filter: string, packs: Named[] = []) {
  const words = inFilter(filter, /search\(/);
  const ranking = inFilter(filter, /in_ranking\(/);
  const event = inFilter(filter, /event == /);
  const artist = /"(step-artists\/[^"]+)" in step_artists/.exec(filter)?.[1];
  const paths = /path in \[([^\]]*)\]/.exec(filter)?.[1];
  const site = /"(indexers\/[^"/]+)" in indexers/.exec(filter)?.[1];
  const tag = /"([^"]+)" in tags/.exec(filter)?.[1];
  const range = /chart_count\((\d+), (\d+)\) >= (\d+)/.exec(filter)?.slice(1).map(Number);
  const songRange = /min_level <= (\d+) && max_level >= (\d+)/.exec(filter)?.slice(1).map(Number);
  const year = Number(/publish_time >= timestamp\("(\d+)/.exec(filter)?.[1] ?? 0);
  return (each: Named): boolean => {
    const pack = packs.find(({ path }) => each.path.startsWith(`${path}/`)) ?? each;
    const [from = 0, to = 0, enough = 0] = range ?? [];
    const [highest = 0, lowest = 0] = songRange ?? [];
    const levels = Array.isArray(each.levels) ? each.levels : [];
    const charts = levels
      .filter((bar) => bar.level >= from && bar.level <= to)
      .reduce((sum, { chartCount }) => sum + Number(chartCount), 0);
    return [
      words === undefined || hasWords(each, words),
      ranking === undefined || placeIn(ranking, each) !== undefined,
      event === undefined || pack.event === event,
      artist === undefined || JSON.stringify(each.stepArtists ?? []).includes(`"${artist}"`),
      paths === undefined || paths.includes(`"${each.path}"`),
      !filter.includes("pack == null") || each.pack === undefined,
      !filter.includes("pack != null") || each.pack !== undefined,
      !filter.includes("songs_known") || each.songsKnown === true,
      site === undefined || JSON.stringify(each.releases).includes(`${site}/`),
      tag === undefined || JSON.stringify(pack.tags ?? []).includes(`"${tag}"`),
      range === undefined || charts >= enough,
      songRange === undefined || (Number(each.minLevel) <= highest && Number(each.maxLevel) >= lowest),
      year === 0 || Number(String(each.publishTime).slice(0, 4)) >= year,
    ].every(Boolean);
  };
}

/** The highest first, and those without a number last. */
const byNumber = (field: string) => (a: Json, b: Json) => Number(b[field] ?? -1) - Number(a[field] ?? -1);

/** A site that Grooverr asks again tomorrow at 14:10. */
function trouble(isBlocked: boolean) {
  const retryTime = new Date();
  retryTime.setDate(retryTime.getDate() + 1);
  retryTime.setHours(14, 10);
  const reason = isBlocked ? "INDEXER_BLOCKED" : "SITE_DOWN";
  const problems = [{ reason, message: "The site does not answer." }];
  return { state: "SUSPENDED", problems, retryTime: retryTime.toISOString() };
}

/** What only this file knows, so the real server says 404 to it. */
const MADE_UP = new Set([...PACKS, ...EVENTS, ...STEP_ARTISTS, ...RANKINGS].map(({ path }) => path));

/**
 * Stops the test if the real server does not take the request. It stops at the first path that it does not know, so what is made up
 * is left out of the filter, and the rest is asked again.
 */
async function mustTake(route: Route, request: Json): Promise<void> {
  const real = await route.fetch({ postData: request });
  if (real.ok()) return;
  const said = await real.text();
  const missing = real.status() === 404 ? /There is no `([^`]+)`/.exec(said)?.[1] : undefined;
  if (missing === undefined || !MADE_UP.has(missing))
    throw new Error(
      `The real server says ${real.status()} to ${route.request().url()} ${JSON.stringify(request)}: ${said}`,
    );
  // The songs or the entries of something made up. There is nothing left to ask.
  if (request.parent === missing) return;
  const parts = String(request.filter).split(" && ");
  const rest = parts.filter((part) => !part.includes(`"${missing}"`));
  if (rest.length === parts.length) throw new Error(`Cannot leave ${missing} out of ${JSON.stringify(request)}`);
  await mustTake(route, { ...request, filter: rest.join(" && ") });
}

/** Puts made-up answers in the place of all sites, so that no test asks one. */
export async function makeUpSites(page: Page, { call }: Grooverr) {
  // The program itself must not ask one either.
  const { results: indexers } = await call("IndexerService/ListIndexers", {});
  if (!Array.isArray(indexers)) throw new Error("no indexers");
  for (const { path } of indexers) await call("IndexerService/UpdateIndexer", { path, indexer: { enabled: false } });
  const { results: own } = await call("PackService/ListPacks", {});
  const ownPack = Array.isArray(own) ? String(own[0]?.path) : "";

  let packs = PACKS.map(({ owned, ...each }) => (owned ? { ...each, pack: ownPack } : each));
  const down: string[] = [];
  const blocked: string[] = [];
  let lacksSongs = false;
  /** Those that Grooverr has not come to yet. */
  let reading: string[] = [];
  const asked: Record<string, string[]> = {};
  const on = (method: string, handler: (route: Route, request: Json) => unknown) =>
    page.route(`**/grooverr.v1.${method}`, async (route) => {
      const request: Json = route.request().postDataJSON();
      const what = request.path ?? request.filter;
      (asked[method] ??= []).push(typeof what === "string" ? what : "");
      // An answer is only made up for a request that the real server takes.
      if (method.includes("/List")) await mustTake(route, request);
      await handler(route, request);
    });

  await on("IndexerService/ListIndexers", async (route) => {
    const answered: { results: Named[] } = await (await route.fetch()).json();
    const yesterday = new Date();
    yesterday.setDate(yesterday.getDate() - 1);
    const results = answered.results.map((site) => ({
      ...site,
      enabled: true,
      readTime: yesterday.toISOString(),
      ...(down.includes(site.path) ? trouble(blocked.includes(site.path)) : { state: "ACTIVE" }),
    }));
    return answer({ ...answered, results })(route);
  });
  // The library knows the event and the tags of its packs too. No pack has the event and the tag `mods`.
  await on("PackService/ListPacks", async (route, { filter }) => {
    const ofOwn = lacksSongs ? { incomplete: true } : {};
    if (filter === "incomplete")
      return listOf(lacksSongs ? [{ path: ownPack, songCount: 3, levels: [level(8, 3)], ...ofOwn }] : [])(route);
    const answered: { results: Named[] } = await (await route.fetch()).json();
    const facts = { event: "events/lantern-cup-2026", tags: ["stream"], levels: [level(8, lacksSongs ? 3 : 5)] };
    const results = answered.results.map((each) => ({
      ...each,
      ...(each.path === ownPack ? { ...facts, ...ofOwn } : { tags: ["mods"] }),
    }));
    return answer({ ...answered, results })(route);
  });
  await on("RankingService/ListRankings", listOf(RANKINGS));
  await on("RankingEntryService/ListRankingEntries", (route) =>
    listOf(
      [
        { displayName: "Oda North", stepArtist: "step-artists/oda-north", position: 1, score: 88.5 },
        { displayName: "M. Vale", stepArtist: "step-artists/m-vale", position: 2, score: 71 },
      ].map((each) => ({ ...each, path: `${ARTISTS}/entries/${each.position}`, type: "STEP_ARTIST" })),
    )(route),
  );
  await on("PublicationService/ListPublications", (route, { filter = "", orderBy = "" }) => {
    const text = String(filter);
    const behind = [...down, ...reading];
    const songPath = inFilter(text, /has_song\(/);
    if (songPath !== undefined) {
      const found = songPath.includes("neon-harbor")
        ? packs.filter(
            ({ path }) => path === "publications/lantern-nights" || path === "publications/lantern-cup-extras",
          )
        : [];
      return listOf(found, behind)(route);
    }
    const ranking = inFilter(text, /in_ranking\(/);
    const found = packs.filter(fits(text));
    if (ranking !== undefined) found.sort((a, b) => (placeIn(ranking, a) ?? 0) - (placeIn(ranking, b) ?? 0));
    if (orderBy === "-weekly_play_count") found.sort(byNumber("weeklyPlayCount"));
    if (orderBy === "-song_count") found.sort(byNumber("songCount"));
    if (orderBy === "display_name") found.sort((a, b) => a.displayName.localeCompare(b.displayName));
    return listOf(found, behind)(route);
  });
  await on("PublicationService/GetPublication", (route, { path }) =>
    answer(packs.find((each) => each.path === path) ?? {})(route),
  );
  await on("PublicationService/GetPublicationStats", (route, { path }) =>
    answer({
      path,
      indexerStats: [
        {
          indexer: CLOUD,
          startTime: "2026-02-26T12:00:00Z",
          endTime: "2026-03-01T12:00:00Z",
          charts: [
            { displayName: "Silver Kite", unresolvedChart: "aa", level: 9, playCount: 312, playerCount: 58 },
            { displayName: "Slow Lantern", unresolvedChart: "bb", playCount: 1, playerCount: 1 },
          ],
        },
      ],
    })(route),
  );
  await on("PublicationSongService/ListPublicationSongs", (route, { parent, filter = "", orderBy = "" }) => {
    const text = String(filter);
    const songs = SONGS.filter((each) => parent === "publications/-" || each.path.startsWith(`${String(parent)}/`));
    // They are written in the order of the plays of their packs.
    if (orderBy === "display_name") songs.sort((a, b) => a.displayName.localeCompare(b.displayName));
    return listOf(songs.filter(fits(text, packs)), text.includes("search(") ? [ZIV] : [])(route);
  });
  await on("PublicationSongService/GetPublicationSong", (route, { path }) =>
    answer(SONGS.find((each) => each.path === path) ?? {})(route),
  );
  await on("EventService/ListEvents", (route, { filter = "" }) => listOf(EVENTS.filter(fits(String(filter))))(route));
  await page.route("**/grooverr.v1.SongService/ListSongs", async (route) => {
    const request: Json = route.request().postDataJSON();
    const text = typeof request.filter === "string" ? request.filter : "";
    if (!text.includes("in_publication(")) return route.continue();
    const publication = /in_publication\("([^"]*)"\)/.exec(text)?.[1];
    const count = publication === "publications/copper-garden" ? 2 : 0;
    const results = Array.from({ length: count }, (_, index) => ({
      path: `packs/made-up-pack/songs/known-${index}`,
      displayName: `Known ${index + 1}`,
    }));
    return answer({ results, totalSize: count })(route);
  });

  await on("StepArtistService/ListStepArtists", (route, { filter = "" }) => {
    const words = inFilter(String(filter), /search\(/);
    return listOf(STEP_ARTISTS.filter((each) => hasWords({ ...each, displayName: JSON.stringify(each) }, words)))(
      route,
    );
  });
  await on("ReleaseService/GetRelease", (route, { path }) => {
    const found = SONGS.find(({ releases }) => JSON.stringify(releases).includes(`"${String(path)}"`));
    const facts = found ? { type: "SONG", displayName: found.displayName, artist: found.artist } : { type: "PACK" };
    const site = String(path).startsWith(SMO) ? { sizeBytes: "45000000", publishTime: "2026-02-20T12:00:00Z" } : {};
    return answer({ path, ...facts, ...site, pageUrl: "https://example.com/", readTime: "2026-03-01T12:00:00Z" })(
      route,
    );
  });

  await on("ReleaseService/GetReleasePreview", (route, { path }) => {
    // As from a site, the charts have no paths.
    const played = ["EASY", "HARD"].map((difficulty, index) => ({
      stepsType: "DANCE_SINGLE",
      difficulty,
      level: index * 6 + 3,
      columnCount: 4,
      notes: [{ type: "TAP", startOffsetSeconds: 4, column: index, quantization: 4 }],
    }));
    return answer({ path, audioUrl: "/media/made-up/audio", steps: played })(route);
  });
  await page.route("**/media/made-up/audio", (route) => route.fulfill({ contentType: "audio/wav", body: tone() }));

  await on("IndexerService/RefreshIndexer", (route, { path }) => answer({ path })(route));

  // A queue whose downloads go one step further with each look at it.
  const states = [
    { state: "PENDING" },
    { state: "DOWNLOADING", downloadedBytes: "18000000", sizeBytes: "45000000" },
    { state: "FAILED" },
  ];
  let download: { release: string; step: number } | undefined;
  const show = () =>
    download && {
      path: "downloads/1",
      displayName: "Lantern Nights",
      type: "RELEASE",
      release: download.release,
      ...states[Math.min(download.step, states.length - 1)],
      ...(download.step >= states.length - 1 && {
        problems: [
          blocked.some((site) => download?.release.startsWith(`${site}/`))
            ? { reason: "INDEXER_BLOCKED", message: "The site refuses programs." }
            : { reason: "SITE_DOWN", message: "The site does not answer." },
        ],
      }),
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
    /** What the page asked a method for, by the path or the filter. */
    asked: (method: string) => asked[method] ?? [],
    addPack: (name: string) => {
      packs = [...packs, plain(name.toLowerCase().replaceAll(" ", "-"), name)];
    },
    failOn: (site: string) => down.push(site),
    blockOn: (site: string) => {
      down.push(site);
      blocked.push(site);
    },
    /** The library has only 3 of the 5 songs of its pack. */
    loseSongs: () => {
      lacksSongs = true;
    },
    /** No site says that a pack belongs to an event. */
    forgetEvents: () => {
      packs = packs.map((each) => ({ ...each, event: undefined }));
    },
    /** As at the first start, before Grooverr has read a site. */
    forgetAll: () => {
      packs = [];
      reading = [SMO];
    },
    haveRead: () => {
      packs = PACKS;
      reading = [];
    },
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
