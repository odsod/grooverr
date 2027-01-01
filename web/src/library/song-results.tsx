import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading } from "@/components/page";
import { Button } from "@/components/ui/button";
import { moreOf } from "@/discover/listed";
import type { SongSearch } from "@/library/search";
import { useFoundSongs } from "@/library/use-found-songs";
import { SongRow } from "@/songs/song-row";
import { useSongList } from "@/songs/use-song-list";

const SONGS_AT_ONCE = 100;

type SongResultsProps = { search: SongSearch; onOpen: (chart: string) => void };

/** The songs of all packs that fit a search. */
export function SongResults({ search, onOpen }: SongResultsProps) {
  const list = useFoundSongs(search, SONGS_AT_ONCE);
  const songs = list.data?.pages.flatMap((page) => page.songs) ?? [];
  useSongList(songs, search.chart, onOpen, moreOf(list));
  if (list.isPending) return <Loading />;
  return (
    <>
      {list.error && <ErrorNotice error={list.error} />}
      {list.data && songs.length === 0 && <Notice title="No songs">None fits the search.</Notice>}
      {songs.length > 0 && (
        <ListBox>
          <ul aria-label="Songs">
            {songs.map((each) => (
              <SongRow key={each.song.path} {...each} open={search.chart} onOpen={onOpen} withPack levels={search} />
            ))}
          </ul>
          {list.hasNextPage && (
            <Button
              variant="ghost"
              className="w-full"
              disabled={list.isFetchingNextPage}
              onClick={() => void list.fetchNextPage()}
            >
              Show more
            </Button>
          )}
        </ListBox>
      )}
    </>
  );
}
