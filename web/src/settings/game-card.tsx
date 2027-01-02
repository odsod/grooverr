import { Gamepad2Icon } from "lucide-react";
import { useId } from "react";

import { counted } from "@/components/counted";
import { Switch } from "@/components/ui/switch";
import { type Game, Game_Type } from "@/gen/api/grooverr/v1/game_pb";
import { useIsAdmin } from "@/playlists/use-can-change";
import { FolderCard } from "@/settings/folder-card";
import { GameForm } from "@/settings/game-form";
import { canWrite, GAME_TYPES, type GameValues, useGameChanges } from "@/settings/use-games";

type GameCardProps = { game: Game; isFirst: boolean };

/** A game: its players, if its plays count, and what a person must correct. */
export function GameCard({ game, isFirst }: GameCardProps) {
  const { path, position, type, displayName, directory, profileCount, playsEnabled, writable, problems } = game;
  const id = useId();
  const isAdmin = useIsAdmin();
  const { save, remove } = useGameChanges();
  const change = (values: Partial<GameValues>) => save.mutate({ path, game: values });
  const facts = [GAME_TYPES[type], counted(profileCount, "player"), !writable && "Read-only"];
  return (
    <FolderCard
      icon={<Gamepad2Icon />}
      name={displayName}
      directory={directory}
      facts={facts.filter(Boolean).join(" · ")}
      problems={problems}
      actions={
        isAdmin
          ? {
              onMoveUp: isFirst ? undefined : () => change({ position: position - 1 }),
              onRemove: () => remove.mutate(path),
              renderForm: (onDone) => <EditGame game={game} onDone={onDone} />,
              isBusy: save.isPending || remove.isPending,
              error: save.error ?? remove.error,
            }
          : undefined
      }
      question="Its players, scores, courses and playlists are then not in Grooverr any more."
    >
      {!canWrite(type) && (
        <p className="text-muted-foreground">
          Grooverr only reads {GAME_TYPES[type]}, and changes nothing there.
          {type === Game_Type.ITGMANIA && (
            <>
              {" "}
              It keeps only the best scores of each chart, so plays can be missing. With <code>
                DisableUploadDir=0
              </code>{" "}
              in its <code>Preferences.ini</code>, it keeps each play from then on.
            </>
          )}
        </p>
      )}
      <div className="flex items-center gap-3">
        <p id={id} className="min-w-0 flex-1">
          Count the plays
        </p>
        <Switch
          aria-labelledby={id}
          checked={playsEnabled}
          disabled={!isAdmin}
          onCheckedChange={(isOn) => change({ playsEnabled: isOn })}
        />
      </div>
    </FolderCard>
  );
}

function EditGame({ game, onDone }: { game: Game; onDone: () => void }) {
  const { save } = useGameChanges();
  return (
    <GameForm
      game={game}
      isBusy={save.isPending}
      error={save.error}
      onSubmit={(values) =>
        save.mutate({ path: game.path, game: values, updateMask: { paths: pathsOf(game) } }, { onSuccess: onDone })
      }
    />
  );
}

/** Also what the form left empty, so that it is cleared. */
function pathsOf({ type }: Game): string[] {
  return ["directory", "display_name", type === Game_Type.DEADSYNC ? "game_courses_directories" : "time_zone"];
}
