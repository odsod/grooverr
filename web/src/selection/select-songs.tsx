import type { ComponentProps } from "react";

import { lineOfSong } from "@/selection/lines";
import { SelectionBar } from "@/selection/selection-bar";
import { useSelection } from "@/selection/use-selection";
import { SongTable } from "@/songs/song-row";

type SelectSongsProps = Omit<ComponentProps<typeof SongTable>, "selection"> & {
  /** How many there are, if not all are loaded. */
  total?: number;
  loadAll?: () => Promise<string[] | undefined>;
};

/** A table of songs of the library, of which a person can select many. */
export function SelectSongs({ total, loadAll, ...table }: SelectSongsProps) {
  const { songs, open, levels } = table;
  const selection = useSelection({
    ids: songs.map(({ song }) => song.path),
    total: total ?? songs.length,
    ...(loadAll && { loadAll }),
  });
  const { chosen, onSwitch } = selection;
  return (
    <>
      <SongTable {...table} selection={selection} />
      {chosen && (
        <SelectionBar
          lines={songs.filter(({ song }) => chosen.has(song.path)).map(lineOfSong)}
          what="song"
          open={open}
          {...(levels && { levels })}
          onEnd={onSwitch}
        />
      )}
    </>
  );
}
