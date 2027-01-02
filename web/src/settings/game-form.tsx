import { useId } from "react";

import { fieldErrors } from "@/api/errors";
import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { type Game, Game_Type } from "@/gen/api/grooverr/v1/game_pb";
import type { GameValues } from "@/settings/use-games";

type GameFormProps = {
  game: Game;
  isBusy: boolean;
  error: unknown;
  onSubmit: (values: Partial<GameValues>) => void;
};

/** What a person sets for a game that is there. Which one it is stays. */
export function GameForm({ game, isBusy, error, onSubmit }: GameFormProps) {
  const fields = fieldErrors(error);
  const isDeadSync = game.type === Game_Type.DEADSYNC;
  // That of a list has the number of the line, such as `[1]`.
  const ofCourses = Object.entries(fields).find(([field]) => field.startsWith("game.game_courses_directories"))?.[1];
  const errors = {
    directory: fields["game.directory"],
    name: fields["game.display_name"],
    timeZone: fields["game.time_zone"],
    courses: ofCourses,
  };
  const coursesId = useId();
  return (
    <form
      className="grid gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        const form = new FormData(event.currentTarget);
        const read = (name: string) => textOf(form, name).trim();
        const values = { directory: read("directory"), displayName: read("name") };
        if (isDeadSync) {
          const lines = read("courses").split("\n");
          onSubmit({ ...values, gameCoursesDirectories: lines.map((line) => line.trim()).filter(Boolean) });
        } else {
          const timeZone = read("timeZone");
          onSubmit({ ...values, ...(timeZone && { timeZone }) });
        }
      }}
    >
      <Field
        label="Folder"
        name="directory"
        defaultValue={game.directory}
        hint="The data folder of the game: the full path, as Grooverr sees it."
        error={errors.directory}
        autoComplete="off"
        required
      />
      <Field label="Name" name="name" defaultValue={game.displayName} error={errors.name} autoComplete="off" required />
      {isDeadSync ? (
        <div className="grid gap-1.5">
          <label htmlFor={coursesId} className="font-medium">
            Courses, as the game sees them
          </label>
          <textarea
            id={coursesId}
            name="courses"
            rows={2}
            defaultValue={game.gameCoursesDirectories.join("\n")}
            aria-invalid={errors.courses !== undefined}
            aria-describedby={`${coursesId}-note`}
            className="w-full rounded-md border border-input bg-card p-2 outline-none focus-visible:ring-2 focus-visible:ring-ring"
          />
          <p id={`${coursesId}-note`} className={errors.courses ? "text-destructive" : "text-muted-foreground"}>
            {errors.courses ??
              "The full path of the folder of the courses on the machine of the game, one on each line. Else Grooverr does not know of which course a score is. Empty if it is the same as here."}
          </p>
        </div>
      ) : (
        <Field
          label="Time zone"
          name="timeZone"
          defaultValue={game.timeZone}
          placeholder="Europe/Stockholm"
          hint="Of the machine of the game. Empty if it is that of the server."
          error={errors.timeZone}
          autoComplete="off"
        />
      )}
      {error !== null && Object.values(errors).every((each) => each === undefined) && <ErrorNotice error={error} />}
      <Button type="submit" disabled={isBusy} className="justify-self-end">
        Save
      </Button>
    </form>
  );
}
