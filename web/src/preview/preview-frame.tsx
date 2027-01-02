import { cn } from "cn";
import { type ReactNode, useEffect, useState } from "react";

import { describeError, reasonOf } from "@/api/errors";
import { ErrorReason } from "@/gen/api/grooverr/v1/error_reason_pb";
import { clapSound, clapTimes } from "@/preview/clap";
import { Lanes } from "@/preview/lanes";
import { endOf, keyOf } from "@/preview/notes";
import { PreviewBar } from "@/preview/preview-bar";
import { StepGraph } from "@/preview/step-graph";
import { usePreview } from "@/preview/use-preview";
import { useSource } from "@/preview/use-source";
import { usePlayStyle } from "@/songs/play-style";

const CLAPS_KEY = "preview-claps";

/** The page, with the arrows beside it and the bar below it while something plays. */
export function PreviewFrame({ children }: { children: ReactNode }) {
  const { previewed, show, panel, playback, listId, goNext, goPrevious, isPlaying, noSound, seconds } = usePreview();
  const [arrows, setArrows] = useState(true);
  const [claps, setClaps] = useState(() => localStorage.getItem(CLAPS_KEY) === "on");
  const { title, artist, preview, error, isFetching, askAgain } = useSource(previewed?.song);
  const { stepsType: style } = usePlayStyle();
  useEffect(() => {
    if (preview) void playback.load(preview);
  }, [preview, playback]);
  useEffect(() => {
    if (error) playback.fail(() => void askAgain());
  }, [error, playback, askAgain]);
  const isGone = error !== null && reasonOf(error) === ErrorReason.NOT_FOUND;

  const all = preview?.steps.map((each, index) => ({ key: keyOf(each, index), steps: each })) ?? [];
  // A release names no chart, so it starts with the difficulty of the song before.
  const ofStyle = all.filter(({ steps: { stepsType } }) => stepsType === style);
  const usual =
    ofStyle.find(({ steps: { difficulty } }) => difficulty === previewed?.difficulty) ?? ofStyle[0] ?? all[0];
  const chosen = previewed?.chart === undefined ? usual : all.find(({ key }) => key === previewed.chart);
  const steps = chosen?.steps;
  const levels = all.flatMap(({ key, steps: { stepsType, difficulty, level } }) =>
    stepsType === steps?.stepsType ? [{ chart: key, difficulty, level }] : [],
  );
  useEffect(() => {
    playback.setClaps(claps && steps ? clapSound(clapTimes(steps.notes)) : undefined);
  }, [claps, steps, playback]);
  const length = seconds ?? endOf(steps?.notes ?? []);
  return (
    <>
      <div className="relative flex min-h-0 flex-1">
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">{children}</div>
        {previewed && preview && arrows && (
          // A phone has no place beside the page.
          <aside
            className={cn(
              "max-md:absolute max-md:inset-0 max-md:z-30",
              (steps?.columnCount ?? 4) > 5 ? "md:w-120" : "md:w-80",
            )}
          >
            <Lanes
              steps={steps}
              levels={levels}
              chosen={chosen?.key}
              isInPanel={panel !== undefined}
              onLevel={(chart) =>
                // The preview follows what opens there.
                panel
                  ? panel.onLevel(chart)
                  : show({ ...previewed, chart, difficulty: levels.find((level) => level.chart === chart)?.difficulty })
              }
              playback={playback}
            />
          </aside>
        )}
      </div>
      {previewed && (
        <PreviewBar
          title={title}
          artist={artist}
          isPlaying={isPlaying}
          onToggle={() => playback.toggle()}
          moves={listId === undefined ? undefined : { onNext: goNext, onPrevious: goPrevious }}
          arrows={arrows}
          onArrows={() => setArrows(!arrows)}
          claps={claps}
          onClaps={() => {
            localStorage.setItem(CLAPS_KEY, claps ? "off" : "on");
            setClaps(!claps);
          }}
          onClose={() => show(undefined)}
          wait={isFetching ? "Getting the song from its site…" : undefined}
          note={isGone ? "Grooverr does not find this song now." : error ? describeError(error).detail : noSound}
        >
          {length > 0 && <StepGraph steps={steps} seconds={length} playback={playback} />}
        </PreviewBar>
      )}
    </>
  );
}
