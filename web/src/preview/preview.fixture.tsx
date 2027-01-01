import { create } from "@bufbuild/protobuf";

import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { type Steps, Steps_Note_Type as Type, StepsSchema } from "@/gen/api/grooverr/v1/steps_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { Lanes } from "@/preview/lanes";
import { PreviewBar } from "@/preview/preview-bar";
import { StepGraph } from "@/preview/step-graph";

const PARTS = [4, 16, 8, 16, 12, 24, 32, 48, 64, 192] as const;
const TYPES = [Type.TAP, Type.TAP, Type.HOLD, Type.TAP, Type.MINE, Type.ROLL, Type.TAP, Type.LIFT, Type.TAP, Type.TAP];
const playback = { now: () => 1.02, seek: () => {} };
const nothing = () => {};

/** Each color, a hold, a roll, a mine and a lift. */
function madeUpSteps(chart: string, columnCount: number): Steps {
  const step = (index: number) => ({
    type: TYPES[index % TYPES.length] ?? Type.TAP,
    column: (index * 3) % columnCount,
    startOffsetSeconds: 0.9 + index * 0.12,
    ...([2, 5].includes(index % 10) && { endOffsetSeconds: 1.3 + index * 0.12 }),
    quantization: PARTS[index % PARTS.length] ?? 4,
  });
  return create(StepsSchema, {
    chart,
    stepsType: columnCount === 8 ? StepsType.DANCE_DOUBLE : StepsType.DANCE_SINGLE,
    difficulty: Difficulty.HARD,
    level: 9,
    columnCount,
    beatOffsetsSeconds: Array.from({ length: 12 }, (_, beat) => beat / 2),
    notes: Array.from({ length: 40 }, (_, index) => step(index)),
  });
}

const singles = madeUpSteps("charts/1", 4);
const doubles = madeUpSteps("charts/2", 8);
const bar = {
  title: "Neon Harbor",
  artist: "Kite Parade",
  onToggle: nothing,
  onArrows: nothing,
  claps: false,
  onClaps: nothing,
  onClose: nothing,
};
const lanes = { onLevel: nothing, playback };

export default (
  <div className="grid gap-4">
    <PreviewBar {...bar} isPlaying arrows moves={{ onNext: nothing, onPrevious: nothing }}>
      <StepGraph steps={singles} seconds={6} playback={playback} />
    </PreviewBar>
    <PreviewBar
      {...bar}
      isPlaying={false}
      arrows={false}
      moves={{ onNext: nothing, onPrevious: undefined }}
      note="This song has no music."
    >
      <StepGraph steps={undefined} seconds={95} playback={playback} />
    </PreviewBar>
    <PreviewBar {...bar} isPlaying arrows claps wait="Getting the song from its site…">
      {null}
    </PreviewBar>
    <div className="flex h-120 flex-wrap gap-4">
      <Lanes {...lanes} steps={singles} levels={[singles]} chosen="charts/1" />
      <div className="w-120">
        <Lanes {...lanes} steps={doubles} levels={[doubles]} chosen="charts/2" />
      </div>
      <Lanes {...lanes} steps={undefined} levels={[]} chosen={undefined} />
    </div>
  </div>
);
