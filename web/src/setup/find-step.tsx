import { useId, useState } from "react";

import { Gate } from "@/components/gate";
import { ErrorNotice } from "@/components/notice";
import { Problems } from "@/components/problems";
import { Button } from "@/components/ui/button";
import { Game_Type } from "@/gen/api/grooverr/v1/game_pb";
import { type Found, foundGame, foundSongFolder } from "@/settings/found";
import { FoundLine } from "@/settings/found-line";
import { ReadOnlyNote } from "@/settings/read-only-note";
import type { Detected } from "@/settings/use-detected";
import type { NewGame } from "@/settings/use-games";
import type { SongFolderValues } from "@/settings/use-song-folders";

/** A game or a song folder to add. A song folder without a directory is one that Grooverr makes. */
export type ToAdd = { game?: NewGame; songFolder?: Partial<SongFolderValues> };

type FindStepProps = {
  detected: Detected;
  onUse: (chosen: ToAdd[]) => void;
  onLookAgain: () => void;
  isBusy: boolean;
  /** Why something was not added. */
  error: unknown;
};

/** Shows what Grooverr found, and adds what the person leaves in the list. Nothing is added without them. */
export function FindStep({ detected, onUse, onLookAgain, isBusy, error }: FindStepProps) {
  const { games, songFolders, problems, others, dataDirectories } = detected;
  // Only what a person pressed. All else is as proposed.
  const [pressed, setPressed] = useState<Record<string, boolean>>({});
  const listId = useId();
  const items = itemsOf(detected);
  const isOn = ({ found, isProposed }: Item) => pressed[found.directory] ?? isProposed;
  const chosen = items.filter(isOn);
  const hasFound = games.length + songFolders.length > 0;
  return (
    <Gate title={hasFound ? "Is this yours?" : "Where are your songs?"} isWide>
      <Problems problems={problems} />
      {hasFound ? (
        <p className="text-muted-foreground">
          Grooverr found this, and changed nothing. Take away what it must not use. You can change all of it later.
        </p>
      ) : (
        <NothingFound others={others} dataDirectories={dataDirectories} />
      )}
      {items.length > 0 && (
        <ul aria-label="What to use" className="divide-y rounded-lg border">
          {items.map((item) => {
            const { directory, name } = item.found;
            return (
              <li key={directory}>
                <label htmlFor={`${listId}${directory}`} className="block cursor-pointer">
                  <FoundLine
                    found={item.found}
                    choice={
                      <input
                        id={`${listId}${directory}`}
                        aria-label={name}
                        type="checkbox"
                        checked={isOn(item)}
                        onChange={({ target }) => setPressed({ ...pressed, [directory]: target.checked })}
                        className="mt-0.5 size-4 accent-primary"
                      />
                    }
                  />
                </label>
              </li>
            );
          })}
        </ul>
      )}
      {games.length === 0 && (
        <p className="text-muted-foreground">
          No game is there. Search and sound work without one. Hearts, lists and scores need the data folder of
          DeadSync, ITGmania, StepMania 5 or Project OutFox.
        </p>
      )}
      {items.some(({ found }) => found.isReadOnly) && <ReadOnlyNote />}
      {error !== null && <ErrorNotice error={error} />}
      <div className="flex flex-wrap justify-end gap-2">
        <Button variant="outline" disabled={isBusy} onClick={onLookAgain}>
          Look again
        </Button>
        {items.length > 0 && (
          <Button disabled={isBusy || chosen.length === 0} onClick={() => onUse(chosen.map(({ toAdd }) => toAdd))}>
            {isBusy ? "Reading…" : "Use this"}
          </Button>
        )}
      </div>
    </Gate>
  );
}

/** One line of the list. `isProposed` is if it is chosen until somebody presses it. */
type Item = { found: Found; isProposed: boolean; toAdd: ToAdd };

function itemsOf({ games, songFolders, problems, others }: Detected): Item[] {
  const items: Item[] = [
    ...games.map((game) => {
      const { type, directory, displayName } = game;
      return { found: foundGame(game), isProposed: true, toAdd: { game: { type, directory, displayName } } };
    }),
    ...songFolders.map((songFolder) => {
      const { directory, displayName } = songFolder;
      return {
        found: foundSongFolder(songFolder),
        isProposed: true,
        toAdd: { songFolder: { directory, displayName } },
      };
    }),
  ];
  const deadSync = games.find(({ type }) => type === Game_Type.DEADSYNC);
  if (songFolders.length > 0 || problems.length > 0 || deadSync?.writable === false) return items;
  // A place for the first songs: in the game, or else one that Grooverr makes.
  const directory = deadSync ? `${deadSync.directory}/songs` : "";
  const about = "Empty, for your first packs";
  return [
    ...items,
    {
      found: { name: "A new song folder", about, directory, isReadOnly: false, problems: [] },
      // With something else there, it is perhaps the wrong folder.
      isProposed: others.length === 0,
      toAdd: { songFolder: directory ? { directory } : {} },
    },
  ];
}

/** What is there instead, so that the person knows which folder they gave it. */
function NothingFound({ others, dataDirectories }: Pick<Detected, "others" | "dataDirectories">) {
  const places = dataDirectories.join(" and ");
  return (
    <div className="grid gap-2 text-muted-foreground">
      <p className="wrap-anywhere">
        Grooverr looked in {places}, and found no game and no packs.
        {others.length === 0 ? " Nothing is there." : " This is there:"}
      </p>
      {others.length > 0 && (
        <ul aria-label="What is there" className="max-h-40 overflow-y-auto rounded-md bg-muted p-2 font-mono text-xs">
          {others.map((directory) => (
            <li key={directory} className="wrap-anywhere">
              {directory}
            </li>
          ))}
        </ul>
      )}
      <p>
        To give it another folder, change the one that is mounted there, in the command that starts Grooverr. Then start
        it again.
      </p>
    </div>
  );
}
