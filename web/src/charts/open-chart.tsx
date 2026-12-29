import { useHotkeys } from "@tanstack/react-hotkeys";

import { ChartDetails } from "@/charts/chart-details";
import { useHearts } from "@/charts/use-hearts";
import { shortcuts } from "@/shortcuts";

type OpenChartProps = { path: string; onOpen: (path: string | undefined) => void };

/** The details of the open chart, with all that a person can do with it. The same on each page. */
export function OpenChart({ path, onOpen }: OpenChartProps) {
  const { hearts, change } = useHearts();
  const heart = hearts?.has(path) ?? false;
  const setHeart = (on: boolean) => change({ chart: path, on });
  useHotkeys([
    // Without the hearts of now, nobody knows what a press means.
    { hotkey: shortcuts.heart, callback: () => hearts && setHeart(!heart) },
    { hotkey: shortcuts.close, callback: () => onOpen(undefined) },
  ]);
  return (
    <ChartDetails
      path={path}
      heart={heart}
      onHeart={hearts ? (_, on) => setHeart(on) : undefined}
      onOpen={(chart) => onOpen(chart.path)}
      onClose={() => onOpen(undefined)}
    />
  );
}
