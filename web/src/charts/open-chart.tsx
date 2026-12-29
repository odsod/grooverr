import { useQuery } from "@connectrpc/connect-query";
import { useHotkeys } from "@tanstack/react-hotkeys";
import { useState } from "react";

import { ChartDetails } from "@/charts/chart-details";
import { useHearts } from "@/charts/use-hearts";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { AddDialog } from "@/playlists/add-dialog";
import { usePreview } from "@/preview/use-preview";
import { shortcuts } from "@/shortcuts";

type OpenChartProps = { path: string; onOpen: (path: string | undefined) => void };

/** The details of the open chart, with all that a person can do with it. The same on each page. */
export function OpenChart({ path, onOpen }: OpenChartProps) {
  const { hearts, change } = useHearts();
  const heart = hearts?.has(path) ?? false;
  const setHeart = (on: boolean) => change({ chart: path, on });
  const [adding, setAdding] = useState<{ song: Song; chart: Chart }>();
  const { data } = useQuery(ChartService.method.getChart, { path });
  const song = data?.steps[0]?.song;
  const { previewed, show, playback, isPlaying } = usePreview();
  const isPreviewed = previewed?.chart === path;
  const play = () => {
    if (isPreviewed) playback.toggle();
    else if (song !== undefined) show({ song, chart: path });
  };
  const options = { enabled: !adding };
  useHotkeys([
    { hotkey: shortcuts.preview, callback: play, options },
    // Without the hearts of now, nobody knows what a press means.
    { hotkey: shortcuts.heart, callback: () => hearts && setHeart(!heart), options },
    { hotkey: shortcuts.close, callback: () => onOpen(undefined), options },
  ]);
  return (
    <>
      <ChartDetails
        path={path}
        isPlaying={isPreviewed && isPlaying}
        onPlay={play}
        heart={heart}
        onHeart={hearts ? (_, on) => setHeart(on) : undefined}
        onAdd={(added, chart) => setAdding({ song: added, chart })}
        onOpen={(chart) => {
          onOpen(chart.path);
          // The arrows follow to the other level, if this song plays.
          if (song !== undefined && previewed?.song === song) show({ song, chart: chart.path });
        }}
        onClose={() => onOpen(undefined)}
      />
      {adding && <AddDialog {...adding} onClose={() => setAdding(undefined)} />}
    </>
  );
}
