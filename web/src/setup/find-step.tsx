import { useId, useState } from "react";

import { Gate } from "@/components/gate";
import { ErrorNotice } from "@/components/notice";
import { Problems } from "@/components/problems";
import { Button } from "@/components/ui/button";
import { type Game, Game_Type } from "@/gen/api/grooverr/v1/game_pb";
import type { SongFolder } from "@/gen/api/grooverr/v1/song_folder_pb";
import { type Found, foundGame, foundSongFolder } from "@/settings/found";
import { FoundLine } from "@/settings/found-line";
import { ReadOnlyNote } from "@/settings/read-only-note";
import type { Detected } from "@/settings/use-detected";

/** What to add. A song folder without a directory is one that Grooverr makes. */
export type Chosen = { games: Game[]; songFolders: Partial<Pick<SongFolder, "directory" | "displayName">>[] };

type FindStepProps = {
  detected: Detected;
  onUse: (chosen: Chosen) => void;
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
  const fresh = newSongFolder(detected);
  const isOn = (directory: string, atFirst = true) => pressed[directory] ?? atFirst;
  const chosen = {
    games: games.filter(({ directory }) => isOn(directory)),
    songFolders: [
      ...songFolders.filter(({ directory }) => isOn(directory)),
      ...(fresh && isOn(NEW, others.length === 0) ? [fresh] : []),
    ],
  };
  const lineOf = (id: string, found: Found, atFirst?: boolean) => (
    <li key={id}>
      <label htmlFor={`${listId}${id}`} className="block cursor-pointer">
        <FoundLine
          found={found}
          choice={
            <input
              id={`${listId}${id}`}
              aria-label={found.name}
              type="checkbox"
              checked={isOn(id, atFirst)}
              onChange={({ target }) => setPressed({ ...pressed, [id]: target.checked })}
              className="mt-0.5 size-4 accent-primary"
            />
          }
        />
      </label>
    </li>
  );
  const found = [...games.map(foundGame), ...songFolders.map(foundSongFolder)];
  return (
    <Gate title={found.length > 0 ? "Is this yours?" : "Where are your songs?"} isWide>
      <Problems problems={problems} />
      {found.length > 0 ? (
        <p className="text-muted-foreground">
          Grooverr found this, and changed nothing. Take away what it must not use. You can change all of it later.
        </p>
      ) : (
        <NothingFound others={others} dataDirectories={dataDirectories} />
      )}
      {(found.length > 0 || fresh) && (
        <ul aria-label="What to use" className="divide-y rounded-lg border">
          {found.map((each) => lineOf(each.directory, each))}
          {fresh &&
            lineOf(
              NEW,
              {
                name: "A new song folder",
                about: "Empty, for your first packs",
                directory: fresh.directory ?? "",
                isReadOnly: false,
                problems: [],
              },
              others.length === 0,
            )}
        </ul>
      )}
      {games.length === 0 && (
        <p className="text-muted-foreground">
          No game is there. Search and sound work without one. Hearts, lists and scores need the data folder of
          DeadSync, ITGmania, StepMania 5 or Project OutFox.
        </p>
      )}
      {found.some(({ isReadOnly }) => isReadOnly) && <ReadOnlyNote />}
      {error !== null && <ErrorNotice error={error} />}
      <div className="flex flex-wrap justify-end gap-2">
        <Button variant="outline" disabled={isBusy} onClick={onLookAgain}>
          Look again
        </Button>
        {(found.length > 0 || fresh) && (
          <Button
            disabled={isBusy || chosen.games.length + chosen.songFolders.length === 0}
            onClick={() => onUse(chosen)}
          >
            {isBusy ? "Reading…" : "Use this"}
          </Button>
        )}
      </div>
    </Gate>
  );
}

/** The one that is not there yet has no directory to know it by. */
const NEW = "new";

/** A place for the first songs, if there are none and Grooverr can keep them: in the game, or else one of its own. */
function newSongFolder({ games, songFolders, problems }: Detected): Chosen["songFolders"][number] | undefined {
  if (songFolders.length > 0 || problems.length > 0) return undefined;
  const game = games.find(({ type }) => type === Game_Type.DEADSYNC);
  if (!game) return {};
  return game.writable ? { directory: `${game.directory}/songs` } : undefined;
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
