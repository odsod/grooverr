import { createFileRoute, Link } from "@tanstack/react-router";

import { OpenChart } from "@/charts/open-chart";
import { counted } from "@/components/counted";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading, Page } from "@/components/page";
import { PlayerMenu, useChosenPlayer } from "@/players/player-menu";
import { useHeartSongs } from "@/playlists/use-playlists";
import { readOpenSearch } from "@/songs/open-search";
import { PlayStyleSwitch, usePlayStyle } from "@/songs/play-style";
import { SongRow } from "@/songs/song-row";
import { useSongKeys } from "@/songs/use-song-keys";

export const Route = createFileRoute("/_app/picks/hearts")({ validateSearch: readOpenSearch, component: Hearts });

/** The songs with a heart of a player. Each shows only the levels that have one. */
function Hearts() {
  const { chart } = Route.useSearch();
  const navigate = Route.useNavigate();
  const open = (next: string | undefined) => void navigate({ search: { chart: next }, replace: true });
  const { name } = usePlayStyle();
  const { data: songs, error } = useHeartSongs(useChosenPlayer());
  useSongKeys(songs ?? [], chart, open);
  return (
    <Page
      from={<Link to="/picks">Picks</Link>}
      title="Hearts"
      note={songs && counted(songs.length, "song")}
      tools={
        <>
          <PlayerMenu />
          <PlayStyleSwitch />
        </>
      }
      details={chart && <OpenChart path={chart} onOpen={open} />}
    >
      {error && <ErrorNotice error={error} />}
      {!songs && !error && <Loading />}
      {songs?.length === 0 && (
        <Notice title={`No hearts in ${name.toLowerCase()} yet`}>Press the heart on a chart that you like.</Notice>
      )}
      {songs && songs.length > 0 && (
        <ListBox>
          <ul aria-label="Songs">
            {songs.map((each) => (
              <SongRow key={each.song.path} {...each} open={chart} onOpen={open} withPack />
            ))}
          </ul>
        </ListBox>
      )}
    </Page>
  );
}
