import "@/styles/app.css";
import { TransportProvider } from "@connectrpc/connect-query";
import { HotkeysProvider } from "@tanstack/react-hotkeys";
import { QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { queryClient, transport } from "@/api/client";
import { savedMode, setMode } from "@/mode";
import { router } from "@/router";
import { shortcuts } from "@/shortcuts";

setMode(savedMode());

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root");
createRoot(root).render(
  <StrictMode>
    <TransportProvider transport={transport}>
      <QueryClientProvider client={queryClient}>
        <HotkeysProvider appHotkeys={shortcuts}>
          <RouterProvider router={router} />
        </HotkeysProvider>
      </QueryClientProvider>
    </TransportProvider>
  </StrictMode>,
);
