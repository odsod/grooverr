import { use, useEffect, useEffectEvent, useId } from "react";

import type { ListedSong, Previewed } from "@/preview/song-list";
import { PreviewContext } from "@/preview/use-preview";

type PreviewListOptions = {
  /** Opens a song in the page when the preview goes to it. Not set if none is open there. */
  onFollow: ((next: Previewed) => void) | undefined;
  /** Gets more songs. Not set if there are none, or while they come. */
  onMore: (() => void) | undefined;
};

/** Lets the preview go from song to song in a list, in the order that shows. */
export function usePreviewList(songs: ListedSong[], { onFollow, onMore }: PreviewListOptions) {
  const id = useId();
  const preview = use(PreviewContext);
  if (!preview) throw new Error("there is no PreviewProvider");
  const { listId, goNext, setShown } = preview;
  useEffect(() => setShown(id, { songs, onFollow }));
  useEffect(() => () => setShown(id, undefined), [id, setShown]);
  // The last song of a page is not the last one of the list.
  const needsMore = listId === id && goNext === undefined && onMore !== undefined;
  const getMore = useEffectEvent(() => onMore?.());
  useEffect(() => {
    if (needsMore) getMore();
  }, [needsMore]);
}
