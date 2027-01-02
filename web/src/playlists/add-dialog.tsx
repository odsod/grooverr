import { CheckIcon, PlusIcon } from "lucide-react";
import { useState } from "react";

import { counted } from "@/components/counted";
import { ErrorNotice } from "@/components/notice";
import { Loading } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { CourseChoices } from "@/courses/course-choices";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import type { Playlist } from "@/gen/api/grooverr/v1/playlist_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { useChosenPlayer, useOtherPlayer } from "@/players/player-menu";
import { NewPlaylist } from "@/playlists/new-playlist";
import { useCanChange, useCanMake } from "@/playlists/use-can-change";
import { usePlaylists, usePlaylistsWith } from "@/playlists/use-playlists";
import { useGameName } from "@/settings/use-games";

type AddDialogProps = {
  song: Song;
  /** The open one, for a course. A playlist gets the whole song. */
  chart: Chart;
  onClose: () => void;
};

/** Shows which playlists and courses have a song. A press adds it or takes it off, so no question is needed. */
export function AddDialog({ song, chart, onClose }: AddDialogProps) {
  const player = useChosenPlayer();
  const other = useOtherPlayer(player);
  const lists = usePlaylists(player);
  const { paths, error, change } = usePlaylistsWith(song);
  const canChange = useCanChange();
  const canMake = useCanMake();
  const gameName = useGameName();
  const [isNew, setIsNew] = useState(false);
  const showList = (playlist: Playlist) => {
    const { path, displayName, songCount, game } = playlist;
    const isOn = paths?.has(path) ?? false;
    return (
      <li key={path}>
        <Button
          variant="ghost"
          aria-pressed={isOn}
          // Without the answer, nobody knows what a press means.
          disabled={!paths || !canChange(playlist)}
          className="w-full justify-start px-2"
          onClick={() => change({ playlist: path, on: !isOn })}
        >
          {isOn ? <CheckIcon className="text-primary" /> : <PlusIcon className="text-muted-foreground" />}
          <span className="min-w-0 flex-1 truncate text-left">{displayName}</span>
          <span className="text-sm text-muted-foreground tabular-nums">
            {[gameName(game), counted(songCount, "song")].filter(Boolean).join(" · ")}
          </span>
        </Button>
      </li>
    );
  };
  const { own = [], shared = [] } = lists.data ?? {};
  const problem = error ?? lists.error;
  return (
    <Dialog open onOpenChange={onClose}>
      <DialogContent title="Playlists and courses">
        <p className="wrap-anywhere">
          {song.displayName} <span className="text-muted-foreground">{song.artist}</span>
        </p>
        {problem && <ErrorNotice error={problem} />}
        {lists.isPending && <Loading />}
        {own.length > 0 && (
          <section aria-label="Playlists of the player">
            {/* The choice in Picks and Scores goes along to all pages. */}
            {other !== undefined && <h3 className="font-display text-muted-foreground">Of {other}</h3>}
            <ul>{own.map(showList)}</ul>
          </section>
        )}
        {shared.length > 0 && (
          <section aria-label="For everybody">
            <h3 className="font-display text-muted-foreground">For everybody</h3>
            <ul>{shared.map(showList)}</ul>
          </section>
        )}
        <CourseChoices song={song} chart={chart} />
        {isNew && <NewPlaylist player={player} songs={[song.path]} onMade={() => setIsNew(false)} />}
        {!isNew && canMake(player) && (
          <Button variant="outline" className="justify-self-start" onClick={() => setIsNew(true)}>
            <PlusIcon />
            New playlist
          </Button>
        )}
      </DialogContent>
    </Dialog>
  );
}
