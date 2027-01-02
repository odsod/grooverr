import { replaceEqualDeep } from "@tanstack/react-query";
import { createContext, type ReactNode, use, useMemo, useRef, useState, useSyncExternalStore } from "react";

import { Playback } from "@/preview/playback";
import { type ListedSong, placeBeside, placeIn, type Previewed, previewOf } from "@/preview/song-list";

/** A list of songs that is on the page now. */
type ShownList = {
  songs: ListedSong[];
  /** Opens the song in the page too. Not set if none is open there. */
  onFollow: ((next: Previewed) => void) | undefined;
};

/** The open song on the page, with all its levels. */
type LevelPanel = { song: string; onLevel: (chart: string) => void };

/** The list that the preview came from. It stays when a person opens another page. */
type OwnList = { id: string; songs: ListedSong[]; place: number };

type Preview = {
  previewed: Previewed | undefined;
  /** Another level of the same song changes only the arrows, and the music goes on. */
  show: (next: Previewed | undefined) => void;
  playback: Playback;
  /** The ID of the list that the preview came from. */
  listId: string | undefined;
  /** Each is not set if there is no other song. */
  goNext: (() => void) | undefined;
  goPrevious: (() => void) | undefined;
  /** Says what a list on the page has now, or that it is gone. */
  setShown: (id: string, list: ShownList | undefined) => void;
  /** Only if it is open for the song that plays. */
  panel: LevelPanel | undefined;
  setPanel: (panel: LevelPanel | undefined) => void;
};

export const PreviewContext = createContext<Preview | undefined>(undefined);

/** The preview goes on while a person opens other pages, so it is above them all. */
export function PreviewProvider({ children }: { children: ReactNode }) {
  const [previewed, setPreviewed] = useState<Previewed>();
  const [list, setList] = useState<OwnList>();
  const [openPanel, setPanel] = useState<LevelPanel>();
  const [playback] = useState(() => new Playback());
  const shown = useRef(new Map<string, ShownList>());
  const [setShown] = useState(() => (id: string, next: ShownList | undefined) => {
    if (!next) {
      shown.current.delete(id);
      return;
    }
    shown.current.set(id, next);
    // It can have more songs now, or another order.
    setList((now) => (now?.id === id ? replaceEqualDeep(now, { ...now, songs: next.songs }) : now));
  });
  // All pages are below this one, and only those that use the preview need to know about a change.
  const value = useMemo(() => {
    const start = (next: Previewed) => {
      if (next.song !== previewed?.song) playback.wait();
      setPreviewed({ ...next, difficulty: next.difficulty ?? previewed?.difficulty });
    };
    const show = (next: Previewed | undefined) => {
      if (!next) {
        playback.stop();
        setPreviewed(undefined);
        setList(undefined);
        return;
      }
      if (next.song !== previewed?.song || !list) {
        const has = (id: string) => placeIn(shown.current.get(id)?.songs ?? [], next) !== -1;
        // Two lists on the page can have it, such as an open pack and the results.
        const id = list && has(list.id) ? list.id : [...shown.current.keys()].find(has);
        const songs = id === undefined ? undefined : shown.current.get(id)?.songs;
        setList(id === undefined || !songs ? undefined : { id, songs, place: placeIn(songs, next) });
      }
      start(next);
    };
    const goTo = (step: 1 | -1) => {
      if (!list || !previewed) return undefined;
      const place = placeBeside(list.songs, placeIn(list.songs, previewed, list.place), step);
      const listed = place === undefined ? undefined : list.songs[place];
      if (place === undefined || !listed) return undefined;
      return () => {
        const next = previewOf(listed, previewed.difficulty);
        setList({ ...list, place });
        start(next);
        shown.current.get(list.id)?.onFollow?.(next);
      };
    };
    const panel = openPanel?.song === previewed?.song ? openPanel : undefined;
    const moves = { goNext: goTo(1), goPrevious: goTo(-1) };
    return { previewed, show, playback, listId: list?.id, ...moves, setShown, panel, setPanel };
  }, [previewed, list, playback, setShown, openPanel]);
  return <PreviewContext value={value}>{children}</PreviewContext>;
}

export function usePreview() {
  const preview = use(PreviewContext);
  if (!preview) throw new Error("there is no PreviewProvider");
  const state = useSyncExternalStore(preview.playback.subscribe, preview.playback.state);
  return { ...preview, ...state };
}
