import { ChartCard } from "@/charts/chart-details";
import { madeUpCharts, madeUpSong } from "@/charts/made-up-charts";

const [first, second, ...rest] = madeUpCharts;
if (!first || !second) throw new Error("there are no made-up charts");
const unknown = rest.at(-1) ?? first;
const actions = {
  isPlaying: false,
  onPlay: () => {},
  heart: true,
  onHeart: () => {},
  onAdd: () => {},
  onOpen: () => {},
  onClose: () => {},
  onWhole: () => {},
};

export default (
  <div className="flex flex-wrap items-start gap-4">
    <div className="w-80 max-w-full">
      <ChartCard chart={first} song={madeUpSong} others={[second, first]} isWhole {...actions} />
    </div>
    <div className="w-80 max-w-full">
      <ChartCard
        chart={unknown}
        song={undefined}
        others={[]}
        isWhole={false}
        {...actions}
        isPlaying
        onHeart={undefined}
      />
    </div>
  </div>
);
