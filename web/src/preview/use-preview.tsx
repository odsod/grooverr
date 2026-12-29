import { createContext, type ReactNode, use, useMemo, useState, useSyncExternalStore } from "react";

import type { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { Playback } from "@/preview/playback";

export type Previewed = {
  /** The path of a song in the library, or of a release that a site has. */
  song: string;
  /** The chosen steps, by `keyOf`. If not set, those of `difficulty`. */
  chart?: string | undefined;
  /** It stays from song to song. */
  difficulty?: Difficulty | undefined;
};

type Preview = {
  previewed: Previewed | undefined;
  /** Another level of the same song changes only the arrows, and the music goes on. */
  show: (next: Previewed | undefined) => void;
  playback: Playback;
};

const PreviewContext = createContext<Preview | undefined>(undefined);

/** The preview goes on while a person opens other pages, so it is above them all. */
export function PreviewProvider({ children }: { children: ReactNode }) {
  const [previewed, setPreviewed] = useState<Previewed>();
  const [playback] = useState(() => new Playback());
  // All pages are below this one, and only those that use the preview need to know about a change.
  const value = useMemo(() => {
    const show = (next: Previewed | undefined) => {
      if (!next) playback.stop();
      else if (next.song !== previewed?.song) playback.wait();
      setPreviewed(next && { ...next, difficulty: next.difficulty ?? previewed?.difficulty });
    };
    return { previewed, show, playback };
  }, [previewed, playback]);
  return <PreviewContext value={value}>{children}</PreviewContext>;
}

export function usePreview() {
  const preview = use(PreviewContext);
  if (!preview) throw new Error("there is no PreviewProvider");
  const state = useSyncExternalStore(preview.playback.subscribe, preview.playback.state);
  return { ...preview, ...state };
}
