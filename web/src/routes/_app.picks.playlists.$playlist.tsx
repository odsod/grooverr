import { useQuery } from "@connectrpc/connect-query";
import { createFileRoute, Link } from "@tanstack/react-router";

import { OpenChart } from "@/charts/open-chart";
import { counted } from "@/components/counted";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading, Page } from "@/components/page";
import type { Playlist_Section_Entry } from "@/gen/api/grooverr/v1/playlist_pb";
import { PlaylistService } from "@/gen/api/grooverr/v1/playlist_service_pb";
import { usePlaylistSongs } from "@/playlists/use-playlists";
import { readOpenSearch } from "@/songs/open-search";
import { SongRow } from "@/songs/song-row";
import { useSongKeys } from "@/songs/use-song-keys";

export const Route = createFileRoute("/_app/picks/playlists/$playlist")({
  validateSearch: readOpenSearch,
  component: PlaylistPage,
});

/** The songs of a playlist, below its headings. */
function PlaylistPage() {
  const path = `playlists/${Route.useParams().playlist}`;
  const { chart } = Route.useSearch();
  const navigate = Route.useNavigate();
  const open = (next: string | undefined) => void navigate({ search: { chart: next }, replace: true });

  const playlist = useQuery(PlaylistService.method.getPlaylist, { path });
  const songs = usePlaylistSongs(path);
  const found = new Map(songs.data?.map((each) => [each.song.path, each]));
  const sections = playlist.data?.sections ?? [];
  const entries = sections.flatMap((section) => section.entries);
  const inOrder = entries.flatMap(({ line }) => found.get(line.value ?? "") ?? []);
  useSongKeys(inOrder, chart, open);

  const showEntry = ({ displayName, line }: Playlist_Section_Entry, index: number) => {
    const song = found.get(line.value ?? "");
    if (song) return <SongRow key={index} {...song} open={chart} onOpen={open} withPack />;
    return (
      <li key={index} className="flex min-h-12 items-center border-b px-3 text-muted-foreground">
        {displayName || line.value} (not in the library)
      </li>
    );
  };
  const error = playlist.error ?? songs.error;
  const isReady = playlist.data && songs.data;
  return (
    <Page
      from={<Link to="/picks">Picks</Link>}
      title={playlist.data?.displayName ?? "Playlist"}
      note={playlist.data && counted(playlist.data.songCount, "song")}
      details={chart && <OpenChart path={chart} onOpen={open} />}
    >
      {error && <ErrorNotice error={error} />}
      {!isReady && !error && <Loading />}
      {isReady && entries.length === 0 && <Notice title="No songs yet">The playlist is empty.</Notice>}
      {isReady && entries.length > 0 && (
        <ListBox>
          {sections.map((section, index) => (
            // Two sections can have the same heading.
            <section key={index} aria-label={section.displayName || "Songs"}>
              {section.displayName && (
                <h2 className="sticky top-0 z-10 flex h-9 items-center border-b bg-secondary px-3 font-display text-base text-secondary-foreground">
                  {section.displayName}
                </h2>
              )}
              <ul>{section.entries.map(showEntry)}</ul>
            </section>
          ))}
        </ListBox>
      )}
    </Page>
  );
}
