import { use, useEffect, useRef } from "react";

import { PreviewContext } from "@/preview/use-preview";

/** Says that the page shows the levels of this song, so that they are not beside the arrows too. */
export function useLevelPanel(song: string | undefined, onLevel: (chart: string) => void) {
  const preview = use(PreviewContext);
  if (!preview) throw new Error("there is no PreviewProvider");
  const { setPanel } = preview;
  const latest = useRef(onLevel);
  useEffect(() => {
    latest.current = onLevel;
  });
  useEffect(() => {
    if (song === undefined) return undefined;
    setPanel({ song, onLevel: (chart) => latest.current(chart) });
    return () => setPanel(undefined);
  }, [song, setPanel]);
}
