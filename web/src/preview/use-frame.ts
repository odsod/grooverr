import { useEffect, useEffectEvent } from "react";

/** Calls `draw` before each picture that the browser shows, with the time of that picture in milliseconds. */
export function useFrame(draw: (time: number) => void) {
  const onFrame = useEffectEvent(draw);
  useEffect(() => {
    let request = 0;
    const next = (time: number) => {
      onFrame(time);
      request = requestAnimationFrame(next);
    };
    next(performance.now());
    return () => cancelAnimationFrame(request);
  }, []);
}
