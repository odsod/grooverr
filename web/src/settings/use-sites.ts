import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { LARGEST_PAGE } from "@/api/all-pages";
import { change } from "@/api/message";
import { type Indexer, IndexerSchema } from "@/gen/api/grooverr/v1/indexer_pb";
import { IndexerService } from "@/gen/api/grooverr/v1/indexer_service_pb";

const SITES = ["indexers"];

function useClient() {
  const transport = useTransport();
  return useMemo(() => createClient(IndexerService, transport), [transport]);
}

/** The sites that Grooverr can ask, the first one first. This reads what the server knows, and asks no site. */
export function useSites() {
  const client = useClient();
  return useQuery({
    queryKey: SITES,
    queryFn: async ({ signal }) => (await client.listIndexers({ maxPageSize: LARGEST_PAGE }, { signal })).results,
  });
}

/** Changes how Grooverr uses a site. */
export function useSiteChanges() {
  const client = useClient();
  const queryClient = useQueryClient();
  /** Shows a change before the server has answered. */
  const show = async (next: (sites: Indexer[]) => Indexer[]) => {
    await queryClient.cancelQueries({ queryKey: SITES });
    queryClient.setQueryData<Indexer[]>(SITES, (sites) => sites && next(sites));
  };
  const onSettled = async () => {
    // What Discover shows comes from the sites that are on, in their order.
    void queryClient.invalidateQueries({ queryKey: ["releases"] });
    void queryClient.invalidateQueries({ queryKey: ["rankings"] });
    await queryClient.invalidateQueries({ queryKey: SITES });
  };
  // One after the other, so that two quick changes end as the last one says.
  const scope = { id: "sites" };
  return {
    turn: useMutation({
      scope,
      mutationFn: ({ path, enabled }: Pick<Indexer, "path" | "enabled">) =>
        client.updateIndexer({ path, indexer: { enabled } }),
      onMutate: ({ path, enabled }) =>
        show((sites) => sites.map((site) => (site.path === path ? change(IndexerSchema, site, { enabled }) : site))),
      onSettled,
    }),
    order: useMutation({
      scope,
      mutationFn: async (sites: Indexer[]) => {
        for (const [index, { path, priority }] of sites.entries()) {
          if (priority !== index + 1) await client.updateIndexer({ path, indexer: { priority: index + 1 } });
        }
      },
      onMutate: (sites) => show(() => sites),
      onSettled,
    }),
    /** This asks the site, once. */
    test: useMutation({
      mutationFn: (path: string) => client.testIndexer({ path }),
      onSettled,
    }),
  };
}
