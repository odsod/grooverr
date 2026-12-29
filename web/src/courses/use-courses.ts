import type { MessageInitShape } from "@bufbuild/protobuf";
import { createClient } from "@connectrpc/connect";
import { useTransport } from "@connectrpc/connect-query";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo } from "react";

import { allPages, LARGEST_PAGE } from "@/api/all-pages";
import { quote } from "@/api/filter";
import { ChartService } from "@/gen/api/grooverr/v1/chart_service_pb";
import type { Course, Course_EntrySchema, CourseSchema } from "@/gen/api/grooverr/v1/course_pb";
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
