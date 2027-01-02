import { PlusIcon } from "lucide-react";
import { type ReactNode, useState } from "react";

import { fieldErrors } from "@/api/errors";
import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Loading } from "@/components/page";
import { Select } from "@/components/select";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTrigger } from "@/components/ui/dialog";
import { type Game, Game_Type } from "@/gen/api/grooverr/v1/game_pb";
import type { SongFolder } from "@/gen/api/grooverr/v1/song_folder_pb";
import { type Found, foundGame, foundSongFolder } from "@/settings/found";
import { FoundLine } from "@/settings/found-line";
import { BOX } from "@/settings/section";
import { SongFolderForm } from "@/settings/song-folder-form";
import { useDetected } from "@/settings/use-detected";
import { GAME_TYPES, useGameChanges } from "@/settings/use-games";
import { useSongFolderChanges } from "@/settings/use-song-folders";

/** The button to add a song folder, and what it opens. */
export function AddSongFolder() {
  const [isOpen, setIsOpen] = useState(false);
  return (
    <AddDialog title="Add a song folder" isOpen={isOpen} onOpenChange={setIsOpen}>
      <NewSongFolder onDone={() => setIsOpen(false)} />
    </AddDialog>
  );
}

/** The same for a game. */
export function AddGame() {
  const [isOpen, setIsOpen] = useState(false);
  return (
    <AddDialog title="Add a game" isOpen={isOpen} onOpenChange={setIsOpen}>
      <NewGame onDone={() => setIsOpen(false)} />
    </AddDialog>
  );
}

type AddDialogProps = { title: string; isOpen: boolean; onOpenChange: (isOpen: boolean) => void; children: ReactNode };

function AddDialog({ title, isOpen, onOpenChange, children }: AddDialogProps) {
  return (
    <Dialog open={isOpen} onOpenChange={onOpenChange}>
      <DialogTrigger asChild>
        <Button variant="outline" className="justify-self-start">
          <PlusIcon />
          {title}
        </Button>
      </DialogTrigger>
      <DialogContent title={title}>{children}</DialogContent>
    </Dialog>
  );
}

function NewSongFolder({ onDone }: { onDone: () => void }) {
  const detected = useDetected();
  const { add } = useSongFolderChanges();
  const addOne = (values: Partial<Pick<SongFolder, "directory" | "displayName">>) =>
    add.mutate(values, { onSuccess: onDone });
  return (
    <>
      <FoundList
        detected={detected}
        found={detected.data?.songFolders.map((songFolder) => ({
          ...foundSongFolder(songFolder),
          onAdd: () => addOne({ directory: songFolder.directory, displayName: songFolder.displayName }),
        }))}
        isBusy={add.isPending}
      />
      <SongFolderForm name="Add" isBusy={add.isPending} error={add.error} onSubmit={addOne} />
    </>
  );
}

function NewGame({ onDone }: { onDone: () => void }) {
  const detected = useDetected();
  const { add } = useGameChanges();
  if (add.data) return <SongsOf game={add.data} onDone={onDone} />;
  const fields = fieldErrors(add.error);
  return (
    <>
      <FoundList
        detected={detected}
        found={detected.data?.games.map((game) => ({
          ...foundGame(game),
          onAdd: () => add.mutate({ type: game.type, directory: game.directory, displayName: game.displayName }),
        }))}
        isBusy={add.isPending}
      />
      <form
        className="grid gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          const form = new FormData(event.currentTarget);
          const type = TYPES.find((each) => String(each) === form.get("type"));
          if (type !== undefined) add.mutate({ type, directory: textOf(form, "directory").trim() });
        }}
      >
        <label className="grid gap-1.5 font-medium">
          Which game
          <Select name="type">
            {TYPES.map((type) => (
              <option key={type} value={type}>
                {GAME_TYPES[type]}
              </option>
            ))}
          </Select>
        </label>
        <Field
          label="Folder"
          name="directory"
          placeholder="/data/deadsync"
          hint="The data folder of the game: the full path, as Grooverr sees it."
          error={fields["game.directory"]}
          autoComplete="off"
          required
        />
        {add.error && fields["game.directory"] === undefined && <ErrorNotice error={add.error} />}
        <Button type="submit" variant="outline" disabled={add.isPending} className="justify-self-end">
          Add
        </Button>
      </form>
    </>
  );
}

const TYPES = [Game_Type.DEADSYNC, Game_Type.ITGMANIA, Game_Type.STEPMANIA, Game_Type.PROJECT_OUTFOX];

/** A game and its songs are added apart, so this offers the songs that are in its folder (ADR-0055). */
function SongsOf({ game, onDone }: { game: Game; onDone: () => void }) {
  const detected = useDetected();
  const { add } = useSongFolderChanges();
  const own = detected.data?.songFolders.filter(({ directory }) => directory.startsWith(`${game.directory}/`));
  return (
    <>
      <p>
        {game.displayName} is added.
        {own && own.length > 0 && " It has songs of its own. Add them too?"}
      </p>
      <FoundList
        detected={detected}
        found={own?.map((songFolder) => ({
          ...foundSongFolder(songFolder),
          onAdd: () => add.mutate({ directory: songFolder.directory, displayName: songFolder.displayName }),
        }))}
        isBusy={add.isPending}
      />
      {add.error && <ErrorNotice error={add.error} />}
      <Button className="justify-self-end" onClick={onDone}>
        Done
      </Button>
    </>
  );
}

type FoundListProps = {
  detected: Pick<ReturnType<typeof useDetected>, "error" | "isPending">;
  found: (Found & { onAdd: () => void })[] | undefined;
  isBusy: boolean;
};

/** What Grooverr found, each with a button to add it. */
function FoundList({ detected, found = [], isBusy }: FoundListProps) {
  if (detected.error) return <ErrorNotice error={detected.error} />;
  if (detected.isPending) return <Loading />;
  if (found.length === 0) return null;
  return (
    <ul aria-label="Found" className={`${BOX} divide-y`}>
      {found.map(({ onAdd, ...each }) => (
        <li key={each.directory}>
          <FoundLine
            found={each}
            action={
              <Button variant="outline" aria-label={`Add ${each.name}`} disabled={isBusy} onClick={onAdd}>
                Add
              </Button>
            }
          />
        </li>
      ))}
    </ul>
  );
}
