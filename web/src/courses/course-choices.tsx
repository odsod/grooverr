import { CheckIcon, PlusIcon } from "lucide-react";

import { counted } from "@/components/counted";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { stageAt } from "@/courses/plan";
import { hasStage, useChangeStage, useCourses } from "@/courses/use-courses";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { useCanChangeCourse, useIsEditor } from "@/playlists/use-can-change";
import { useGameName } from "@/settings/use-games";
import { stepsIn } from "@/songs/songs";

/** Shows which courses have the open level of a song. A press adds it at the end, or takes it off. */
export function CourseChoices({ song, chart }: { song: Song; chart: Chart }) {
  const courses = useCourses();
  const change = useChangeStage();
  const isEditor = useIsEditor();
  const canChange = useCanChangeCourse();
  const gameName = useGameName();
  const level = stepsIn(song, chart)?.level;
  const stage = level === undefined ? undefined : stageAt({ song, charts: [chart] }, level);
  const error = change.error ?? courses.error;
  // A course cannot name an edit.
  if (!stage || !courses.data || courses.data.length === 0) return error && <ErrorNotice error={error} />;
  return (
    <section aria-label="Courses">
      <h3 className="font-display text-muted-foreground">
        Courses, with level {level}
        {!isEditor && " (only an Editor can change them)"}
      </h3>
      {error && <ErrorNotice error={error} />}
      <ul>
        {courses.data.map((course) => {
          const isOn = hasStage(course, stage);
          return (
            <li key={course.path}>
              <Button
                variant="ghost"
                aria-pressed={isOn}
                // The last song cannot go, because a course needs one.
                disabled={!canChange(course) || change.isPending || (isOn && course.entries.length === 1)}
                className="w-full justify-start px-2"
                onClick={() => change.mutate({ path: course.path, stage, on: !isOn })}
              >
                {isOn ? <CheckIcon className="text-primary" /> : <PlusIcon className="text-muted-foreground" />}
                <span className="min-w-0 flex-1 truncate text-left">{course.displayName}</span>
                <span className="text-sm text-muted-foreground tabular-nums">
                  {[gameName(course.game), counted(course.entries.length, "song")].filter(Boolean).join(" · ")}
                </span>
              </Button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
