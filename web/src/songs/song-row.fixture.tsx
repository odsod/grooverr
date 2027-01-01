import { create } from "@bufbuild/protobuf";

import { change } from "@/api/message";
import { madeUpCharts, madeUpSong } from "@/charts/made-up-charts";
import { ListBox } from "@/components/page";
import { Chart_StepsSchema, ChartSchema } from "@/gen/api/grooverr/v1/chart_pb";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { SongSchema } from "@/gen/api/grooverr/v1/song_pb";
import { SongTable } from "@/songs/song-row";

const long = create(SongSchema, {
  path: "songs/long",
  displayName: "A Title That Is Much Too Long for the Small Screen of a Phone",
  subtitle: "(Long Mix)",
  artist: "An Artist With a Long Name",
});
const charts = madeUpCharts.slice(0, 5).toReversed();

// The same charts as steps of the other song.
const chartsOfLong = charts.map((chart) =>
  change(ChartSchema, chart, {
    steps: chart.steps.map((steps) => change(Chart_StepsSchema, steps, { song: long.path })),
  }),
);
const edits = [11, 12].map((level) =>
  create(ChartSchema, {
    path: `charts/edit-${level}`,
    steps: [{ song: "songs/edits", difficulty: Difficulty.EDIT, level }],
  }),
);
const songs = [
  { song: madeUpSong, charts: charts.slice(3) },
  { song: long, charts: chartsOfLong },
  { song: create(SongSchema, { path: "songs/edits", displayName: "Only Edits", artist: "Ida Volt" }), charts: edits },
  { song: create(SongSchema, { path: "songs/none", displayName: "Paper Comet", artist: "Ida Volt" }), charts: [] },
];

/** Wide, and as narrow as on a phone. */
export default (
  <div className="grid gap-4">
    <ListBox>
      <SongTable name="Songs" songs={songs} open={undefined} onOpen={() => {}} />
    </ListBox>
    <ListBox>
      <SongTable
        name="Songs of many packs"
        songs={songs}
        open={chartsOfLong[1]?.path}
        onOpen={() => {}}
        withPack
        levels={{ min: 7, max: 9 }}
      />
    </ListBox>
    <div className="w-80">
      <SongTable name="Songs on a phone" songs={songs} open={undefined} onOpen={() => {}} />
    </div>
  </div>
);
