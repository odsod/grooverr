import { createFileRoute, Link, useNavigate } from "@tanstack/react-router";
import { Trash2Icon } from "lucide-react";
import { useState } from "react";

import { OpenChart } from "@/charts/open-chart";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading, Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { StageBars, StageRow } from "@/courses/stage-row";
import { sumUp, toRows } from "@/courses/stages";
import { useCourse, useCourseCharts, useDeleteCourse } from "@/courses/use-courses";
import type { Course } from "@/gen/api/grooverr/v1/course_pb";
import { useCanChange } from "@/playlists/use-can-change";
import { readOpenSearch } from "@/songs/open-search";
import { PlayStyleSwitch, usePlayStyle } from "@/songs/play-style";

export const Route = createFileRoute("/_app/picks/courses/$course")({
  validateSearch: readOpenSearch,
  component: CoursePage,
});

/** The songs of a course in the order of play, and the rules that pick one in the game. */
function CoursePage() {
  const path = `courses/${Route.useParams().course}`;
  const { chart } = Route.useSearch();
  const navigate = Route.useNavigate();
  const open = (next: string | undefined) => void navigate({ search: { chart: next }, replace: true });
  const { stepsType } = usePlayStyle();
  const course = useCourse(path);
  const charts = useCourseCharts(course.data, stepsType);
  const canChange = useCanChange()("");
  const rows = toRows(course.data?.entries ?? [], charts.data ?? []);
  const error = course.error ?? charts.error;
  const isReady = course.data && !charts.isLoading;
  return (
    <Page
      from={<Link to="/picks">Picks</Link>}
      title={course.data?.displayName ?? "Course"}
      note={course.data && isReady && sumUp(course.data, rows)}
      tools={
        <>
          <PlayStyleSwitch />
          {course.data && canChange && <DeleteCourse course={course.data} />}
        </>
      }
      details={chart && <OpenChart path={chart} onOpen={open} />}
    >
      {error && <ErrorNotice error={error} />}
      {!isReady && !error && <Loading />}
      {course.data?.description && <p className="text-muted-foreground">{course.data.description}</p>}
      {isReady && rows.length === 0 && (
        <Notice title="No songs yet">Open a song in the library, and press the plus beside its heart.</Notice>
      )}
      {isReady && rows.length > 0 && (
        <>
          <StageBars rows={rows} />
          <ListBox>
            <ol aria-label="Songs">
              {rows.map((row, index) => (
                // The same song can come twice, so the place is what tells them apart.
                <StageRow key={index} number={index + 1} row={row} open={chart} onOpen={open} />
              ))}
            </ol>
          </ListBox>
        </>
      )}
    </Page>
  );
}

/** A deleted course cannot come back, so this asks first (ADR-0033). */
function DeleteCourse({ course: { path, displayName } }: { course: Course }) {
  const [isAsking, setIsAsking] = useState(false);
  const navigate = useNavigate();
  const remove = useDeleteCourse();
  return (
    <>
      <Button
        variant="outline"
        size="icon"
        aria-label="Delete the course"
        title="Delete the course"
        className="ml-auto"
        onClick={() => setIsAsking(true)}
      >
        <Trash2Icon />
      </Button>
      <Dialog open={isAsking} onOpenChange={setIsAsking}>
        <DialogContent title={`Delete ${displayName}?`}>
          <p>The course goes away for everybody, also in the game, and cannot come back. The songs and scores stay.</p>
          {remove.error && <ErrorNotice error={remove.error} />}
          <Button
            className="justify-self-end"
            disabled={remove.isPending}
            onClick={() => remove.mutate({ path }, { onSuccess: () => void navigate({ to: "/picks" }) })}
          >
            Delete
          </Button>
        </DialogContent>
      </Dialog>
    </>
  );
}
