import { useEffect, useEffectEvent } from "react";

/** Calls `draw` before each picture that the browser shows. */
export function useFrame(draw: () => void) {
  const onFrame = useEffectEvent(draw);
  useEffect(() => {
    let request = 0;
    const next = () => {
      onFrame();
      request = requestAnimationFrame(next);
    };
    next();
    return () => cancelAnimationFrame(request);
  }, []);
}
