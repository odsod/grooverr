import { createContext, type ReactNode, use, useMemo, useState, useSyncExternalStore } from "react";

import { Playback } from "@/preview/playback";

/** The paths of what plays. */
type Previewed = { song: string; chart: string };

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
      setPreviewed(next);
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
