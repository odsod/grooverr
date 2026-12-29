import { type ComponentProps, useRef, useState } from "react";

import { LevelChoice } from "@/components/level-choice";
import { Select } from "@/components/select";
import type { Steps } from "@/gen/api/grooverr/v1/steps_pb";
import { draw } from "@/preview/draw";
import type { Playback } from "@/preview/playback";
import { useFrame } from "@/preview/use-frame";

const SPEEDS = [200, 250, 300, 350, 400, 450, 500, 550, 600, 650, 700, 750, 800, 900, 1000];
const USUAL_SPEED = 500;
const KEY = "preview-speed";

type LanesProps = {
  /** Not there if the chart cannot be read. */
  steps: Steps | undefined;
  /** All levels to choose from, and the chosen one. */
  levels: ComponentProps<typeof LevelChoice>["levels"];
  chosen: string | undefined;
  onLevel: (chart: string) => void;
  playback: Pick<Playback, "now">;
};

/** The arrows, which go up to their targets with the music. */
export function Lanes({ steps, levels, chosen, onLevel, playback }: LanesProps) {
  const [speed, setSpeed] = useState(() => readSpeed(localStorage.getItem(KEY)));
  return (
    <section aria-label="Arrows" className="flex h-full flex-col gap-2 border-l bg-card p-3 text-card-foreground">
      <LevelChoice levels={levels} chosen={chosen} onChoose={onLevel} />
      {steps ? (
        <Arrows steps={steps} speed={speed} playback={playback} />
      ) : (
        <p className="grid flex-1 place-items-center text-center text-muted-foreground">
          The arrows of this level cannot be read.
        </p>
      )}
      <label className="flex items-center gap-2 text-muted-foreground">
        <span className="flex-1">Speed of the arrows</span>
        <Select
          className="w-24 text-foreground"
          value={speed}
          onChange={({ target: { value } }) => {
            localStorage.setItem(KEY, value);
            setSpeed(Number(value));
          }}
        >
          {SPEEDS.map((each) => (
            <option key={each} value={each}>
              C{each}
            </option>
          ))}
        </Select>
      </label>
    </section>
  );
}

function Arrows({ steps, speed, playback }: { steps: Steps; speed: number; playback: Pick<Playback, "now"> }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useFrame(() => {
    if (canvas.current) draw(canvas.current, { steps, speed, now: playback.now() });
  });
  // The canvas has no size of its own, or it would push the page.
  return (
    <div className="relative min-h-0 flex-1 overflow-hidden rounded-md bg-lanes">
      <canvas ref={canvas} className="absolute inset-0 size-full" />
    </div>
  );
}

function readSpeed(saved: string | null): number {
  const speed = Number(saved);
  return SPEEDS.includes(speed) ? speed : USUAL_SPEED;
}
