import { useHotkeys } from "@tanstack/react-hotkeys";
import { useState } from "react";

import { ChartDetails } from "@/charts/chart-details";
import { useHearts } from "@/charts/use-hearts";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { AddDialog } from "@/playlists/add-dialog";
import { shortcuts } from "@/shortcuts";

type OpenChartProps = { path: string; onOpen: (path: string | undefined) => void };

/** The details of the open chart, with all that a person can do with it. The same on each page. */
export function OpenChart({ path, onOpen }: OpenChartProps) {
  const { hearts, change } = useHearts();
  const heart = hearts?.has(path) ?? false;
  const setHeart = (on: boolean) => change({ chart: path, on });
  const [adding, setAdding] = useState<{ song: Song; chart: Chart }>();
  const options = { enabled: !adding };
  useHotkeys([
    // Without the hearts of now, nobody knows what a press means.
    { hotkey: shortcuts.heart, callback: () => hearts && setHeart(!heart), options },
    { hotkey: shortcuts.close, callback: () => onOpen(undefined), options },
  ]);
  return (
    <>
      <ChartDetails
        path={path}
        heart={heart}
        onHeart={hearts ? (_, on) => setHeart(on) : undefined}
        onAdd={(song, chart) => setAdding({ song, chart })}
        onOpen={(chart) => onOpen(chart.path)}
        onClose={() => onOpen(undefined)}
      />
      {adding && <AddDialog {...adding} onClose={() => setAdding(undefined)} />}
    </>
  );
}
