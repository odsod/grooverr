import type { QueryClient } from "@tanstack/react-query";
import { createRootRouteWithContext, type ErrorComponentProps, Link, Outlet, useRouter } from "@tanstack/react-router";

import { ErrorNotice, Notice } from "@/components/notice";
import { Button } from "@/components/ui/button";

export const Route = createRootRouteWithContext<{ queryClient: QueryClient }>()({
  component: Outlet,
  errorComponent: Failed,
  notFoundComponent: () => (
    <main className="backdrop grid min-h-dvh place-items-center p-4">
      <Notice
        title="There is no such page"
        className="w-full max-w-md"
        action={
          <Button asChild variant="outline">
            <Link to="/library">Go to the library</Link>
          </Button>
        }
      />
    </main>
  ),
});

function Failed({ error }: ErrorComponentProps) {
  const router = useRouter();
  const retry = (
    <Button variant="outline" onClick={() => void router.invalidate()}>
      Try again
    </Button>
  );
  return (
    <main className="backdrop grid min-h-dvh place-items-center p-4">
      <ErrorNotice error={error} action={retry} className="w-full max-w-md" />
    </main>
  );
}
