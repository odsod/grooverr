import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { isProbablyItg, syncOf, toMilliseconds } from "@/sync/sync-words";

/** How the new offsets of a pack are chosen. With `pack`, no song gets one. */
export type Choice = "measured" | "itg" | "pack";

const ITG_SECONDS = 0.009;

/** If a song changes, as long as the person says nothing else. */
export function defaultTick(song: Song, choice: Choice): boolean {
  switch (choice) {
    case "measured":
      return syncOf(song) === "off";
    case "itg":
      return isProbablyItg(song);
    default:
      return false;
  }
}

/** The offset that a song gets. One that is not measured keeps its own, until a person types another. */
export function newOffset({ offsetSeconds, syncMeasurement }: Song, choice: Choice): number {
  if (choice === "itg") return toMilliseconds(offsetSeconds - ITG_SECONDS);
  const isMeasured = syncMeasurement && syncMeasurement.problems.length === 0;
  return isMeasured ? syncMeasurement.offsetSeconds : offsetSeconds;
}

/** The songs that stay as they are, and that nobody knows to be right. */
export function notHeard(songs: Song[], isTicked: (song: Song) => boolean): Song[] {
  return songs.filter((song) => !isTicked(song) && syncOf(song) !== "in");
}
