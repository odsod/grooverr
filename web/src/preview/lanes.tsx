import { cn } from "cn";
import { type ComponentProps, useEffect, useRef, useState } from "react";

import { LevelChoice } from "@/components/level-choice";
import { Select } from "@/components/select";
import type { Steps } from "@/gen/api/grooverr/v1/steps_pb";
import { lanePainter } from "@/preview/draw";
import type { Playback } from "@/preview/playback";
import { useFrame } from "@/preview/use-frame";

const SPEEDS = [200, 250, 300, 350, 400, 450, 500, 550, 600, 650, 700, 750, 800, 900, 1000];
const USUAL_SPEED = 500;
const KEY = "preview-speed";
/** How much later the sound can be than the browser knows, such as in Bluetooth headphones. In milliseconds. */
const DELAYS = Array.from({ length: 61 }, (_, index) => index * 10 - 300);
const DELAY_KEY = "preview-delay";

type LanesProps = {
  /** Not there if the chart cannot be read. */
  steps: Steps | undefined;
  /** All levels to choose from, and the chosen one. */
  levels: ComponentProps<typeof LevelChoice>["levels"];
  chosen: string | undefined;
  onLevel: (chart: string) => void;
  /** If the open song shows its levels beside the arrows. On a phone the arrows cover it. */
  isInPanel?: boolean;
  playback: Pick<Playback, "now">;
};

/** The arrows, which go up to their targets with the music. */
export function Lanes({ steps, levels, chosen, onLevel, isInPanel = false, playback }: LanesProps) {
  const [speed, setSpeed] = useState(() => readOne(SPEEDS, KEY, USUAL_SPEED));
  const [delay, setDelay] = useState(() => readOne(DELAYS, DELAY_KEY, 0));
  return (
    <section
      aria-label="Arrows"
      className="flex h-full flex-col gap-3 border-l bg-card p-3 text-card-foreground md:p-4"
    >
      {/* As high as the tools of the page, so that the arrows start beside the list and the open song. */}
      <div className="flex gap-3">
        <label className="flex min-w-0 flex-1 items-center gap-2 text-muted-foreground">
          <span>Speed</span>
          <Select
            aria-label="Speed of the arrows"
            className="text-foreground"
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
        <label
          className="flex min-w-0 flex-1 items-center gap-2 text-muted-foreground"
          title="For sound that comes late, such as in Bluetooth headphones. Choose more until the arrows fit the claps."
        >
          <span>Delay</span>
          <Select
            aria-label="Delay of the sound"
            className="text-foreground"
            value={delay}
            onChange={({ target: { value } }) => {
              localStorage.setItem(DELAY_KEY, value);
              setDelay(Number(value));
            }}
          >
            {DELAYS.map((each) => (
              <option key={each} value={each}>
                {each} ms
              </option>
            ))}
          </Select>
        </label>
      </div>
      <div className={cn(isInPanel && "md:hidden")}>
        <LevelChoice levels={levels} chosen={chosen} onChoose={onLevel} />
      </div>
      {steps ? (
        <Arrows steps={steps} speed={speed} delay={delay} playback={playback} />
      ) : (
        <p className="grid flex-1 place-items-center text-center text-muted-foreground">
          The arrows of this level cannot be read.
        </p>
      )}
    </section>
  );
}

type ArrowsProps = { steps: Steps; speed: number; delay: number; playback: Pick<Playback, "now"> };

function Arrows({ steps, speed, delay, playback }: ArrowsProps) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const paint = useRef<ReturnType<typeof lanePainter>>(undefined);
  useEffect(() => {
    paint.current = canvas.current ? lanePainter(canvas.current, steps) : undefined;
  }, [steps]);
  useFrame((frame) => paint.current?.({ speed, now: playback.now(frame) - delay / 1000 }));
  // The canvas has no size of its own, or it would push the page.
  return (
    <div className="relative min-h-0 flex-1 overflow-hidden rounded-md bg-lanes">
      <canvas ref={canvas} className="absolute inset-0 size-full" />
    </div>
  );
}

/** What this browser has saved, if it is one of the choices. */
function readOne(choices: number[], key: string, usual: number): number {
  const saved = Number(localStorage.getItem(key) ?? usual);
  return choices.includes(saved) ? saved : usual;
}
