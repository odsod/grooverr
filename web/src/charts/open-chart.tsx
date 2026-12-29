import { useQuery } from "@connectrpc/connect-query";
import { useHotkeys } from "@tanstack/react-hotkeys";
import { useEffect, useEffectEvent, useState } from "react";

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
  // While something plays, one press on another song is enough to hear it. The list only changes the address, so this is no
  // answer to a click here.
  const follow = useEffectEvent((next: { song: string; chart: string }) => {
    if (isPlaying || previewed?.song === next.song) show(next);
  });
  useEffect(() => {
    if (song !== undefined) follow({ song, chart: path });
  }, [path, song]);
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
        onOpen={(chart) => onOpen(chart.path)}
        onClose={() => onOpen(undefined)}
      />
      {adding && <AddDialog {...adding} onClose={() => setAdding(undefined)} />}
    </>
  );
}
