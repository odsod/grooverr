import { create } from "@bufbuild/protobuf";

import { madeUpCharts } from "@/charts/made-up-charts";
import { SongCopiesCard } from "@/charts/song-copies";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { SongSchema } from "@/gen/api/grooverr/v1/song_pb";

const [chart] = madeUpCharts;
if (!chart) throw new Error("there are no made-up charts");

const { EASY, HARD, CHALLENGE, EDIT } = Difficulty;

function copy(packDisplayName: string, text: string, ...levels: [Difficulty, number, boolean][]) {
  const song = create(SongSchema, { path: `packs/${packDisplayName}/songs/glass-runner`, packDisplayName });
  const chips = levels.map(([difficulty, level, isSame]) => ({ path: `charts/${level}`, difficulty, level, isSame }));
  return { song, charts: [], levels: chips, text };
}

const copies = [
  copy("Lantern Cup Extras", "In sync", [EASY, 3, false], [HARD, 9, true], [CHALLENGE, 12, true], [EDIT, 13, false]),
  copy("Summer Mix 4", "MP3 128 kbit/s", [HARD, 9, true]),
  copy("Glass and Steel", "Same as this one", [HARD, 9, true], [CHALLENGE, 12, true]),
  // Only its doubles are the same.
  copy("A Pack With a Name That Is Much Too Long for the Small Screen of a Phone", ""),
];

export default (
  <div className="w-80 max-w-full rounded-lg border bg-card p-3">
    <SongCopiesCard copies={copies} chart={chart} onOpen={() => {}} />
  </div>
);
