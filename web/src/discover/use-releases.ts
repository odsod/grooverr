import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { keepPreviousData, useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { useMemo } from "react";

import { LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { ofEntry, ofRelease } from "@/discover/offer";
import { IndexerService } from "@/gen/api/grooverr/v1/indexer_service_pb";
import { RankingEntryService } from "@/gen/api/grooverr/v1/ranking_entry_service_pb";
import { RankingService } from "@/gen/api/grooverr/v1/ranking_service_pb";
import { ReleaseService } from "@/gen/api/grooverr/v1/release_service_pb";

/** Sites are slow and do not change by the minute, so nothing asks them again without a reason. */
const STALE_MS = 10 * 60_000;
const PAGE_SIZE = 50;

/** The list of new packs, beside the paths of the rankings. */
export const NEW = "new";

/** The names of the sites by their paths. */
export function useSites() {
  const transport = useTransport();
  const client = useMemo(() => createClient(IndexerService, transport), [transport]);
  const { data } = useQuery({
    queryKey: ["indexers"],
    queryFn: async ({ signal }) => {
      const { results } = await client.listIndexers({ maxPageSize: LARGEST_PAGE }, { signal });
      return new Map(results.map(({ path, displayName }) => [path, displayName]));
    },
  });
  return (site: string) => data?.get(site) ?? site.replace("indexers/", "");
}

/** The lists of packs that sites publish, such as the popular ones. */
export function usePackRankings() {
  const transport = useTransport();
  const client = useMemo(() => createClient(RankingService, transport), [transport]);
  return useQuery({
    queryKey: ["rankings"],
    staleTime: STALE_MS,
    queryFn: ({ signal }) =>
      client.listRankings(
        { parent: "indexers/-", filter: 'entry_type == "PACK"', maxPageSize: LARGEST_PAGE },
        { signal },
      ),
  });
}

/** The packs of a ranking, or the new ones, that the library does not have and a site does. So many at a time. */
export function useNewPacks(list: string) {
  const transport = useTransport();
  const releases = useMemo(() => createClient(ReleaseService, transport), [transport]);
  const entries = useMemo(() => createClient(RankingEntryService, transport), [transport]);
  return useInfiniteQuery({
    queryKey: ["releases", "list", list],
    staleTime: STALE_MS,
    initialPageParam: "",
    queryFn: async ({ pageParam, signal }) => {
      const page = { maxPageSize: PAGE_SIZE, pageToken: pageParam };
      if (list === NEW) {
        const filter = 'type == "PACK" && pack == null';
        const request = { ...page, parent: "indexers/-", filter, orderBy: "-publish_time" };
        const { results, ...rest } = await releases.listReleases(request, { signal });
        return { ...rest, offers: results.map((release) => ofRelease(release)) };
      }
      const request = { ...page, parent: list, filter: "pack == null && size(releases) > 0" };
      const { results, ...rest } = await entries.listRankingEntries(request, { signal });
      return { ...rest, offers: results.flatMap((entry) => ofEntry(entry) ?? []) };
    },
    getNextPageParam: (page) => page.nextPageToken || undefined,
  });
}

/** What all sites have for some words. One call for packs and songs, so that each site is asked once. */
export function useFoundReleases(q: string) {
  const transport = useTransport();
  const client = useMemo(() => createClient(ReleaseService, transport), [transport]);
  return useQuery({
    queryKey: ["releases", "found", q],
    staleTime: STALE_MS,
    placeholderData: keepPreviousData,
    queryFn: ({ signal }) =>
      client.listReleases(
        { parent: "indexers/-", filter: `search(${quote(q)})`, maxPageSize: LARGEST_PAGE },
        { signal },
      ),
  });
}

/** The songs of a pack on its site. */
export function usePackReleaseSongs(pack: string) {
  const transport = useTransport();
  const client = useMemo(() => createClient(ReleaseService, transport), [transport]);
  return useQuery({
    queryKey: ["releases", "songs", pack],
    staleTime: STALE_MS,
    queryFn: async ({ signal }) => {
      const filter = `pack_release == ${quote(pack)}`;
      const request = { parent: "indexers/-", filter, orderBy: "display_name", maxPageSize: LARGEST_PAGE };
      return (await client.listReleases(request, { signal })).results;
    },
  });
}

/** One release, with all that its site says about it. */
export function useRelease(path: string) {
  const transport = useTransport();
  const client = useMemo(() => createClient(ReleaseService, transport), [transport]);
  return useQuery({
    queryKey: ["releases", "one", path],
    staleTime: STALE_MS,
    queryFn: ({ signal }) => client.getRelease({ path }, { signal }),
  });
}
