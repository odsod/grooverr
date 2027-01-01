import { useQuery } from "@connectrpc/connect-query";

import { useRelease } from "@/discover/use-catalogue";
import { ReleaseService } from "@/gen/api/grooverr/v1/release_service_pb";
import { SongService } from "@/gen/api/grooverr/v1/song_service_pb";

/**
 * The music and the steps of a song of the library, or of a release that a site has. Only for one that a person chose, because
 * a site can count it as a download.
 */
export function useSource(path: string | undefined) {
  const isRelease = path?.startsWith("sites/") ?? false;
  const ofLibrary = { enabled: path !== undefined && !isRelease };
  // The same answer for as long as it plays, or the music would start again. A site is not asked twice for a file that it
  // does not give.
  const once = { staleTime: Infinity, retry: false };
  const request = { path: `${path}/preview` };
  const song = useQuery(SongService.method.getSong, { path: path ?? "" }, ofLibrary);
  const release = useRelease(isRelease ? path : undefined);
  const songPreview = useQuery(SongService.method.getSongPreview, request, { ...ofLibrary, ...once });
  const releasePreview = useQuery(ReleaseService.method.getReleasePreview, request, { enabled: isRelease, ...once });
  const { displayName = "", artist = "" } = (isRelease ? release.data : song.data) ?? {};
  const { data: preview, error, refetch } = isRelease ? releasePreview : songPreview;
  return { title: displayName, artist, preview, error, isFetching: releasePreview.isLoading, askAgain: refetch };
}
