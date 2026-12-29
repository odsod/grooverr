import { HotkeysProvider } from "@tanstack/react-hotkeys";
import { RouterContextProvider } from "@tanstack/react-router";
import { type PropsWithChildren, useEffect } from "react";
import { useFixtureSelect } from "react-cosmos/client";

import { MODES } from "@/mode";
import { router } from "@/router";
import { shortcuts } from "@/shortcuts";

/** Around each fixture: the background of a page, and a choice of the mode. A link leads nowhere. */
export default function Decorator({ children }: PropsWithChildren) {
  const [mode] = useFixtureSelect("mode", { options: [...MODES] });
  useEffect(() => {
    document.documentElement.dataset.mode = mode;
  }, [mode]);
  return (
    <HotkeysProvider appHotkeys={shortcuts}>
      <RouterContextProvider router={router}>
        <div className="backdrop flex min-h-dvh flex-col items-start gap-4 p-4">{children}</div>
      </RouterContextProvider>
    </HotkeysProvider>
  );
}
