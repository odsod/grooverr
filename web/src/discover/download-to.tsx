import { useState } from "react";

import { Select } from "@/components/select";
import type { SongFolder } from "@/gen/api/grooverr/v1/song_folder_pb";
import { isReadOnly, useSongFolders } from "@/settings/use-song-folders";

const KEY = "download to";

/** Where new songs go: the last choice in this browser, or else the first that can be written. The API has no default (ADR-0056). */
export function downloadFolder(songFolders: SongFolder[]): string | undefined {
  const open = songFolders.filter((each) => !isReadOnly(each));
  return (open.find(({ path }) => path === localStorage.getItem(KEY)) ?? open[0])?.path;
}

/** Chooses the song folder of new downloads. Nothing shows if there is only one that can be written. */
export function DownloadTo() {
  const { data: songFolders } = useSongFolders();
  const [, setChosen] = useState<string>();
  const open = songFolders.filter((each) => !isReadOnly(each));
  if (open.length < 2) return null;
  return (
    <label className="flex items-center gap-2 whitespace-nowrap text-muted-foreground">
      Download to
      <Select
        className="w-auto max-w-64 text-foreground"
        value={downloadFolder(songFolders)}
        onChange={({ target }) => {
          localStorage.setItem(KEY, target.value);
          setChosen(target.value);
        }}
      >
        {open.map(({ path, displayName }) => (
          <option key={path} value={path}>
            {displayName}
          </option>
        ))}
      </Select>
    </label>
  );
}
