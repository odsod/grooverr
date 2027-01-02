import { CheckIcon, PlusIcon } from "lucide-react";
import { useState } from "react";

import { counted } from "@/components/counted";
import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Loading } from "@/components/page";
import { Button } from "@/components/ui/button";
import { DialogContent } from "@/components/ui/dialog";
import { entryOf, type Stage, useAddStages, useCourses, useCreateCourse } from "@/courses/use-courses";
import { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { GameSelect } from "@/playlists/game-select";
import { nameProblem } from "@/playlists/name-problem";
import { useCanChangeCourse, useWritableGames } from "@/playlists/use-can-change";
import { LevelStep } from "@/selection/level-step";
import type { Level, Line } from "@/selection/lines";
import { useGameName } from "@/settings/use-games";

type PutInCourseProps = {
  /** What is selected. */
  lines: Line[];
  /** If each has only the level that is meant, so that nothing asks for it. */
  hasLevels: boolean;
  startAt: (levels: Level[]) => Level | undefined;
};

/** A course of the list, or a new one, which has no path yet. */
type Target = { name: string; path?: string; game?: string };

/** Asks for the course, and then for the levels, if they are not known. */
export function PutInCourse({ lines, hasLevels, startAt }: PutInCourseProps) {
  const courses = useCourses();
  const add = useAddStages();
  const create = useCreateCourse();
  const canChange = useCanChangeCourse();
  const games = useWritableGames()("");
  const gameName = useGameName();
  const [target, setTarget] = useState<Target>();
  const [isNew, setIsNew] = useState(false);
  const [done, setDone] = useState<string[]>([]);
  const fitting = lines.map(withNameable).filter(({ levels }) => levels.length > 0);
  const without = lines.length - fitting.length;
  const isPending = add.isPending || create.isPending;
  const problem = nameProblem(create.error, "course");

  const onSuccess = (course: { path: string }) => {
    setDone([...done, course.path]);
    setTarget(undefined);
    setIsNew(false);
  };
  // A name that is taken is corrected where it was written.
  const onError = (failure: Error) => {
    if (nameProblem(failure, "course") !== undefined) setTarget(undefined);
  };
  const put = ({ path, name, game }: Target, stages: Stage[]) => {
    if (path !== undefined) add.mutate({ path, stages }, { onSuccess });
    else
      create.mutate({ displayName: name, entries: stages.map(entryOf), ...(game && { game }) }, { onSuccess, onError });
  };
  const choose = (next: Target) => {
    add.reset();
    create.reset();
    if (!hasLevels) setTarget(next);
    else
      put(
        next,
        fitting.flatMap(({ song, levels }) => levels.map(({ difficulty }) => ({ song, difficulty }))),
      );
  };

  if (target)
    return (
      <DialogContent title={`Levels in ${target.name}`}>
        <LevelStep
          lines={fitting}
          startAt={startAt}
          goName={(count) => `Add ${counted(count, "song")}`}
          onGo={(picks) => put(target, picks)}
          isPending={isPending}
          error={add.error ?? create.error}
          onBack={() => setTarget(undefined)}
          backName="Back"
        />
      </DialogContent>
    );
  const all = courses.data?.filter(canChange) ?? [];
  const error = courses.error ?? add.error ?? (problem === undefined ? create.error : null);
  return (
    <DialogContent title="Put them in a course">
      {without > 0 && (
        <p>{counted(without, hasLevels ? "chart" : "song")} left out. A course takes no edits and no broken songs.</p>
      )}
      {error && <ErrorNotice error={error} />}
      {courses.isPending && <Loading />}
      {all.length > 0 && (
        <ul aria-label="Courses">
          {all.map(({ path, displayName, entries, game }) => (
            <li key={path}>
              <Button
                variant="ghost"
                className="w-full justify-start px-2"
                disabled={isPending || fitting.length === 0 || done.includes(path)}
                onClick={() => choose({ path, name: displayName })}
              >
                {done.includes(path) ? (
                  <CheckIcon className="text-primary" />
                ) : (
                  <PlusIcon className="text-muted-foreground" />
                )}
                <span className="min-w-0 flex-1 truncate text-left">{displayName}</span>
                <span className="text-sm text-muted-foreground tabular-nums">
                  {[gameName(game), counted(entries.length, "song")].filter(Boolean).join(" · ")}
                </span>
              </Button>
            </li>
          ))}
        </ul>
      )}
      {isNew ? (
        <form
          className="grid gap-3"
          onSubmit={(event) => {
            event.preventDefault();
            const form = new FormData(event.currentTarget);
            const game = form.get("game");
            choose({ name: textOf(form, "name").trim(), ...(typeof game === "string" && { game }) });
          }}
        >
          <Field
            label="Name of the new course"
            name="name"
            defaultValue={create.variables?.displayName}
            required
            autoComplete="off"
            error={problem}
          />
          <GameSelect games={games} />
          <Button type="submit" disabled={isPending} className="justify-self-end">
            {hasLevels ? "Make the course" : "Choose the levels"}
          </Button>
        </form>
      ) : (
        <Button
          variant="outline"
          className="justify-self-start"
          disabled={fitting.length === 0}
          onClick={() => setIsNew(true)}
        >
          <PlusIcon />
          New course
        </Button>
      )}
    </DialogContent>
  );
}

/** Only with the levels that a course can name. A song can have many edits, so none of them. */
function withNameable(line: Line): Line {
  return { ...line, levels: line.levels.filter(({ difficulty }) => difficulty !== Difficulty.EDIT) };
}
