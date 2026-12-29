import { create } from "@bufbuild/protobuf";

import { madeUpCharts, madeUpSong } from "@/charts/made-up-charts";
import { ListBox } from "@/components/page";
import { SongSchema } from "@/gen/api/grooverr/v1/song_pb";
import { SongRow } from "@/songs/song-row";

const long = create(SongSchema, {
  path: madeUpSong.path,
  displayName: "A Title That Is Much Too Long for the Small Screen of a Phone",
  subtitle: "(Long Mix)",
  artist: "An Artist With a Long Name",
});
const charts = madeUpCharts.slice(0, 5).toReversed();

export default (
  <ListBox>
    <ul>
      <SongRow song={madeUpSong} charts={charts.slice(3)} open={undefined} onOpen={() => {}} />
      <SongRow song={long} charts={charts} open={charts[1]?.path} onOpen={() => {}} />
      <SongRow
        song={madeUpSong}
        charts={charts}
        open={undefined}
        onOpen={() => {}}
        withPack
        levels={{ min: 7, max: 9 }}
      />
      <SongRow song={madeUpSong} charts={[]} open={undefined} onOpen={() => {}} />
    </ul>
  </ListBox>
);
