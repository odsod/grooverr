import { fromJson } from "@bufbuild/protobuf";
import { Code, ConnectError, createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { errorFromJson } from "@connectrpc/connect/protocol-connect";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo, useRef } from "react";

import type { Offer } from "@/discover/offer";
import { type Download, Download_State, DownloadSchema } from "@/gen/api/grooverr/v1/download_pb";
import { DownloadService } from "@/gen/api/grooverr/v1/download_service_pb";

const DOWNLOADS = ["downloads"];
/** As often as the API asks for. */
const BUSY_MS = 2000;
/** Older ones say nothing about what is on its way. */
const NEWEST = 100;
/** What comes from a site does not change because of a download. */
const OF_SITES: unknown[] = ["downloads", "releases", "rankings", "indexers"];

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
    refetchInterval: ({ state }) => (state.data?.some(isAtWork) ? BUSY_MS : false),
  });
}

/** Reads the library again when something came into it. Once for the whole page, because a download goes on in all places. */
export function useDownloadWatch() {
  const queryClient = useQueryClient();
  const { data } = useDownloads();
  const done = data?.filter(({ state }) => state === Download_State.SUCCEEDED).length;
  const before = useRef(done);
  useEffect(() => {
    if (before.current !== undefined && done !== undefined && done > before.current)
      void queryClient.invalidateQueries({ predicate: ({ queryKey }) => !OF_SITES.includes(queryKey[0]) });
    before.current = done;
  }, [done, queryClient]);
}

/** What a person gets: a release of a site, the address of a file, or a file. */
export type Wanted = { release: string } | { url: string } | { file: File };

export function useGet() {
  const transport = useTransport();
  const client = useMemo(() => createClient(DownloadService, transport), [transport]);
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (wanted: Wanted) => {
      if ("file" in wanted) return upload(wanted.file);
      const content =
        "release" in wanted
          ? { case: "release" as const, value: wanted.release }
          : { case: "url" as const, value: wanted.url };
      return client.createDownload({ download: { content } });
    },
    onSettled: () => queryClient.invalidateQueries({ queryKey: DOWNLOADS }),
  });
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

/** The newest download of an offer. That of its pack brings a song too. */
export function downloadOf(downloads: Download[], { releases, packRelease }: Offer): Download | undefined {
  const isOf = (wanted: string[]) =>
    downloads.find(({ content }) => content.case === "release" && wanted.includes(content.value));
  return isOf(releases) ?? (packRelease === "" ? undefined : isOf([packRelease]));
}

/** An upload is a normal HTTP call and not one of the API (ADR-0022). Its errors look the same. */
async function upload(file: File): Promise<Download> {
  const response = await fetch(`/uploads/${encodeURIComponent(file.name)}`, { method: "POST", body: file });
  const answer = await response.json();
  if (response.ok) return fromJson(DownloadSchema, answer);
  throw errorFromJson(answer, undefined, new ConnectError(response.statusText, Code.Unknown));
}
