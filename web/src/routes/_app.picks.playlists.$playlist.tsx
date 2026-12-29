import { createFileRoute, Link } from "@tanstack/react-router";
import { HeadingIcon, PencilIcon } from "lucide-react";
import { useState } from "react";

import { OpenChart } from "@/charts/open-chart";
import { counted } from "@/components/counted";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading, Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import type { Playlist_Section, Playlist_Section_Entry } from "@/gen/api/grooverr/v1/playlist_pb";
import { LineEditor } from "@/playlists/line-editor";
import { type Line, toLines, toSections } from "@/playlists/lines";
import { PlaylistMenu } from "@/playlists/playlist-menu";
import { useCanChange } from "@/playlists/use-can-change";
import { usePlaylist, usePlaylistSongs, useWritePlaylist } from "@/playlists/use-playlists";
import { readOpenSearch } from "@/songs/open-search";
import { SongRow } from "@/songs/song-row";
import { useSongKeys } from "@/songs/use-song-keys";

export const Route = createFileRoute("/_app/picks/playlists/$playlist")({
  validateSearch: readOpenSearch,
  component: PlaylistPage,
});

function PlaylistPage() {
  const path = `playlists/${Route.useParams().playlist}`;
  // Another list starts without the undo of this one.
  return <PlaylistOf key={path} path={path} />;
}

/** The songs of a playlist, below its headings, and how to change them. */
function PlaylistOf({ path }: { path: string }) {
  const { chart } = Route.useSearch();
  const navigate = Route.useNavigate();
  const open = (next: string | undefined) => void navigate({ search: { chart: next }, replace: true });

  const playlist = usePlaylist(path);
  const songs = usePlaylistSongs(path);
  const found = new Map(songs.data?.map((each) => [each.song.path, each]));
  const sections = playlist.data?.sections ?? [];
  const entries = sections.flatMap((section) => section.entries);
  const inOrder = entries.flatMap(({ line }) => found.get(line.value ?? "") ?? []);
  useSongKeys(inOrder, chart, open);

  const write = useWritePlaylist(path);
  const canChange = useCanChange();
  const [isEditing, setIsEditing] = useState(false);
  const [undo, setUndo] = useState<{ what: string; before: Playlist_Section[] }>();
  const lines = toLines(sections);
  const change = (next: Line[], what: string) => {
    setUndo({ what, before: sections });
    write.mutate(toSections(next));
  };

  const showEntry = ({ displayName, line }: Playlist_Section_Entry, index: number) => {
    const song = found.get(line.value ?? "");
    if (song) return <SongRow key={index} {...song} open={chart} onOpen={open} withPack />;
    return (
      <li key={index} className="flex min-h-12 items-center border-b px-3 text-muted-foreground">
        {displayName || line.value} (not in the library)
      </li>
    );
  };
  const error = write.error ?? playlist.error ?? songs.error;
  const isReady = playlist.data && songs.data;
  return (
    <Page
      from={<Link to="/picks">Picks</Link>}
      title={playlist.data?.displayName ?? "Playlist"}
      note={playlist.data && counted(playlist.data.songCount, "song")}
      tools={
        playlist.data &&
        canChange(playlist.data.player) && (
          <div className="ml-auto flex gap-2">
            {isEditing && (
              <Button
                variant="outline"
                onClick={() =>
                  change([{ id: "new", type: "heading", name: "New heading" }, ...lines], "Added a heading")
                }
              >
                <HeadingIcon />
                Add heading
              </Button>
            )}
            <Button variant={isEditing ? "default" : "outline"} onClick={() => setIsEditing(!isEditing)}>
              {!isEditing && <PencilIcon />}
              {isEditing ? "Done" : "Edit"}
            </Button>
            <PlaylistMenu playlist={playlist.data} />
          </div>
        )
      }
      details={chart && <OpenChart path={chart} onOpen={open} />}
    >
      {error && <ErrorNotice error={error} />}
      {!isReady && !error && <Loading />}
      {isReady && lines.length === 0 && (
        <Notice title="No songs yet">Open a song in the library, and press the plus beside its heart.</Notice>
      )}
      {isReady && lines.length > 0 && isEditing && (
        <ListBox>
          <LineEditor lines={lines} onChange={change} />
        </ListBox>
      )}
      {isReady && lines.length > 0 && !isEditing && (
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
      {undo && (
        <output className="flex items-center justify-between gap-3 rounded-lg border bg-card py-1.5 pr-2 pl-4">
          <span className="truncate">{undo.what}</span>
          <Button
            variant="outline"
            onClick={() => {
              write.mutate(undo.before);
              setUndo(undefined);
            }}
          >
            Undo
          </Button>
        </output>
      )}
    </Page>
  );
}
