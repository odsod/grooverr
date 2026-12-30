import { createRouterTransport } from "@connectrpc/connect";
import { TransportProvider } from "@connectrpc/connect-query";
import { HotkeysProvider } from "@tanstack/react-hotkeys";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { RouterContextProvider } from "@tanstack/react-router";
import { type PropsWithChildren, useEffect } from "react";
import { useFixtureSelect } from "react-cosmos/client";

import { MODES } from "@/mode";
import { router } from "@/router";
import { shortcuts } from "@/shortcuts";

/** No fixture has a server, so each call fails at once. */
const nothing = createRouterTransport(() => {});
const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });

/** Around each fixture: the background of a page, and a choice of the mode. A link leads nowhere. */
export default function Decorator({ children }: PropsWithChildren) {
  const [mode] = useFixtureSelect("mode", { options: [...MODES] });
  useEffect(() => {
    document.documentElement.dataset.mode = mode;
  }, [mode]);
  return (
    <TransportProvider transport={nothing}>
      <QueryClientProvider client={queryClient}>
        <HotkeysProvider appHotkeys={shortcuts}>
          <RouterContextProvider router={router}>
            <div className="backdrop flex min-h-dvh flex-col items-start gap-4 p-4">{children}</div>
          </RouterContextProvider>
        </HotkeysProvider>
      </QueryClientProvider>
    </TransportProvider>
  );
}
