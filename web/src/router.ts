import { createRouter } from "@tanstack/react-router";

import { queryClient } from "@/api/client";
import { routeTree } from "@/routeTree.gen";

export const router = createRouter({
  routeTree,
  context: { queryClient },
  // Only what the `validateSearch` of a route gives. Else a value that it refused is still there.
  search: { strict: true },
});

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
