import { createClient } from "@connectrpc/connect";
import { createQueryOptions, useInfiniteQuery, useQuery, useTransport } from "@connectrpc/connect-query";
import { useQueries, useQuery as useQueryOfMany, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { isCatalogue } from "@/api/from-sites";
import { packOf, siteOf } from "@/discover/format";
import { type Names, rankingName } from "@/discover/search";
import { EventService } from "@/gen/api/grooverr/v1/event_service_pb";
import { Indexer_Provides, Indexer_State } from "@/gen/api/grooverr/v1/indexer_pb";
import { PublicationService } from "@/gen/api/grooverr/v1/publication_service_pb";
import type { PublicationSong } from "@/gen/api/grooverr/v1/publication_song_pb";
import { PublicationSongService } from "@/gen/api/grooverr/v1/publication_song_service_pb";
import { RankingEntryService } from "@/gen/api/grooverr/v1/ranking_entry_service_pb";
import { RankingService } from "@/gen/api/grooverr/v1/ranking_service_pb";
import { ReleaseService } from "@/gen/api/grooverr/v1/release_service_pb";
import { SongService } from "@/gen/api/grooverr/v1/song_service_pb";
import { StepArtistService } from "@/gen/api/grooverr/v1/step_artist_service_pb";
import { SITES, useSites } from "@/settings/use-sites";

/** The catalogue changes once a day, and a list that somebody reads must not move. */
const STALE_MS = 10 * 60_000;
const READING_MS = 5000;
const PAGE_SIZE = 50;

const kept = { staleTime: STALE_MS };
const inPages = {
  ...kept,
  pageParamKey: "pageToken",
  getNextPageParam: (page: { nextPageToken: string }) => page.nextPageToken || undefined,
} as const;

/** The packs of all sites that fit, so many at a time. */
export function usePublications(filter: string, orderBy = "", enabled = true) {
  const request = { filter, ...(orderBy && { orderBy }), maxPageSize: PAGE_SIZE, pageToken: "" };
  return useInfiniteQuery(PublicationService.method.listPublications, request, { ...inPages, enabled });
}

const ANY_PACK = "publications/-";

/** All songs of an opened pack. */
export function useSongsOf(parent: string) {
  const request = { parent, maxPageSize: LARGEST_PAGE, pageToken: "" };
  return useInfiniteQuery(PublicationSongService.method.listPublicationSongs, request, inPages);
}

/** The songs of all packs that fit, so many at a time. */
export function useFoundSongs(filter: string, orderBy = "", enabled = true) {
  const request = { parent: ANY_PACK, filter, ...(orderBy && { orderBy }), maxPageSize: PAGE_SIZE, pageToken: "" };
  return useInfiniteQuery(PublicationSongService.method.listPublicationSongs, request, { ...inPages, enabled });
}

export function usePublicationSong(path: string) {
  return useQuery(PublicationSongService.method.getPublicationSong, { path }, kept);
}

export function usePublication(path: string) {
  return useQuery(PublicationService.method.getPublication, { path }, kept);
}

/** The packs of some songs, all with one call, because a song has only the path of its pack. */
export function usePublicationsOf(songs: PublicationSong[]) {
  const paths = [...new Set(songs.map(({ path }) => packOf(path)))];
  const request = { filter: `path in [${paths.map(quote).join(", ")}]`, maxPageSize: LARGEST_PAGE };
  const options = { ...kept, enabled: paths.length > 0 };
  return useQuery(PublicationService.method.listPublications, request, options).data?.results ?? [];
}

/** What the sites know about the packs of the library, by the paths of those. One list for all of them. */
export function usePublicationsOfLibrary() {
  const transport = useTransport();
  const client = useMemo(() => createClient(PublicationService, transport), [transport]);
  return useQueryOfMany({
    // It is read again with the library.
    queryKey: ["library", "publications"],
    ...kept,
    queryFn: async ({ signal }) => {
      const request = { filter: "pack != null", maxPageSize: LARGEST_PAGE };
      const all = await allPages((pageToken) => client.listPublications({ ...request, pageToken }, { signal }));
      return new Map(all.map((publication) => [publication.pack, publication]));
    },
  }).data;
}

/** How many there are for each filter. */
export function useCounts(kind: "packs" | "songs", filters: string[]) {
  const transport = useTransport();
  return useQueries({
    queries: filters.map((filter) => ({
      ...(kind === "packs"
        ? createQueryOptions(PublicationService.method.listPublications, { filter, maxPageSize: 1 }, { transport })
        : createQueryOptions(
            PublicationSongService.method.listPublicationSongs,
            { parent: ANY_PACK, filter, maxPageSize: 1 },
            { transport },
          )),
      ...kept,
      select: ({ totalSize }: { totalSize: number }) => totalSize,
    })),
  }).map(({ data }) => data);
}

/** The packs of the catalogue that have a chart of this song of the library. */
export function usePublicationsOfSong(song: string) {
  const request = { filter: `has_song(${quote(song)})`, maxPageSize: LARGEST_PAGE };
  const options = { ...kept, enabled: song !== "" };
  return useQuery(PublicationService.method.listPublications, request, options).data?.results ?? [];
}

/** How many songs of the library have a chart of this publication. */
export function useSongsInPublication(publication: string, enabled = true) {
  const request = { parent: "packs/-", filter: `in_publication(${quote(publication)})`, maxPageSize: 1 };
  return (
    useQuery(SongService.method.listSongs, request, { ...kept, enabled: enabled && publication !== "" }).data
      ?.totalSize ?? 0
  );
}

/** This asks the sites, so only for a pack that somebody opened. */
export function usePublicationStats(publication: string) {
  const request = { path: `${publication}/stats` };
  return useQuery(PublicationService.method.getPublicationStats, request, { ...kept, retry: false });
}

/** What one site says of a pack or a song, such as its size and its page. */
export function useRelease(path: string | undefined) {
  return useQuery(ReleaseService.method.getRelease, { path: path ?? "" }, { ...kept, enabled: path !== undefined });
}

/** The names of the sites by their paths. */
export function useSiteNames() {
  return nameIn(useSites().data ?? []);
}

/** The lists that sites publish, such as the popular packs. */
export function useRankings() {
  return useQuery(RankingService.method.listRankings, { parent: "indexers/-", maxPageSize: LARGEST_PAGE }, kept);
}

/** Events, as the server orders them. There are some hundreds. */
export function useEvents(filter = "", enabled = true) {
  return useInfiniteQuery(
    EventService.method.listEvents,
    { ...(filter && { filter }), maxPageSize: LARGEST_PAGE, pageToken: "" },
    { ...inPages, enabled },
  );
}

/** Step artists by their names. There are some hundreds. A search also finds other names of theirs. */
export function useStepArtists(filter = "", enabled = true) {
  return useInfiniteQuery(
    StepArtistService.method.listStepArtists,
    { ...(filter && { filter }), maxPageSize: LARGEST_PAGE, pageToken: "" },
    { ...inPages, enabled },
  );
}

/** All results of the pages that are there. */
export function resultsOf<Result>(data: { pages: { results: Result[] }[] } | undefined): Result[] {
  return data?.pages.flatMap(({ results }) => results) ?? [];
}

/** The names by their paths. Until they are there, the ID says nearly the same. */
export function useNames(): Names {
  const siteName = useSiteNames();
  const events = resultsOf(useEvents().data);
  const artists = resultsOf(useStepArtists().data);
  const rankings = useRankings().data?.results ?? [];
  return {
    event: nameIn(events),
    artist: nameIn(artists),
    site: siteName,
    list: (path) => {
      const ranking = rankings.find((each) => each.path === path);
      return ranking ? rankingName(ranking, siteName(siteOf(path))) : idOf(path);
    },
  };
}

function nameIn(all: { path: string; displayName: string }[]) {
  const names = new Map(all.map(({ path, displayName }) => [path, displayName]));
  return (path: string) => names.get(path) ?? idOf(path);
}

function idOf(path: string): string {
  return path.slice(path.indexOf("/") + 1);
}

/** The lines of a ranking, so many at a time. */
export function useRankingEntries(ranking: string | undefined) {
  const request = { parent: ranking ?? "", maxPageSize: PAGE_SIZE, pageToken: "" };
  const options = { ...inPages, enabled: ranking !== undefined };
  return useInfiniteQuery(RankingEntryService.method.listRankingEntries, request, options);
}

/** Which sites Grooverr has not read yet, and which are `down`, so that what they said before shows. */
export function useCatalogue() {
  const { data: sites = [] } = useSites();
  const { data } = useQuery(PublicationService.method.listPublications, { maxPageSize: 1 }, kept);
  const behind = sites.filter(({ enabled, path }) => enabled && data?.unreachable.includes(path));
  const reading = behind.filter(({ state }) => state === Indexer_State.ACTIVE).map(({ path }) => path);
  const down = behind.filter(({ state }) => state !== Indexer_State.ACTIVE).map(({ path }) => path);
  const isEmpty = data?.totalSize === 0;
  // A site without files brings no pack, and one that is down brings none now.
  const canFill =
    down.length === 0 && sites.some(({ enabled, provides }) => enabled && provides.includes(Indexer_Provides.RELEASES));
  const isReading = reading.length > 0 || (isEmpty && canFill);
  return { isEmpty, isReading, reading, down };
}

/** Reads the lists again by itself while Grooverr reads the sites. Once for the whole page. */
export function useCatalogueWatch() {
  const queryClient = useQueryClient();
  const { isReading } = useCatalogue();
  useEffect(() => {
    if (!isReading) return undefined;
    const timer = setInterval(() => {
      // One that takes long goes on.
      void queryClient.invalidateQueries({ predicate: isCatalogue }, { cancelRefetch: false });
      void queryClient.invalidateQueries({ queryKey: SITES }, { cancelRefetch: false });
    }, READING_MS);
    return () => clearInterval(timer);
  }, [isReading, queryClient]);
}
