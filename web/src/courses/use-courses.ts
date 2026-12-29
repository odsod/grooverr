import type { MessageInitShape } from "@bufbuild/protobuf";
import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { change } from "@/api/message";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import { type Course, type Course_Entry, type Course_EntrySchema, CourseSchema } from "@/gen/api/grooverr/v1/course_pb";
import { CourseService } from "@/gen/api/grooverr/v1/course_service_pb";
import type { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";

/** All that is about courses starts with this, so that a change asks for all of it again. */
const COURSES = ["courses"];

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
    queryKey: [...COURSES, "one", path],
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
    queryKey: [...COURSES, "charts", filter],
    enabled: songs.length > 0,
    queryFn: ({ signal }) =>
      allPages((pageToken) => client.listCharts({ filter, maxPageSize: LARGEST_PAGE, pageToken }, { signal })),
    // An edit changes the songs. Those that stay must not go away while it is read.
    placeholderData: keepPreviousData,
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

export function useChangeRules({ path, etag }: Course) {
  const client = useClient();
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ displayName, lives, endless }: CourseRules) =>
      client.updateCourse({
        path,
        course: { etag, displayName, endless, ...(lives > 0 && { lifeCount: lives }) },
        // With `life_count` here and not in the course, it goes back to the life bar.
        updateMask: { paths: ["display_name", "life_count", "endless"] },
      }),
    onSettled: () => queryClient.invalidateQueries({ queryKey: COURSES }),
  });
}

/** Writes all entries of a course, such as in a new order. It shows at once. If it fails, those of the server come back. */
export function useWriteEntries(path: string) {
  const client = useClient();
  const queryClient = useQueryClient();
  const key = [...COURSES, "one", path];
  return useMutation({
    mutationKey: key,
    // One after the other, because each needs the `etag` of the one before.
    scope: { id: "courses" },
    mutationFn: (entries: Course_Entry[]) => {
      const etag = queryClient.getQueryData<Course>(key)?.etag ?? "";
      return client.updateCourse({ path, course: { etag, entries } });
    },
    onMutate: async (entries) => {
      await queryClient.cancelQueries({ queryKey: key });
      queryClient.setQueryData<Course>(key, (old) => old && change(CourseSchema, old, { entries }));
    },
    // Only the `etag`, because a newer change can show already.
    onSuccess: ({ etag }) => queryClient.setQueryData<Course>(key, (old) => old && change(CourseSchema, old, { etag })),
    onSettled: async () => {
      if (queryClient.isMutating({ mutationKey: key }) > 1) return;
      await queryClient.invalidateQueries({ queryKey: COURSES });
    },
  });
}

/** One level of a song. */
export type Stage = { song: string; difficulty: Difficulty };

/** If a course has a level of a song. */
export function hasStage({ entries }: Course, { song, difficulty }: Stage): boolean {
  return entries.some(({ pick, difficulty: each }) => pick.value === song && each === difficulty);
}

/** Puts a level of a song at the end of a course, or takes it off. */
export function useChangeStage() {
  const client = useClient();
  const queryClient = useQueryClient();
  return useMutation({
    // One after the other, because each needs the `etag` of the one before.
    scope: { id: "courses" },
    mutationFn: async ({ path, stage, on }: { path: string; stage: Stage; on: boolean }) => {
      const { etag, entries } = await client.getCourse({ path });
      const others = entries.filter(
        ({ pick, difficulty }) => pick.value !== stage.song || difficulty !== stage.difficulty,
      );
      const added: MessageInitShape<typeof Course_EntrySchema> = {
        pick: { case: "song", value: stage.song },
        difficulty: stage.difficulty,
      };
      return client.updateCourse({ path, course: { etag, entries: on ? [...others, added] : others } });
    },
    onSettled: () => queryClient.invalidateQueries({ queryKey: COURSES }),
  });
}
