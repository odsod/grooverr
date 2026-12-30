import { counted } from "@/components/counted";
import { type RankingEntry, RankingEntry_Type } from "@/gen/api/grooverr/v1/ranking_entry_pb";
import type { Release } from "@/gen/api/grooverr/v1/release_pb";

/** Something that a person can get, from a search or from a ranking. */
export type Offer = {
  name: string;
  /** The same thing on each site that has it, the default first. */
  releases: [string, ...string[]];
  /** A song also comes with its pack. */
  packRelease: string;
  /** The pack of the library that has it, or empty. */
  pack: string;
  /** For a song: the one of the library that it is, or empty. */
  song: string;
  about: string;
  /** What of it fits on a phone. */
  aboutShort: string;
  /** How many people played it in each of the last weeks, oldest first. Empty if the site does not say. */
  weeklyPlayerCounts: number[];
  /** The number that the site gives it, such as its popularity. Zero if the site gives none. */
  score: number;
};

/** `inPack` is for a song below its pack, which does not need its name again. */
export function ofRelease(release: Release, inPack = false): Offer {
  const { path, displayName, copyReleases, packRelease, packDisplayName, artist, songCount, sizeBytes } = release;
  const facts = [
    artist,
    !inPack && packDisplayName,
    songCount > 0 && counted(songCount, "song"),
    sizeBytes > 0n && size(sizeBytes),
  ];
  const about = facts.filter(Boolean).join(" · ");
  return {
    name: displayName,
    releases: [path, ...copyReleases],
    packRelease,
    // The library can have the pack of a song, and not the song.
    pack: packRelease !== "" && release.song === "" ? "" : release.pack,
    song: release.song,
    about,
    aboutShort: about,
    weeklyPlayerCounts: [],
    score: 0,
  };
}

/** Nothing if no site has files of it. */
export function ofEntry(entry: RankingEntry): Offer | undefined {
  const {
    displayName,
    releases,
    pack,
    song,
    songCount,
    artist,
    packDisplayName,
    score,
    type,
    playCount,
    playerCount,
    weeklyPlayCounts,
    weeklyPlayerCounts,
  } = entry;
  const [first, ...others] = releases;
  if (first === undefined) return undefined;
  const plays = counted(playCount, "play");
  const players = counted(playerCount, "player");
  const weeklyPlays = weeklyPlayCounts.at(-1);
  const weeklyPlayers = weeklyPlayerCounts.at(-1);
  const hasWeek = weeklyPlays !== undefined && weeklyPlayers !== undefined;
  const played = hasWeek
    ? `${counted(weeklyPlays, "play")} and ${counted(weeklyPlayers, "player")} this week`
    : [playCount > 0 && plays, playerCount > 0 && players].filter(Boolean).join(" and ");
  const facts = [
    artist,
    packDisplayName,
    songCount > 0 && counted(songCount, "song"),
    type === RankingEntry_Type.SONG && score > 0 && counted(score, "download"),
    played,
  ];
  const about = facts.filter(Boolean).join(" · ");
  return {
    name: displayName,
    releases: [first, ...others],
    packRelease: "",
    pack,
    song,
    about,
    aboutShort: (hasWeek ? `${counted(weeklyPlays, "play")} this week` : played) || about,
    weeklyPlayerCounts,
    score,
  };
}

/** The path of the site that a release or a ranking is on, such as `indexers/arrowcloud`. */
export function siteOf(path: string): string {
  return path.split("/").slice(0, 2).join("/");
}

export function size(bytes: bigint): string {
  const megabytes = Number(bytes) / 1e6;
  if (megabytes < 1) return "less than 1 MB";
  return megabytes < 1000 ? `${Math.round(megabytes)} MB` : `${(megabytes / 1000).toFixed(1)} GB`;
}
