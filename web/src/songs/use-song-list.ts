import { useHotkeys } from "@tanstack/react-hotkeys";

import { usePreviewList } from "@/preview/use-preview-list";
import { shortcuts } from "@/shortcuts";
import type { Opened, OpenSearch } from "@/songs/open-search";
import { chartFurther, type SongWithCharts, stepsIn } from "@/songs/songs";

type SongListOptions = {
  /** Gets more songs. Not set if there are none. */
  onMore?: (() => void) | undefined;
  /** If the keys go through the songs. Not while they move a line. */
  hasKeys?: boolean;
};

/** Lets the keys and the preview go from song to song in a list. */
export function useSongList(
  songs: SongWithCharts[],
  open: OpenSearch,
  onOpen: (next: Opened) => void,
  { onMore, hasKeys = true }: SongListOptions = {},
) {
  const move = (count: number) => {
    const next = chartFurther(songs, open, count);
    if (next !== undefined) onOpen(next);
  };
  const options = { enabled: hasKeys };
  useHotkeys([
    { hotkey: shortcuts.next, callback: () => move(1), options },
    { hotkey: shortcuts.previous, callback: () => move(-1), options },
    { hotkey: shortcuts.nextPage, callback: () => move(10), options },
    { hotkey: shortcuts.previousPage, callback: () => move(-10), options },
    { hotkey: shortcuts.first, callback: () => move(-Infinity), options },
  ]);
  const listed = songs
    // A song without steps in this style cannot be opened either.
    .filter(({ charts }) => charts.length > 0)
    .map(({ song, charts }) => ({
      song: song.path,
      charts: charts.map((chart) => ({ chart: chart.path, difficulty: stepsIn(song, chart)?.difficulty })),
    }));
  usePreviewList(listed, {
    onFollow:
      open.chart === undefined ? undefined : ({ chart, song }) => chart !== undefined && onOpen({ chart, song }),
    onMore,
  });
}
