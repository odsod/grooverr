import { createFileRoute, Link } from "@tanstack/react-router";
import { HeadingIcon, PencilIcon } from "lucide-react";
import { useState } from "react";

import { OpenChart } from "@/charts/open-chart";
import { counted } from "@/components/counted";
import { TableSection } from "@/components/list-section";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading, Page } from "@/components/page";
import { Table, TableHeading } from "@/components/table/table";
import { Button } from "@/components/ui/button";
import { UndoBar } from "@/components/undo-bar";
import type { Playlist_Section, Playlist_Section_Entry } from "@/gen/api/grooverr/v1/playlist_pb";
import { LineEditor, NEW_HEADING } from "@/playlists/line-editor";
import { type Line, toLines, toSections } from "@/playlists/lines";
import { PlaylistMenu } from "@/playlists/playlist-menu";
import { useCanChange } from "@/playlists/use-can-change";
import { usePlaylist, usePlaylistSongs, useWritePlaylist } from "@/playlists/use-playlists";
import { type Opened, readOpenSearch } from "@/songs/open-search";
import { PlayStyleSwitch } from "@/songs/play-style";
import { SongRow, useSongTable } from "@/songs/song-row";
import { useSongList } from "@/songs/use-song-list";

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
  const opened = Route.useSearch();
  const navigate = Route.useNavigate();
  const open = (next: Opened) => void navigate({ search: next, replace: true });

  const playlist = usePlaylist(path);
  const songs = usePlaylistSongs(path);
  const found = new Map(songs.data?.map((each) => [each.song.path, each]));
  const sections = playlist.data?.sections ?? [];
  const entries = sections.flatMap((section) => section.entries);
  const inOrder = entries.flatMap(({ line }) => found.get(line.value ?? "") ?? []);
  const [isEditing, setIsEditing] = useState(false);
  useSongList(inOrder, opened, open, { hasKeys: !isEditing });
  // A song can be in the list more than once, but it has one row in the table.
  const { table, layout, menu, measure } = useSongTable({
    songs: songs.data ?? [],
    open: opened,
    onOpen: open,
    withPack: true,
  });

  const write = useWritePlaylist(path);
  const canChange = useCanChange();
  const [undo, setUndo] = useState<{ what: string; before: Playlist_Section[] }>();
  const lines = toLines(sections);
  const change = (next: Line[], what: string) => {
    setUndo({ what, before: sections });
    write.mutate(toSections(next));
  };

  const showEntry = ({ displayName, line }: Playlist_Section_Entry, index: number) => {
    const song = found.get(line.value ?? "");
    if (song) return <SongRow key={index} row={table.getRow(song.song.path)} layout={layout} />;
    return (
      <tr key={index} className="flex min-h-12 items-center border-b px-3 text-muted-foreground">
        <td className="p-0">{displayName || line.value} (not in the library)</td>
      </tr>
    );
  };
  // Only while the playlist is as the last change left it. Else it would also take back what somebody else did.
  const canUndo = write.isPending || (write.isSuccess && write.data.etag === playlist.data?.etag);
  const error = write.error ?? playlist.error ?? songs.error;
  const isReady = playlist.data && songs.data;
  return (
    <Page
      from={<Link to="/picks">Picks</Link>}
      title={playlist.data?.displayName ?? "Playlist"}
      note={playlist.data && counted(playlist.data.songCount, "song")}
      tools={
        <>
          <PlayStyleSwitch />
          {playlist.data && canChange(playlist.data.player) && (
            <div className="ml-auto flex gap-2">
              {isEditing && (
                <Button
                  variant="outline"
                  onClick={() =>
                    change([{ id: "new", type: "heading", name: NEW_HEADING }, ...lines], "Added a heading")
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
          )}
        </>
      }
      details={opened.chart && <OpenChart path={opened.chart} song={opened.song} onOpen={open} />}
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
          <Table ref={measure} aria-label="Songs">
            <TableHeading table={table} layout={layout} menu={menu} />
            {sections.map((section, index) => (
              // Two sections can have the same heading.
              <TableSection key={index} name={section.displayName}>
                {section.entries.map(showEntry)}
              </TableSection>
            ))}
          </Table>
        </ListBox>
      )}
      {undo && canUndo && (
        <UndoBar
          what={undo.what}
          onUndo={() => {
            write.mutate(undo.before);
            setUndo(undefined);
          }}
        />
      )}
    </Page>
  );
}
