import type { MessageInitShape } from "@bufbuild/protobuf";
import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { type QueryClient, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { change } from "@/api/message";
import { showAtOnce } from "@/api/show-at-once";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import { type Course, type Course_Entry, type Course_EntrySchema, CourseSchema } from "@/gen/api/grooverr/v1/course_pb";
import { CourseService } from "@/gen/api/grooverr/v1/course_service_pb";
import type { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";

/** All that is about courses starts with this, so that a change asks for all of it again. */
const COURSES = ["courses"];

/** One change after the other, because each needs the `etag` of the one before. */
const IN_ORDER = { mutationKey: COURSES, scope: { id: "courses" } };

const keyOf = (path: string) => [...COURSES, "one", path];

/** When the change is sent, and not before: the one before it gives a new one. */
function etagOf(queryClient: QueryClient, path: string): string {
  return queryClient.getQueryData<Course>(keyOf(path))?.etag ?? "";
}

/** Keeps the entries that show, because a newer change of them can be on its way. */
function keepAnswer(queryClient: QueryClient, answer: Course) {
  queryClient.setQueryData<Course>(
    keyOf(answer.path),
    (old) => old && change(CourseSchema, answer, { entries: old.entries }),
  );
}

/** Reads all again after the last change. Nothing waits for it, or a slow read would hold back the next change. */
function readAgain(queryClient: QueryClient) {
  if (queryClient.isMutating({ mutationKey: COURSES }) === 1) void queryClient.invalidateQueries({ queryKey: COURSES });
}

function useClient() {
  const transport = useTransport();
  return useMemo(() => createClient(CourseService, transport), [transport]);
}

/** All courses. They belong to everybody. */
export function useCourses() {
  const client = useClient();
  return useQuery({
    queryKey: [...COURSES, "all"],
    queryFn: ({ signal }) =>
      allPages((pageToken) => client.listCourses({ maxPageSize: LARGEST_PAGE, pageToken }, { signal })),
  });
}

export function useCourse(path: string) {
  const client = useClient();
  return useQuery({
    queryKey: keyOf(path),
    queryFn: ({ signal }) => client.getCourse({ path }, { signal }),
  });
}

/** The charts of the songs of a course, in one style. */
export function useCourseCharts(course: Course | undefined, stepsType: StepsType) {
  const transport = useTransport();
  const client = useMemo(() => createClient(ChartService, transport), [transport]);
  const songs = [...new Set(course?.entries.flatMap(({ pick }) => (pick.case === "song" ? [quote(pick.value)] : [])))];
  const filter = `steps_type == ${quote(StepsType[stepsType])} && steps.exists(s, s.song in [${songs.join(", ")}])`;
  return useQuery({
    queryKey: [...COURSES, "charts", stepsType, filter],
    enabled: songs.length > 0,
    queryFn: ({ signal }) =>
      allPages((pageToken) => client.listCharts({ filter, maxPageSize: LARGEST_PAGE, pageToken }, { signal })),
    // An edit changes the songs. Those that stay must not go away while it is read. The levels of the other style must.
    placeholderData: (old, query) => (query?.queryKey.includes(stepsType) ? old : undefined),
  });
}

export function useCreateCourse() {
  const client = useClient();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (course: MessageInitShape<typeof CourseSchema>) => client.createCourse({ course }),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: COURSES }),
  });
}

export function useDeleteCourse() {
  const client = useClient();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (request: { path: string }) => client.deleteCourse(request),
    // Not the course that is gone, which nobody can read any more.
    onSuccess: () => queryClient.invalidateQueries({ queryKey: COURSES, refetchType: "none" }),
  });
}

/** What concerns the whole course. */
export type CourseRules = {
  displayName: string;
  /** 0 for the life bar. */
  lives: number;
  endless: boolean;
};

export function useChangeRules(path: string) {
  const client = useClient();
  const queryClient = useQueryClient();
  return useMutation({
    ...IN_ORDER,
    mutationFn: ({ displayName, lives, endless }: CourseRules) =>
      client.updateCourse({
        path,
        course: { etag: etagOf(queryClient, path), displayName, endless, ...(lives > 0 && { lifeCount: lives }) },
        // With `life_count` here and not in the course, it goes back to the life bar.
        updateMask: { paths: ["display_name", "life_count", "endless"] },
      }),
    onSuccess: (answer) => keepAnswer(queryClient, answer),
    onSettled: () => readAgain(queryClient),
  });
}

/** Writes all entries of a course, such as in a new order. It shows at once. If it fails, those of the server come back. */
export function useWriteEntries(path: string) {
  const client = useClient();
  const queryClient = useQueryClient();
  const key = keyOf(path);
  return useMutation({
    ...IN_ORDER,
    mutationFn: (entries: Course_Entry[]) =>
      client.updateCourse({ path, course: { etag: etagOf(queryClient, path), entries } }),
    onMutate: (entries) => showAtOnce<Course>(queryClient, key, (old) => old && change(CourseSchema, old, { entries })),
    onSuccess: (answer) => keepAnswer(queryClient, answer),
    onSettled: () => readAgain(queryClient),
  });
}

/** One level of a song. */
export type Stage = { song: string; difficulty: Difficulty };

/** The entry of a course that plays it. */
export function entryOf({ song, difficulty }: Stage): MessageInitShape<typeof Course_EntrySchema> {
  return { pick: { case: "song", value: song }, difficulty };
}

/** If a course has a level of a song. */
export function hasStage({ entries }: Course, { song, difficulty }: Stage): boolean {
  return entries.some(({ pick, difficulty: each }) => pick.value === song && each === difficulty);
}

/** Puts levels of songs at the end of a course. Those that are in it already stay where they are. */
export function useAddStages() {
  const client = useClient();
  const queryClient = useQueryClient();
  return useMutation({
    ...IN_ORDER,
    mutationFn: async ({ path, stages }: { path: string; stages: Stage[] }) => {
      const course = await client.getCourse({ path });
      const added = stages.filter((stage) => !hasStage(course, stage)).map(entryOf);
      return client.updateCourse({ path, course: { etag: course.etag, entries: [...course.entries, ...added] } });
    },
    onSuccess: (answer) => keepAnswer(queryClient, answer),
    onSettled: () => readAgain(queryClient),
  });
}

/** Puts a level of a song at the end of a course, or takes it off. */
export function useChangeStage() {
  const client = useClient();
  const queryClient = useQueryClient();
  return useMutation({
    ...IN_ORDER,
    mutationFn: async ({ path, stage, on }: { path: string; stage: Stage; on: boolean }) => {
      const { etag, entries } = await client.getCourse({ path });
      const others = entries.filter(
        ({ pick, difficulty }) => pick.value !== stage.song || difficulty !== stage.difficulty,
      );
      return client.updateCourse({ path, course: { etag, entries: on ? [...others, entryOf(stage)] : others } });
    },
    onSuccess: (answer) => keepAnswer(queryClient, answer),
    onSettled: () => readAgain(queryClient),
  });
}
