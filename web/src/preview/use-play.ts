import { useEffect, useEffectEvent } from "react";

import { type Previewed, usePreview } from "@/preview/use-preview";

/** Plays or stops one song. Not set if it has no preview. */
export function usePlayButton(open: Previewed | undefined) {
  const { previewed, show, playback, isPlaying } = usePreview();
  const isPreviewed =
    open !== undefined && previewed?.song === open.song && (open.chart === undefined || previewed.chart === open.chart);
  const play = () => {
    if (isPreviewed) playback.toggle();
    else if (open) show(open);
  };
  return { play, isPlaying: isPreviewed && isPlaying };
}

/** Plays what is open. Not set while it is not known, or if it has no preview. */
export function usePlay(open: Previewed | undefined) {
  const { previewed, show, isPlaying } = usePreview();
  const { song, chart, difficulty } = open ?? {};
  // While something plays, one press on another song is enough to hear it. The list only changes the address, so this is no
  // answer to a click here.
  const follow = useEffectEvent((next: Previewed) => {
    if (isPlaying || previewed?.song === next.song) show(next);
  });
  useEffect(() => {
    if (song !== undefined) follow({ song, chart, difficulty });
  }, [song, chart, difficulty]);
  return usePlayButton(open);
}
