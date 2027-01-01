import { createFileRoute, Link } from "@tanstack/react-router";

import { OpenChart } from "@/charts/open-chart";
import { counted } from "@/components/counted";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading, Page } from "@/components/page";
import { NoPlayer } from "@/players/no-player";
import { PlayerMenu, useChosenPlayer } from "@/players/player-menu";
import { useHeartSongs } from "@/playlists/use-playlists";
import { type Opened, readOpenSearch } from "@/songs/open-search";
import { PlayStyleSwitch, usePlayStyle } from "@/songs/play-style";
import { SongTable } from "@/songs/song-row";
import { useSongList } from "@/songs/use-song-list";

export const Route = createFileRoute("/_app/picks/hearts")({ validateSearch: readOpenSearch, component: HeartsPage });

function HeartsPage() {
  const player = useChosenPlayer();
  if (player !== "") return <Hearts player={player} />;
  return (
    <Page from={<Link to="/picks">Picks</Link>} title="Hearts" tools={<PlayerMenu />}>
      <Notice title="Whose hearts?">
        <NoPlayer />
      </Notice>
    </Page>
  );
}

/** The songs with a heart of a player. Each shows only the levels that have one. */
function Hearts({ player }: { player: string }) {
  const opened = Route.useSearch();
  const navigate = Route.useNavigate();
  const open = (next: Opened) => void navigate({ search: next, replace: true });
  const { name } = usePlayStyle();
  const { data: songs, error } = useHeartSongs(player);
  useSongList(songs ?? [], opened, open);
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
      details={opened.chart && <OpenChart path={opened.chart} song={opened.song} onOpen={open} />}
    >
      {error && <ErrorNotice error={error} />}
      {!songs && !error && <Loading />}
      {songs?.length === 0 && (
        <Notice title={`No hearts in ${name.toLowerCase()} yet`}>Press the heart on a chart that you like.</Notice>
      )}
      {songs && songs.length > 0 && (
        <ListBox>
          <SongTable name="Songs" songs={songs} open={opened} onOpen={open} withPack />
        </ListBox>
      )}
    </Page>
  );
}
