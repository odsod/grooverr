import { useInfiniteQuery, useQuery } from "@connectrpc/connect-query";
import { keepPreviousData, useQueryClient } from "@tanstack/react-query";
import { useEffect } from "react";

import { LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { isCatalogue } from "@/api/from-sites";
import { packOf } from "@/discover/format";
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
export function usePublications(filter: string, orderBy?: string) {
  const request = { filter, ...(orderBy && { orderBy }), maxPageSize: PAGE_SIZE, pageToken: "" };
  return useInfiniteQuery(PublicationService.method.listPublications, request, inPages);
}

export const ANY_PACK = "publications/-";

/** Songs of one pack, or of `ANY_PACK`. */
export function usePublicationSongs(parent: string, filter = "", maxPageSize = PAGE_SIZE) {
  const request = { parent, filter, maxPageSize, pageToken: "" };
  return useInfiniteQuery(PublicationSongService.method.listPublicationSongs, request, inPages);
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

/** What the sites know about a pack of the library. Nothing if no site has it. */
export function usePublicationOf(pack: string) {
  const request = { filter: `pack == ${quote(pack)}`, maxPageSize: 1 };
  return useQuery(PublicationService.method.listPublications, request, kept).data?.results[0];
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
  const { data } = useSites();
  return (site: string) => data?.find(({ path }) => path === site)?.displayName ?? idOf(site);
}

/** The lists that sites publish, such as the popular packs. */
export function useRankings() {
  return useQuery(RankingService.method.listRankings, { parent: "indexers/-", maxPageSize: LARGEST_PAGE }, kept);
}

/** All events, as the server orders them. There are some hundreds. */
export function useEvents() {
  return useQuery(EventService.method.listEvents, { maxPageSize: LARGEST_PAGE }, kept);
}

/** The names of the events by their paths. */
export function useEventNames() {
  const { data } = useEvents();
  return (event: string) => data?.results.find(({ path }) => path === event)?.displayName ?? idOf(event);
}

function idOf(path: string): string {
  return path.slice(path.indexOf("/") + 1);
}

export function useFoundEvents(q: string) {
  return useQuery(EventService.method.listEvents, { filter: `search(${quote(q)})`, maxPageSize: 5 }, kept).data
    ?.results;
}

export function useStepArtist(path: string) {
  return useQuery(StepArtistService.method.getStepArtist, { path }, kept);
}

/** Step artists by a part of their name or of another name of theirs. */
export function useFoundStepArtists(q: string, maxPageSize = PAGE_SIZE) {
  const request = { filter: q === "" ? "" : `search(${quote(q)})`, maxPageSize };
  return useQuery(StepArtistService.method.listStepArtists, request, {
    ...kept,
    placeholderData: keepPreviousData,
  });
}

/** The lines of a ranking, so many at a time, or only those of some step artists. */
export function useRankingEntries(ranking: string | undefined, stepArtists?: string[]) {
  const filter = stepArtists ? `step_artist in [${stepArtists.map(quote).join(", ")}]` : "";
  const request = { parent: ranking ?? "", filter, maxPageSize: PAGE_SIZE, pageToken: "" };
  const enabled = ranking !== undefined && stepArtists?.length !== 0;
  return useInfiniteQuery(RankingEntryService.method.listRankingEntries, request, { ...inPages, enabled });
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
