import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { type QueryClient, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { LARGEST_PAGE } from "@/api/all-pages";
import { isReadAgain } from "@/api/from-sites";
import { change } from "@/api/message";
import { type Site, SiteSchema } from "@/gen/api/grooverr/v1/site_pb";
import { SiteService } from "@/gen/api/grooverr/v1/site_service_pb";

export const SITES = ["sites"];

function invalidateFound(queryClient: QueryClient) {
  void queryClient.invalidateQueries({ predicate: isReadAgain });
}

function useClient() {
  const transport = useTransport();
  return useMemo(() => createClient(SiteService, transport), [transport]);
}

/** The sites that Grooverr can ask, the first one first. This reads what the server knows, and asks no site. */
export function useSites() {
  const client = useClient();
  return useQuery({
    queryKey: SITES,
    queryFn: async ({ signal }) => (await client.listSites({ maxPageSize: LARGEST_PAGE }, { signal })).results,
  });
}

/** Asks the sites that are on for what is new since Grooverr saved their answers. */
export function useLookAgain() {
  const client = useClient();
  const queryClient = useQueryClient();
  const { data: sites = [] } = useSites();
  const { mutate, isPending, error } = useMutation({
    mutationFn: () =>
      Promise.all(sites.filter(({ enabled }) => enabled).map(({ path }) => client.refreshSite({ path }))),
    // Grooverr reads the sites now, and this waits for none of them.
    onSettled: () => invalidateFound(queryClient),
  });
  return { lookAgain: () => mutate(), isLooking: isPending, error };
}

/** Changes how Grooverr uses a site. */
export function useSiteChanges() {
  const client = useClient();
  const queryClient = useQueryClient();
  /** Shows a change before the server has answered. */
  const show = async (next: (sites: Site[]) => Site[]) => {
    await queryClient.cancelQueries({ queryKey: SITES });
    queryClient.setQueryData<Site[]>(SITES, (sites) => sites && next(sites));
  };
  const onSettled = async () => {
    // What Discover shows comes from the sites that are on, in their order.
    invalidateFound(queryClient);
    await queryClient.invalidateQueries({ queryKey: SITES });
  };
  // One after the other, so that two quick changes end as the last one says.
  const scope = { id: "sites" };
  return {
    turn: useMutation({
      scope,
      mutationFn: ({ path, enabled }: Pick<Site, "path" | "enabled">) => client.updateSite({ path, site: { enabled } }),
      onMutate: ({ path, enabled }) =>
        show((sites) => sites.map((site) => (site.path === path ? change(SiteSchema, site, { enabled }) : site))),
      onSettled,
    }),
    order: useMutation({
      scope,
      mutationFn: (sites: Site[]) =>
        client.batchUpdateSites({
          requests: sites.map(({ path }, index) => ({ path, site: { priority: index + 1 } })),
        }),
      onMutate: (ordered) =>
        show((sites) => [...ordered, ...sites.filter(({ path }) => !ordered.some((site) => site.path === path))]),
      onSettled,
    }),
    /** This asks the site, once. */
    test: useMutation({
      mutationFn: (path: string) => client.testSite({ path }),
      onSettled,
    }),
  };
}
