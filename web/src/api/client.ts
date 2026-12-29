import { createQueryOptions } from "@connectrpc/connect-query";
import { createConnectTransport } from "@connectrpc/connect-web";
import { MutationCache, QueryCache, QueryClient } from "@tanstack/react-query";

import { isUnreachable, reasonOf } from "@/api/errors";
import { ErrorReason } from "@/gen/api/grooverr/v1/error_reason_pb";
import { UserService } from "@/gen/api/grooverr/v1/user_service_pb";

/** The page and the API have one address, so the browser sends the cookie of the session by itself (ADR-0012). */
export const transport = createConnectTransport({ baseUrl: window.location.origin });

/** The user of the session. All pages with data need it, so it is read before they show. */
export const meQuery = createQueryOptions(UserService.method.getUser, { path: "users/me" }, { transport });

const sessionEnded = new Set<() => void>();

/** Runs when any call says that there is no session any more, such as after a logout in another tab. */
export function onSessionEnd(listener: () => void): () => void {
  sessionEnded.add(listener);
  return () => sessionEnded.delete(listener);
}

function check(error: unknown) {
  if (isSignedOut(error)) {
    for (const listener of sessionEnded) listener();
  }
}

/** If the call failed because nobody is logged in. */
export function isSignedOut(error: unknown): boolean {
  const reason = reasonOf(error);
  return reason === ErrorReason.NOT_SIGNED_IN || reason === ErrorReason.NO_USER;
}

export const queryClient = new QueryClient({
  queryCache: new QueryCache({ onError: check }),
  mutationCache: new MutationCache({ onError: check }),
  defaultOptions: {
    queries: {
      staleTime: 10_000,
      // An error of Grooverr says what to change, so the same call would fail again.
      retry: (count, error) => isUnreachable(error) && count < 2,
    },
  },
});
