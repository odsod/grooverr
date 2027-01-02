import { ErrorNotice } from "@/components/notice";
import { ListBox, Loading } from "@/components/page";
import { Button } from "@/components/ui/button";
import { moreOf } from "@/discover/listed";
import { NothingFits } from "@/library/nothing-fits";
import type { LibrarySearch, SongSearch } from "@/library/search";
import { useFoundSongs } from "@/library/use-found-songs";
import { allPagesOf } from "@/selection/all-pages-of";
import { SelectSongs } from "@/selection/select-songs";
import type { Opened } from "@/songs/open-search";
import { useSongList } from "@/songs/use-song-list";

const SONGS_AT_ONCE = 100;

type SongResultsProps = {
  search: SongSearch;
  onChange: (change: LibrarySearch) => void;
  onOpen: (next: Opened) => void;
};

/** The songs of all packs that fit a search. */
export function SongResults({ search, onChange, onOpen }: SongResultsProps) {
  const list = useFoundSongs(search, SONGS_AT_ONCE);
  const songs = list.data?.pages.flatMap((page) => page.songs) ?? [];
  useSongList(songs, search, onOpen, { onMore: moreOf(list) });
  if (list.isPending) return <Loading />;
  return (
    <>
      {list.error && <ErrorNotice error={list.error} />}
      {list.data && songs.length === 0 && <NothingFits title="No songs" search={search} onChange={onChange} />}
      {songs.length > 0 && (
        <ListBox>
          <SelectSongs
            name="Songs"
            songs={songs}
            total={list.data?.pages.at(-1)?.totalSize ?? 0}
            loadAll={async () => (await allPagesOf(list))?.flatMap((page) => page.songs.map(({ song }) => song.path))}
            open={search}
            onOpen={onOpen}
            withPack
            levels={search}
          />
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
