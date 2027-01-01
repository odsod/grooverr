import { createFileRoute, Link } from "@tanstack/react-router";
import { PencilIcon, ShuffleIcon } from "lucide-react";
import { useState } from "react";

import { OpenChart } from "@/charts/open-chart";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading, Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { UndoBar } from "@/components/undo-bar";
import { CourseMenu } from "@/courses/course-menu";
import { EntryEditor } from "@/courses/entry-editor";
import { NewSurprise } from "@/courses/new-surprise";
import { StageBars, StageTable } from "@/courses/stage-table";
import { sumUp, toRows } from "@/courses/stages";
import { useCourse, useCourseCharts, useWriteEntries } from "@/courses/use-courses";
import type { Course_Entry } from "@/gen/api/grooverr/v1/course_pb";
import { useIsEditor } from "@/playlists/use-can-change";
import { type Opened, readOpenSearch } from "@/songs/open-search";
import { PlayStyleSwitch, usePlayStyle } from "@/songs/play-style";

export const Route = createFileRoute("/_app/picks/courses/$course")({
  validateSearch: readOpenSearch,
  component: CoursePage,
});

function CoursePage() {
  const path = `courses/${Route.useParams().course}`;
  // Another course starts without the undo of this one.
  return <CourseOf key={path} path={path} />;
}

/** The songs of a course in the order of play, and the rules that pick one in the game. */
function CourseOf({ path }: { path: string }) {
  const opened = Route.useSearch();
  const navigate = Route.useNavigate();
  const open = (next: Opened) => void navigate({ search: next, replace: true });
  const { stepsType } = usePlayStyle();
  const course = useCourse(path);
  const charts = useCourseCharts(course.data, stepsType);
  const canChange = useIsEditor();
  const entries = course.data?.entries ?? [];
  const rows = toRows(entries, charts.data ?? []);
  const write = useWriteEntries(path);
  const [isEditing, setIsEditing] = useState(false);
  const [isAdding, setIsAdding] = useState(false);
  const [undo, setUndo] = useState<{ what: string; before: Course_Entry[] }>();
  const changeEntries = (next: Course_Entry[], what: string) => {
    setUndo({ what, before: entries });
    write.mutate(next);
  };
  // Only while the course is as the last change left it. Else it would also take back what somebody else did.
  const canUndo = write.isPending || (write.isSuccess && write.data.etag === course.data?.etag);
  const error = write.error ?? course.error ?? charts.error;
  const isReady = course.data && !charts.isLoading && !charts.isLoadingError;
  return (
    <Page
      from={<Link to="/picks">Picks</Link>}
      title={course.data?.displayName ?? "Course"}
      note={course.data && isReady && sumUp(course.data, rows)}
      tools={
        <>
          <PlayStyleSwitch />
          {course.data && canChange && (
            <div className="ml-auto flex gap-2">
              {isEditing && (
                <Button variant="outline" onClick={() => setIsAdding(true)}>
                  <ShuffleIcon />
                  Add a surprise
                </Button>
              )}
              <Button variant={isEditing ? "default" : "outline"} onClick={() => setIsEditing(!isEditing)}>
                {!isEditing && <PencilIcon />}
                {isEditing ? "Done" : "Edit"}
              </Button>
              <CourseMenu course={course.data} />
            </div>
          )}
        </>
      }
      details={opened.chart && <OpenChart path={opened.chart} song={opened.song} onOpen={open} />}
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
            {isEditing ? (
              <EntryEditor entries={entries} rows={rows} charts={charts.data ?? []} onChange={changeEntries} />
            ) : (
              <StageTable stages={rows} open={opened.chart} onOpen={open} />
            )}
          </ListBox>
        </>
      )}
      {undo && canUndo && (
        <UndoBar
          what={undo.what}
          onUndo={() => {
            write.mutate(undo.before);
            setUndo(undefined);
          }}
        />
      )}
      <Dialog open={isAdding} onOpenChange={setIsAdding}>
        <NewSurprise
          onAdd={(entry) => {
            setIsAdding(false);
            changeEntries([...entries, entry], "Added a surprise at the end");
          }}
        />
      </Dialog>
    </Page>
  );
}
