import { useQuery } from "@connectrpc/connect-query";
import { useHotkeys } from "@tanstack/react-hotkeys";
import { useState } from "react";

import { ChartDetails } from "@/charts/chart-details";
import { useHearts } from "@/charts/use-hearts";
import { ErrorNotice } from "@/components/notice";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { AddDialog } from "@/playlists/add-dialog";
import { useLevelPanel } from "@/preview/use-level-panel";
import { usePlay } from "@/preview/use-play";
import { shortcuts } from "@/shortcuts";
import { CLOSED, type Opened } from "@/songs/open-search";

type OpenChartProps = { path: string; song: string | undefined; onOpen: (next: Opened) => void };

/** The details of the open chart, with all that a person can do with it. The same on each page. */
export function OpenChart({ path, song, onOpen }: OpenChartProps) {
  const { hearts, error, change } = useHearts();
  const heart = hearts?.has(path) ?? false;
  const setHeart = (on: boolean) => change({ paths: [path], on });
  const [adding, setAdding] = useState<{ song: Song; chart: Chart }>();
  const { data } = useQuery(ChartService.method.getChart, { path });
  const steps = data?.steps.find((each) => each.song === song) ?? data?.steps[0];
  const { play, isPlaying } = usePlay(steps && { song: steps.song, chart: path, difficulty: steps.difficulty });
  const openLevel = (chart: string) => onOpen({ chart, song: steps?.song });
  // The steps are not there for a moment after each choice, but the song is.
  useLevelPanel(steps?.song ?? song, openLevel);
  const options = { enabled: !adding };
  useHotkeys([
    { hotkey: shortcuts.preview, callback: play, options },
    // Without the hearts of now, nobody knows what a press means.
    { hotkey: shortcuts.heart, callback: () => hearts && setHeart(!heart), options },
    { hotkey: shortcuts.close, callback: () => onOpen(CLOSED), options },
  ]);
  return (
    <>
      {error && <ErrorNotice error={error} />}
      <ChartDetails
        path={path}
        ofSong={steps?.song}
        isPlaying={isPlaying}
        onPlay={play}
        heart={heart}
        onHeart={hearts ? (_, on) => setHeart(on) : undefined}
        onAdd={(added, chart) => setAdding({ song: added, chart })}
        onOpen={openLevel}
        onOpenCopy={onOpen}
        onClose={() => onOpen(CLOSED)}
      />
      {adding && <AddDialog {...adding} onClose={() => setAdding(undefined)} />}
    </>
  );
}
