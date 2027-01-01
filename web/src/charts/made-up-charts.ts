import { create } from "@bufbuild/protobuf";

import { type Chart, ChartSchema } from "@/gen/api/grooverr/v1/chart_pb";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { SongSchema } from "@/gen/api/grooverr/v1/song_pb";

/** A song that nobody has made, for fixtures. */
export const madeUpSong = create(SongSchema, {
  path: "packs/made-up/songs/glass-runner",
  displayName: "Glass Runner",
  packDisplayName: "Made-up Pack",
});

function chart(id: string, displayName: string, artist: string, difficulty: Difficulty, level: number): Chart {
  return create(ChartSchema, {
    path: `charts/${id}`,
    displayName,
    artist,
    steps: [{ song: madeUpSong.path, difficulty, level }],
    lengthSeconds: 90 + level * 5,
    minBpm: 75,
    maxBpm: 150,
    stats: {
      stepCount: level * 61,
      jumpCount: level * 4,
      handCount: 0,
      holdCount: 12,
      rollCount: 1,
      measureCount: 60,
      timedStreamMeasureCount: level * 2,
      crossoverCount: level * 2,
      footswitchCount: level,
      sideswitchCount: 0,
      jackCount: level,
      bracketCount: level,
      peakNotesPerSecond: level * 0.9,
      meanNotesPerSecond: level * 0.5,
      // As in a real library, easy charts have none.
      ...(level >= 8 && { movementRating: level - 0.63 }),
    },
  });
}

/** Charts that nobody has made, for fixtures. */
export const madeUpCharts = [
  chart("1", "Glass Runner", "The Low Tides", Difficulty.CHALLENGE, 12),
  chart("2", "Glass Runner", "The Low Tides", Difficulty.HARD, 9),
  chart("3", "Neon Harbor", "Kite Parade", Difficulty.MEDIUM, 7),
  chart(
    "4",
    "A Title That Is Much Too Long for the Small Screen of a Phone",
    "An Artist With a Long Name",
    Difficulty.EASY,
    4,
  ),
  chart("5", "Little Lanterns", "Oda North", Difficulty.BEGINNER, 1),
  // Nothing is known about it but its name and level.
  create(ChartSchema, {
    path: "charts/6",
    displayName: "Paper Comet",
    artist: "Ida Volt",
    steps: [{ song: madeUpSong.path, difficulty: Difficulty.EDIT, level: 8 }],
  }),
];
