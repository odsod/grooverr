import { useHotkeys } from "@tanstack/react-hotkeys";

import { shortcuts } from "@/shortcuts";
import { chartFurther, type SongWithCharts } from "@/songs/songs";

/** The keys that go from song to song in a list. */
export function useSongKeys(songs: SongWithCharts[], open: string | undefined, onOpen: (chart: string) => void) {
  const move = (count: number) => {
    const next = chartFurther(songs, open, count);
    if (next !== undefined) onOpen(next);
  };
  useHotkeys([
    { hotkey: shortcuts.next, callback: () => move(1) },
    { hotkey: shortcuts.previous, callback: () => move(-1) },
    { hotkey: shortcuts.nextPage, callback: () => move(10) },
    { hotkey: shortcuts.previousPage, callback: () => move(-10) },
    { hotkey: shortcuts.first, callback: () => move(-Infinity) },
  ]);
}
