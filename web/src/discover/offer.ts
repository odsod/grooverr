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
  return {
    name: displayName,
    releases: [path, ...copyReleases],
    packRelease,
    // The library can have the pack of a song, and not the song.
    pack: packRelease !== "" && release.song === "" ? "" : release.pack,
    song: release.song,
    about: facts.filter(Boolean).join(" · "),
  };
}

/** Nothing if no site has files of it. */
export function ofEntry(entry: RankingEntry): Offer | undefined {
  const { displayName, releases, pack, song, songCount, artist, packDisplayName, score, type } = entry;
  const [first, ...others] = releases;
  if (first === undefined) return undefined;
  const facts = [
    artist,
    packDisplayName,
    songCount > 0 && counted(songCount, "song"),
    type === RankingEntry_Type.SONG && score > 0 && counted(score, "download"),
  ];
  return {
    name: displayName,
    releases: [first, ...others],
    packRelease: "",
    pack,
    song,
    about: facts.filter(Boolean).join(" · "),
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
