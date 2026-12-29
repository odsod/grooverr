import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { ApiKeyService } from "@/gen/api/grooverr/v1/api_key_service_pb";
import type { Role } from "@/gen/api/grooverr/v1/role_pb";
import { SessionService } from "@/gen/api/grooverr/v1/session_service_pb";

export const LOGINS = ["logins"];
const KEYS = ["api-keys"];
const ME = { parent: "users/me", maxPageSize: LARGEST_PAGE };

/** Where the user is logged in, and which of these is this browser. */
export function useLogins() {
  const transport = useTransport();
  const client = useMemo(() => createClient(SessionService, transport), [transport]);
  const queryClient = useQueryClient();
  const logins = useQuery({
    queryKey: LOGINS,
    queryFn: async ({ signal }) => {
      const [all, current] = await Promise.all([
        allPages((pageToken) => client.listSessions({ ...ME, pageToken }, { signal })),
        client.getSession({ path: "users/me/sessions/current" }, { signal }),
      ]);
      return { others: all.filter(({ path }) => path !== current.path), current };
    },
  });
  const end = useMutation({
    mutationFn: (path: string) => client.deleteSession({ path }),
    onSettled: () => queryClient.invalidateQueries({ queryKey: LOGINS }),
  });
  return { logins, end };
}

/** The keys with which programs call as this user. */
export function useApiKeys() {
  const transport = useTransport();
  const client = useMemo(() => createClient(ApiKeyService, transport), [transport]);
  const queryClient = useQueryClient();
  const onSettled = () => queryClient.invalidateQueries({ queryKey: KEYS });
  return {
    keys: useQuery({
      queryKey: KEYS,
      queryFn: ({ signal }) => allPages((pageToken) => client.listApiKeys({ ...ME, pageToken }, { signal })),
    }),
    add: useMutation({
      mutationFn: (apiKey: { displayName: string; role: Role }) => client.createApiKey({ parent: ME.parent, apiKey }),
      onSettled,
    }),
    remove: useMutation({ mutationFn: (path: string) => client.deleteApiKey({ path }), onSettled }),
  };
}
