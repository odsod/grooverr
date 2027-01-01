import { useRef } from "react";

import { lengthText } from "@/charts/format";
import type { Steps } from "@/gen/api/grooverr/v1/steps_pb";
import { density } from "@/preview/notes";
import type { Playback } from "@/preview/playback";
import { useFrame } from "@/preview/use-frame";

const PARTS = 120;

type StepGraphProps = {
  steps: Steps | undefined;
  /** How long the song is. */
  seconds: number;
  playback: Pick<Playback, "now" | "seek">;
};

/** Where the steps are in the song, and where the music is. A press goes there. */
export function StepGraph({ steps, seconds, playback }: StepGraphProps) {
  const slider = useRef<HTMLInputElement>(null);
  const line = useRef<HTMLSpanElement>(null);
  const time = useRef<HTMLSpanElement>(null);
  // Outside React, because this changes with each picture.
  useFrame((frame) => {
    const now = Math.min(playback.now(frame), seconds);
    if (slider.current) {
      slider.current.value = String(now);
      slider.current.ariaValueText = `${lengthText(Math.floor(now))} of ${lengthText(Math.round(seconds))}`;
    }
    if (line.current) line.current.style.left = `${(now / seconds) * 100}%`;
    if (time.current) time.current.textContent = lengthText(Math.floor(now));
  });
  const path = density(steps?.notes ?? [], seconds, PARTS)
    .map((height, part) => `M${part} 1V${1 - height}H${part + 1}V1Z`)
    .join("");
  return (
    <div className="flex min-w-0 flex-1 items-center gap-2 text-xs text-muted-foreground tabular-nums">
      <span ref={time} className="w-8 text-right" />
      <div className="relative h-9 min-w-0 flex-1 rounded-sm bg-muted has-focus-visible:ring-2 has-focus-visible:ring-ring">
        <svg viewBox={`0 0 ${PARTS} 1`} preserveAspectRatio="none" aria-hidden className="size-full text-primary">
          <path d={path} fill="currentColor" opacity="0.6" />
        </svg>
        <span ref={line} className="absolute inset-y-0 w-0.5 bg-foreground" />
        <input
          ref={slider}
          type="range"
          aria-label="Place in the song"
          min={0}
          max={seconds}
          step="any"
          defaultValue={0}
          onChange={({ target: { value } }) => playback.seek(Number(value))}
          className="absolute inset-0 size-full cursor-pointer opacity-0"
        />
      </div>
      <span className="w-8">{lengthText(Math.round(seconds))}</span>
    </div>
  );
}
