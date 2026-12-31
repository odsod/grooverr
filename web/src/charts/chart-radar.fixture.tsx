import { create, type MessageInitShape } from "@bufbuild/protobuf";

import { ChartRadar } from "@/charts/chart-radar";
import { type Chart_StatsSchema, ChartSchema } from "@/gen/api/grooverr/v1/chart_pb";

type Stats = MessageInitShape<typeof Chart_StatsSchema>;

const noFeet = {
  stepCount: 500,
  peakNotesPerSecond: 9.1,
  measureCount: 100,
  timedStreamMeasureCount: 12,
  holdCount: 40,
  rollCount: 5,
  jumpCount: 65,
};
const mixed = {
  ...noFeet,
  crossoverCount: 20,
  footswitchCount: 30,
  sideswitchCount: 2,
  jackCount: 8,
  bracketCount: 20,
};
const none = { holdCount: 0, rollCount: 0, jumpCount: 0, crossoverCount: 0 };
const noTricks = { footswitchCount: 0, sideswitchCount: 0, jackCount: 0, bracketCount: 0 };

const charts: [name: string, stats: Stats | undefined][] = [
  ["Mixed", mixed],
  ["Only stream", { ...mixed, ...none, ...noTricks, peakNotesPerSecond: 5.6, timedStreamMeasureCount: 78 }],
  ["Holds above the edge", { ...mixed, ...noTricks, holdCount: 200, timedStreamMeasureCount: 0 }],
  ["Feet not known", noFeet],
  ["No steps", { stepCount: 0 }],
  ["Not counted", undefined],
];

export default (
  <div className="flex flex-wrap items-start gap-4">
    {charts.map(([name, stats]) => (
      <section key={name} className="grid w-80 gap-2 rounded-lg border bg-card p-3 text-card-foreground">
        <h2 className="font-display">{name}</h2>
        <ChartRadar chart={create(ChartSchema, stats ? { stats } : {})} />
      </section>
    ))}
  </div>
);
