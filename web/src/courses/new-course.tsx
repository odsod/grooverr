import { useNavigate } from "@tanstack/react-router";
import { useMemo, useState } from "react";

import { counted } from "@/components/counted";
import { Field, textOf } from "@/components/field";
import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { DialogContent } from "@/components/ui/dialog";
import { planCourse, shuffled } from "@/courses/plan";
import { useCreateCourse } from "@/courses/use-courses";
import type { Playlist } from "@/gen/api/grooverr/v1/playlist_pb";
import { nameProblem } from "@/playlists/name-problem";
import { usePlaylist, usePlaylistSongs } from "@/playlists/use-playlists";
import { PlayStyleSwitch } from "@/songs/play-style";

type NewCourseProps = {
  /** Those to start from. At least one. */
  playlists: [Playlist, ...Playlist[]];
};

/** Makes a course from the songs of a playlist, around one level. */
export function NewCourse({ playlists }: NewCourseProps) {
  const [path, setPath] = useState(playlists[0].path);
  const [level, setLevel] = useState(8);
  const [count, setCount] = useState(8);
  const [isGentle, setIsGentle] = useState(true);
  const navigate = useNavigate();
  const create = useCreateCourse();
  const playlist = usePlaylist(path);
  const songs = usePlaylistSongs(path);
  // The songs have the copies too, so only those with a line. The order stays while a person changes the numbers.
  const mixed = useMemo(() => {
    const lines = new Set(playlist.data?.sections.flatMap(({ entries }) => entries.map(({ line }) => line.value)));
    return shuffled(songs.data?.filter(({ song }) => lines.has(song.path)) ?? []);
  }, [playlist.data, songs.data]);
  const stages = planCourse(mixed, { level, count, isGentle });
  const isReading = !playlist.data || !songs.data;
  const error = playlist.error ?? songs.error;
  const problem = nameProblem(create.error, "course");
  return (
    <DialogContent title="New course">
      <form
        className="grid gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          const displayName = textOf(new FormData(event.currentTarget), "name").trim();
          const entries = stages.map(({ song, difficulty }) => ({
            pick: { case: "song" as const, value: song },
            difficulty,
          }));
          create.mutate(
            { displayName, entries },
            {
              onSuccess: (course) =>
                void navigate({
                  to: "/picks/courses/$course",
                  params: { course: course.path.slice("courses/".length) },
                }),
            },
          );
        }}
      >
        <p className="text-muted-foreground">
          Songs in a row, with only a few seconds between them. The life bar goes on from song to song, and the course
          ends when it is empty. Everybody sees it, also in the game.
        </p>
        <Field label="Name of the new course" name="name" required autoComplete="off" error={problem} />
        <label className="grid gap-1.5">
          Songs from
          <select
            value={path}
            onChange={({ target }) => setPath(target.value)}
            className="h-9 w-full min-w-0 rounded-md border border-input bg-card px-2 outline-none focus-visible:ring-2 focus-visible:ring-ring"
          >
            {playlists.map((each) => (
              <option key={each.path} value={each.path}>
                {each.displayName}
              </option>
            ))}
          </select>
        </label>
        <div className="grid grid-cols-2 gap-4">
          <Field
            label="Level"
            name="level"
            type="number"
            min={1}
            value={level}
            onChange={({ target }) => setLevel(target.valueAsNumber || 1)}
          />
          <Field
            label="Number of songs"
            name="count"
            type="number"
            min={1}
            max={100}
            value={count}
            onChange={({ target }) => setCount(target.valueAsNumber || 1)}
          />
        </div>
        <PlayStyleSwitch />
        <label className="flex items-center gap-2">
          <input
            type="checkbox"
            checked={isGentle}
            onChange={({ target }) => setIsGentle(target.checked)}
            className="size-4 accent-primary"
          />
          Easier songs first and last
        </label>
        <output>
          {isReading && !error && "Looking for the songs…"}
          {!isReading &&
            (stages.length === 0
              ? "The playlist has no songs with this level."
              : `${counted(stages.length, "song")}, at random.${stages.length < count ? " The playlist has no more that fit." : ""}`)}
        </output>
        {error && <ErrorNotice error={error} />}
        {create.error && problem === undefined && <ErrorNotice error={create.error} />}
        <Button type="submit" disabled={create.isPending || stages.length === 0} className="justify-self-end">
          Make the course
        </Button>
      </form>
    </DialogContent>
  );
}
