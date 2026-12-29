import { HotkeysProvider } from "@tanstack/react-hotkeys";
import { type PropsWithChildren, useEffect } from "react";
import { useFixtureSelect } from "react-cosmos/client";

import { MODES } from "@/mode";
import { shortcuts } from "@/shortcuts";

/** Around each fixture: the background of a page, and a choice of the mode. */
export default function Decorator({ children }: PropsWithChildren) {
  const [mode] = useFixtureSelect("mode", { options: [...MODES] });
  useEffect(() => {
    document.documentElement.dataset.mode = mode;
  }, [mode]);
  return (
    <HotkeysProvider appHotkeys={shortcuts}>
      <div className="backdrop flex min-h-dvh flex-col items-start gap-4 p-4">{children}</div>
    </HotkeysProvider>
  );
}
