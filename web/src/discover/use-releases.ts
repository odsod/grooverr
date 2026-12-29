import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { keepPreviousData, useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { ofEntry, ofEvent, ofRelease } from "@/discover/offer";
import { RankingEntryService } from "@/gen/api/grooverr/v1/ranking_entry_service_pb";
import { RankingService } from "@/gen/api/grooverr/v1/ranking_service_pb";
import { ReleaseService } from "@/gen/api/grooverr/v1/release_service_pb";
import { useSites } from "@/settings/use-sites";

/** Sites are slow and do not change by the minute, so nothing asks them again without a reason. */
const STALE_MS = 10 * 60_000;
const PAGE_SIZE = 50;

const ALL_SITES = "indexers/-";

/** The list of new packs, beside the paths of the rankings. */
export const NEW = "new";

/** The names of the sites by their paths. */
export function useSiteNames() {
  const { data } = useSites();
  return (site: string) => data?.find(({ path }) => path === site)?.displayName ?? site.replace("indexers/", "");
}

/** The lists of packs that sites publish, such as the popular ones, and the charts of events. */
export function useRankings() {
  const transport = useTransport();
  const client = useMemo(() => createClient(RankingService, transport), [transport]);
  return useQuery({
    queryKey: ["rankings"],
    staleTime: STALE_MS,
    queryFn: ({ signal }) =>
      client.listRankings(
        { parent: "indexers/-", filter: 'entry_type == "PACK" || entry_type == "CHART"', maxPageSize: LARGEST_PAGE },
        { signal },
      ),
  });
}

export type PackList = {
  /** The path of a ranking, or `new`. */
  source: string;
  /** The ranking has charts, and not packs. */
  isEvent?: boolean;
  /** The only site to look at. */
  site?: string | undefined;
};

/** The packs of a ranking, or the new ones, that the library does not have and a site does. So many at a time. */
export function useNewPacks({ source: list, isEvent = false, site = ALL_SITES }: PackList) {
  const transport = useTransport();
  const releases = useMemo(() => createClient(ReleaseService, transport), [transport]);
  const entries = useMemo(() => createClient(RankingEntryService, transport), [transport]);
  return useInfiniteQuery({
    queryKey: ["releases", "list", list, site],
    staleTime: STALE_MS,
    initialPageParam: "",
    queryFn: async ({ pageParam, signal }) => {
      const page = { maxPageSize: PAGE_SIZE, pageToken: pageParam };
      if (list === NEW) {
        const filter = 'type == "PACK" && pack == null';
        const request = { ...page, parent: site, filter, orderBy: "-publish_time" };
        const { results, ...rest } = await releases.listReleases(request, { signal });
        return { ...rest, offers: results.map((release) => ofRelease(release)), read: results };
      }
      if (isEvent) {
        // All at once, because the charts of a pack can be far apart in the list.
        const filter = "chart == null && size(releases) > 0";
        const charts = await allPages((pageToken) =>
          entries.listRankingEntries({ parent: list, filter, maxPageSize: LARGEST_PAGE, pageToken }, { signal }),
        );
        const offers = ofEvent(charts);
        return { offers, read: [], unreachable: [], totalSize: offers.length, nextPageToken: "" };
      }
      const request = { ...page, parent: list, filter: "pack == null && size(releases) > 0" };
      const { results, ...rest } = await entries.listRankingEntries(request, { signal });
      return { ...rest, offers: results.flatMap((entry) => ofEntry(entry) ?? []), read: [] };
    },
    getNextPageParam: (page) => page.nextPageToken || undefined,
  });
}

/** What all sites, or one, have for some words. One call for packs and songs, so that each site is asked once. */
export function useFoundReleases(q: string, site = ALL_SITES) {
  const transport = useTransport();
  const client = useMemo(() => createClient(ReleaseService, transport), [transport]);
  return useQuery({
    queryKey: ["releases", "found", q, site],
    staleTime: STALE_MS,
    placeholderData: keepPreviousData,
    queryFn: ({ signal }) =>
      client.listReleases({ parent: site, filter: `search(${quote(q)})`, maxPageSize: LARGEST_PAGE }, { signal }),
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
export function useRelease(path: string | undefined) {
  const transport = useTransport();
  const client = useMemo(() => createClient(ReleaseService, transport), [transport]);
  return useQuery({
    queryKey: ["releases", "one", path],
    enabled: path !== undefined,
    staleTime: STALE_MS,
    queryFn: ({ signal }) => client.getRelease({ path: path ?? "" }, { signal }),
  });
}
