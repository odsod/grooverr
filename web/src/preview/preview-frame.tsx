import { useQuery } from "@connectrpc/connect-query";
import { cn } from "cn";
import { type ReactNode, useEffect, useState } from "react";

import { describeError } from "@/api/errors";
import { SongService } from "@/gen/api/grooverr/v1/song_service_pb";
import { Lanes } from "@/preview/lanes";
import { endOf } from "@/preview/notes";
import { PreviewBar } from "@/preview/preview-bar";
import { StepGraph } from "@/preview/step-graph";
import { usePreview } from "@/preview/use-preview";

/** The page, with the arrows beside it and the bar below it while something plays. */
export function PreviewFrame({ children }: { children: ReactNode }) {
  const { previewed, show, playback, isPlaying, noSound, seconds } = usePreview();
  const [arrows, setArrows] = useState(true);
  const path = previewed?.song ?? "";
  const options = { enabled: previewed !== undefined };
  const { data: song } = useQuery(SongService.method.getSong, { path }, options);
  const { data: preview, error } = useQuery(
    SongService.method.getSongPreview,
    { path: `${path}/preview` },
    // The same answer for as long as it plays, or the music would start again.
    { ...options, staleTime: Infinity },
  );
  useEffect(() => {
    if (preview) playback.load(preview.audioUrl, preview.sampleOffsetSeconds);
  }, [preview, playback]);

  const steps = preview?.steps.find(({ chart }) => chart === previewed?.chart);
  const levels = preview?.steps.filter(({ stepsType, chart }) => chart !== "" && stepsType === steps?.stepsType) ?? [];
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
              (steps?.columnCount ?? 4) > 5 ? "md:w-120" : "md:w-72",
            )}
          >
            <Lanes
              steps={steps}
              levels={levels}
              onLevel={(chart) => show({ song: previewed.song, chart })}
              playback={playback}
              onHide={() => setArrows(false)}
            />
          </aside>
        )}
      </div>
      {previewed && (
        <PreviewBar
          title={song?.displayName ?? ""}
          artist={song?.artist ?? ""}
          isPlaying={isPlaying}
          onToggle={() => playback.toggle()}
          arrows={arrows}
          onArrows={() => setArrows(!arrows)}
          onClose={() => show(undefined)}
          note={error ? describeError(error).title : noSound}
        >
          {length > 0 && <StepGraph steps={steps} seconds={length} playback={playback} />}
        </PreviewBar>
      )}
    </>
  );
}
