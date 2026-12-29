import { useNavigate } from "@tanstack/react-router";
import { EllipsisIcon } from "lucide-react";
import { useState } from "react";

import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Select } from "@/components/select";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useChangeRules, useDeleteCourse } from "@/courses/use-courses";
import type { Course } from "@/gen/api/grooverr/v1/course_pb";
import { nameProblem } from "@/playlists/name-problem";

const LIVES = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

/** What concerns the whole course: its name, its lives, and to delete it. */
export function CourseMenu({ course }: { course: Course }) {
  const [dialog, setDialog] = useState<"rules" | "delete">();
  const close = () => setDialog(undefined);
  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button variant="outline" size="icon" aria-label="More">
            <EllipsisIcon />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          <DropdownMenuItem onSelect={() => setDialog("rules")}>Name and lives</DropdownMenuItem>
          <DropdownMenuItem onSelect={() => setDialog("delete")}>Delete</DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <Dialog open={dialog !== undefined} onOpenChange={close}>
        {dialog === "rules" && <Rules course={course} onDone={close} />}
        {dialog === "delete" && <Delete course={course} />}
      </Dialog>
    </>
  );
}

function Rules({ course, onDone }: { course: Course; onDone: () => void }) {
  const { path, displayName, lifeCount, endless } = course;
  const save = useChangeRules(path);
  const problem = nameProblem(save.error, "course");
  return (
    <DialogContent title="Name and lives">
      <form
        className="grid gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          const form = new FormData(event.currentTarget);
          save.mutate(
            {
              displayName: textOf(form, "name").trim(),
              lives: Number(textOf(form, "lives")),
              endless: form.has("endless"),
            },
            { onSuccess: onDone },
          );
        }}
      >
        <Field label="Name" name="name" defaultValue={displayName} required autoComplete="off" error={problem} />
        <label className="grid gap-1.5">
          The course ends
          <Select name="lives" defaultValue={lifeCount}>
            <option value={0}>when the life bar is empty</option>
            {[...new Set([...LIVES, ...(lifeCount > 0 ? [lifeCount] : [])])].map((lives) => (
              <option key={lives} value={lives}>
                {lives === 1 ? "when 1 life is gone" : `when ${lives} lives are gone`}
              </option>
            ))}
          </Select>
        </label>
        <label className="flex items-center gap-2">
          <input type="checkbox" name="endless" defaultChecked={endless} className="size-4 accent-primary" />
          Start again after the last song
        </label>
        {save.error && problem === undefined && <ErrorNotice error={save.error} />}
        <Button type="submit" disabled={save.isPending} className="justify-self-end">
          Save
        </Button>
      </form>
    </DialogContent>
  );
}

/** A deleted course cannot come back, so this asks first (ADR-0033). */
function Delete({ course: { path, displayName } }: { course: Course }) {
  const navigate = useNavigate();
  const remove = useDeleteCourse();
  return (
    <DialogContent title={`Delete ${displayName}?`}>
      <p>The course goes away for everybody, also in the game, and cannot come back. The songs and scores stay.</p>
      {remove.error && <ErrorNotice error={remove.error} />}
      <Button
        className="justify-self-end"
        disabled={remove.isPending}
        onClick={() => remove.mutate({ path }, { onSuccess: () => void navigate({ to: "/picks" }) })}
      >
        Delete the course
      </Button>
    </DialogContent>
  );
}
