import { createFileRoute, redirect } from "@tanstack/react-router";

import { isSignedOut, meQuery } from "@/api/client";
import { reasonOf } from "@/api/errors";
import { ErrorReason } from "@/gen/api/grooverr/v1/error_reason_pb";
import { LoginForm } from "@/login/login-form";
import { SetupForm } from "@/login/setup-form";

export const Route = createFileRoute("/login")({
  validateSearch: ({ next }: Record<string, unknown>): { next?: string } => (isOwnPage(next) ? { next } : {}),
  beforeLoad: async ({ context, search }) => {
    try {
      await context.queryClient.fetchQuery({ ...meQuery, staleTime: 0 });
    } catch (error) {
      if (isSignedOut(error)) return { isFirstStart: reasonOf(error) === ErrorReason.NO_USER };
      throw error;
    }
    throw redirect({ href: search.next ?? "/library" });
  },
  component: Login,
});

/** Only a page of Grooverr. A link to the login must not lead to another site. */
function isOwnPage(next: unknown): next is string {
  return typeof next === "string" && URL.parse(next, window.location.origin)?.origin === window.location.origin;
}

function Login() {
  const { isFirstStart } = Route.useRouteContext();
  const { next = "/library" } = Route.useSearch();
  return isFirstStart ? <SetupForm /> : <LoginForm next={next} />;
}
