import { create } from "@bufbuild/protobuf";

import { PackSchema } from "@/gen/api/grooverr/v1/pack_pb";
import {
  type Song,
  Song_AudioFormat as AudioFormat,
  Song_SimfileFormat as SimfileFormat,
  Song_SyncMeasurement_State as State,
  SongSchema,
} from "@/gen/api/grooverr/v1/song_pb";
import { Sync } from "@/gen/api/grooverr/v1/sync_pb";

/** A pack that nobody has made, for fixtures and tests. */
export const madeUpPack = create(PackSchema, {
  path: "packs/neon-harbor-mix",
  displayName: "Neon Harbor Mix",
  sync: Sync.SYNC_UNKNOWN,
});

/** How long its arrows are before the music, and how clear that is. */
export function songWith(displayName: string, early: number, confidence = 0.9, offsetSeconds = -0.1): Song {
  const clear = Math.abs(early) <= 4 ? State.IN_SYNC : State.OUT_OF_SYNC;
  return create(SongSchema, {
    path: `${madeUpPack.path}/songs/${displayName.toLowerCase().replaceAll(" ", "-")}`,
    displayName,
    artist: "Kite Parade",
    offsetSeconds,
    audioFormat: AudioFormat.OGG_VORBIS,
    audioBitrateKbps: 192,
    simfileFormat: SimfileFormat.SSC,
    syncMeasurement: {
      state: confidence < 0.8 ? State.UNCERTAIN : clear,
      biasSeconds: early / 1000,
      offsetSeconds: Math.round(offsetSeconds * 1000 - early) / 1000,
      confidence,
    },
  });
}

/** One that Grooverr has not looked at, and one that it cannot measure. */
export function songWithout(displayName: string, problem?: string): Song {
  return create(SongSchema, {
    path: `${madeUpPack.path}/songs/${displayName.toLowerCase().replaceAll(" ", "-")}`,
    displayName,
    artist: "Low Harbor",
    offsetSeconds: -0.215,
    ...(problem !== undefined && {
      syncMeasurement: { problems: [{ file: "song.sm", message: `\`song.sm\` ${problem}.` }] },
    }),
  });
}

/** One in each state: early, late, right, not sure, not checked, and without music. */
export const madeUpSongs = [
  songWith("Amber Tide", 9.1),
  songWith("Glass Motorway", -14.2),
  songWith("Drift Protocol", 0.6),
  songWith("Ninth Floor", 6.8, 0.55),
  songWithout("Paper Satellites"),
  songWithout("Slow Thunder", "has no music file"),
];
