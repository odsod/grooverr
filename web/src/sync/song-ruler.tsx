import { SyncRuler } from "@/components/sync-ruler";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { syncOf } from "@/sync/sync-words";

const TONES = { in: "right", off: "off", unsure: "unsure" } as const;

/** Nothing if the song is not measured. */
export function SongRuler({ song, withWords = false }: { song: Song; withWords?: boolean }) {
  const state = syncOf(song);
  if (state === "unchecked" || state === "cannot") return null;
  const early = (song.syncMeasurement?.biasSeconds ?? 0) * 1000;
  return <SyncRuler early={early} tone={TONES[state]} withWords={withWords} />;
}
