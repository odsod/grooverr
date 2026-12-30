import { create } from "@bufbuild/protobuf";

import { LevelBars } from "@/components/level-bars";
import { LevelCountSchema } from "@/gen/api/grooverr/v1/level_count_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";

const levels = (counts: Record<number, number>, stepsType = StepsType.DANCE_SINGLE) =>
  Object.entries(counts).map(([level, chartCount]) =>
    create(LevelCountSchema, { stepsType, level: Number(level), chartCount }),
  );
const wide = levels({ 1: 12, 3: 20, 5: 22, 7: 25, 8: 9, 9: 24, 10: 16, 11: 11, 12: 6, 13: 1 });

export default (
  <div className="flex w-48 flex-col gap-4 rounded-lg border bg-card p-4">
    <LevelBars levels={wide} />
    <LevelBars levels={wide} min={9} max={11} />
    <LevelBars levels={levels({ 14: 2, 15: 9, 17: 8, 21: 3, 26: 1 })} min={15} />
    <LevelBars levels={levels({ 9: 14 })} />
    <LevelBars levels={[...levels({ 9: 3 }), ...levels({ 6: 4, 8: 12, 11: 5 }, StepsType.DANCE_DOUBLE)]} />
    <p className="text-xs text-muted-foreground">No bars show when no site knows the levels.</p>
    <LevelBars levels={[]} />
  </div>
);
