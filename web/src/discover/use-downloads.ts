import { fromJson } from "@bufbuild/protobuf";
import { Code, ConnectError, createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { errorFromJson } from "@connectrpc/connect/protocol-connect";
import { useMutation, useMutationState, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo, useRef, useState } from "react";

import { isFromSites } from "@/api/from-sites";
import { downloadFolder } from "@/discover/download-to";
import { type Download, Download_State, DownloadSchema } from "@/gen/api/grooverr/v1/download_pb";
import { DownloadService } from "@/gen/api/grooverr/v1/download_service_pb";
import { PackService } from "@/gen/api/grooverr/v1/pack_service_pb";
import type { Publication } from "@/gen/api/grooverr/v1/publication_pb";
import type { PublicationSong } from "@/gen/api/grooverr/v1/publication_song_pb";
import { SITES } from "@/settings/use-sites";
import { songFoldersQuery } from "@/settings/use-song-folders";

const DOWNLOADS = ["downloads"];
const GETS = ["get"];
/** As often as the API asks for. */
const BUSY_MS = 2000;
/** Somebody else can start one, such as an agent. A page that nobody sees does not ask. */
const QUIET_MS = 5000;
/** Older ones say nothing about what is on its way. */
const NEWEST = 100;

export function isAtWork({ state }: Download): boolean {
  return state === Download_State.PENDING || state === Download_State.DOWNLOADING || state === Download_State.IMPORTING;
}

/** The queue, the newest first. */
export function useDownloads() {
  const transport = useTransport();
  const client = useMemo(() => createClient(DownloadService, transport), [transport]);
  return useQuery({
    queryKey: DOWNLOADS,
    queryFn: async ({ signal }) => (await client.listDownloads({ maxPageSize: NEWEST }, { signal })).results,
    refetchInterval: ({ state }) => (state.data?.some(isAtWork) ? BUSY_MS : QUIET_MS),
  });
}

/** Reads the library again when something came into it. Once for the whole page, because a download goes on in all places. */
export function useDownloadWatch() {
  const queryClient = useQueryClient();
  const { data } = useDownloads();
  // Not how many, because the list has only the newest.
  const before = useRef<Set<string>>(undefined);
  useEffect(() => {
    if (!data) return;
    const known = before.current;
    const done = data.filter(({ state }) => state === Download_State.SUCCEEDED).map(({ path }) => path);
    if (known && done.some((path) => !known.has(path)))
      // What comes from a site stays, so that no row goes away while somebody looks at it. Its button knows the download.
      void queryClient.invalidateQueries({
        predicate: (query) => !isFromSites(query) && ![DOWNLOADS[0], SITES[0]].includes(String(query.queryKey[0])),
      });
    before.current = new Set(done);
  }, [data, queryClient]);
}

/** What a person gets: a release of a site, the address of a file, or a file. A release can bring the rest of a `pack` of the library, or else that is empty. */
export type Wanted = { release: string; pack?: string } | { url: string } | { file: File };

export function useGet() {
  const transport = useTransport();
  const client = useMemo(() => createClient(DownloadService, transport), [transport]);
  const packs = useMemo(() => createClient(PackService, transport), [transport]);
  const queryClient = useQueryClient();
  // Of several at once, such as files that are dropped together, a mutation knows only how the last one went.
  const [error, setError] = useState<Error | null>(null);
  const { mutate } = useMutation({
    mutationKey: GETS,
    onMutate: () => {
      if (queryClient.isMutating({ mutationKey: GETS }) === 1) setError(null);
    },
    onError: setError,
    mutationFn: async (wanted: Wanted) => {
      // The rest of a pack goes to the songs that are there already.
      const ofPack =
        "pack" in wanted && wanted.pack ? (await packs.getPack({ path: wanted.pack })).songFolder : undefined;
      const songFolder = ofPack ?? downloadFolder(await queryClient.ensureQueryData(songFoldersQuery)) ?? "";
      if ("file" in wanted) return upload(wanted.file, songFolder);
      const content =
        "release" in wanted
          ? { case: "release" as const, value: wanted.release }
          : { case: "url" as const, value: wanted.url };
      return client.createDownload({ download: { content, songFolder } });
    },
    onSettled: () => queryClient.invalidateQueries({ queryKey: DOWNLOADS }),
  });
  return { mutate, error };
}

/** The names of the files that are on their way to Grooverr, from whatever page. */
export function useSending(): string[] {
  const filters = { mutationKey: GETS, status: "pending" as const };
  const wanted = useMutationState({ filters, select: ({ state }) => state.variables });
  return wanted.flatMap((each) =>
    typeof each === "object" && each !== null && "file" in each && each.file instanceof File ? [each.file.name] : [],
  );
}

export function useRetry() {
  const transport = useTransport();
  const client = useMemo(() => createClient(DownloadService, transport), [transport]);
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (path: string) => client.retryDownload({ path }),
    onSettled: () => queryClient.invalidateQueries({ queryKey: DOWNLOADS }),
  });
}

/** Stops it if it is at work, and takes it off the list. */
export function useClear() {
  const transport = useTransport();
  const client = useMemo(() => createClient(DownloadService, transport), [transport]);
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (path: string) => client.deleteDownload({ path }),
    onSettled: () => queryClient.invalidateQueries({ queryKey: DOWNLOADS }),
  });
}

/** What a person can get: a pack, or a song with its pack as far as that is known. */
export type PackOrSong =
  | { publication: Publication; song?: undefined }
  | { publication: Publication | undefined; song: PublicationSong };

/** The newest download of a pack or a song. That of its pack brings a song too. */
export function downloadOf(downloads: Download[], { song, publication }: PackOrSong): Download | undefined {
  const isOf = (releases: string[] = []) =>
    downloads.find(({ content }) => content.case === "release" && releases.includes(content.value));
  return isOf(song?.releases) ?? isOf(publication?.releases);
}

const TOO_LARGE = "The file is too large for the proxy before Grooverr.";

/** An upload is a normal HTTP call and not one of the API (ADR-0022). Its errors look the same. */
async function upload(file: File, songFolder: string): Promise<Download> {
  const address = `/uploads/${encodeURIComponent(file.name)}?${new URLSearchParams({ song_folder: songFolder }).toString()}`;
  const response = await fetch(address, { method: "POST", body: file });
  // A proxy before Grooverr can refuse a large file, and its answer is a page.
  const answer = await response.json().catch(() => null);
  if (response.ok) return fromJson(DownloadSchema, answer);
  const refused =
    response.status === 413
      ? new ConnectError(TOO_LARGE, Code.ResourceExhausted)
      : new ConnectError(response.statusText, Code.Unknown);
  throw errorFromJson(answer, undefined, refused);
}
