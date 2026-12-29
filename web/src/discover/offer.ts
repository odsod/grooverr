import { counted } from "@/components/counted";
import type { RankingEntry } from "@/gen/api/grooverr/v1/ranking_entry_pb";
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
export function ofEntry({ displayName, releases, pack, songCount }: RankingEntry): Offer | undefined {
  const [first, ...others] = releases;
  if (first === undefined) return undefined;
  const about = songCount > 0 ? counted(songCount, "song") : "";
  return { name: displayName, releases: [first, ...others], packRelease: "", pack, song: "", about };
}

/** The packs of the charts of an event, the one with the most of them first. A site has files of packs, and not of charts. */
export function ofEvent(entries: RankingEntry[]): Offer[] {
  return [...Map.groupBy(entries, ({ releases: [first = ""] }) => first).values()]
    .toSorted((a, b) => b.length - a.length)
    .flatMap((charts) => {
      const offer = charts[0] && ofEntry(charts[0]);
      if (!offer || !charts[0]) return [];
      return { ...offer, name: charts[0].packDisplayName, about: `${counted(charts.length, "chart")} of the event` };
    });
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
