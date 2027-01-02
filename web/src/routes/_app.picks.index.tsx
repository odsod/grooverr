import { createFileRoute, Link } from "@tanstack/react-router";
import { HeartIcon, ListMusicIcon, PlusIcon, RouteIcon } from "lucide-react";
import { type ReactNode, useState } from "react";

import { counted } from "@/components/counted";
import { Fold, useClosed } from "@/components/fold";
import { ErrorNotice } from "@/components/notice";
import { ListBox, Loading, Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { NewCourse } from "@/courses/new-course";
import { useCourses } from "@/courses/use-courses";
import type { Course } from "@/gen/api/grooverr/v1/course_pb";
import type { Playlist } from "@/gen/api/grooverr/v1/playlist_pb";
import { NoPlayer } from "@/players/no-player";
import { PlayerMenu, useChosenPlayer } from "@/players/player-menu";
import { NewPlaylist } from "@/playlists/new-playlist";
import { useCanChangeCourse, useCanMake, useIsEditor } from "@/playlists/use-can-change";
import { useHeartCount, usePlaylists } from "@/playlists/use-playlists";
import { useGameName } from "@/settings/use-games";

export const Route = createFileRoute("/_app/picks/")({ component: Picks });

/** What a player chose: hearts and playlists, with the playlists and courses for everybody. */
function Picks() {
  const player = useChosenPlayer();
  const { data: playlists, error: playlistError, refetch } = usePlaylists(player);
  const courses = useCourses();
  const error = playlistError ?? courses.error;
  const hearts = useHeartCount(player);
  const canMake = useCanMake();
  const canMakeCourse = useCanChangeCourse()();
  const isEditor = useIsEditor();
  const navigate = Route.useNavigate();
  const [making, setMaking] = useState<"playlist" | "course">();
  const [first, ...others] = playlists ? [...playlists.own, ...playlists.shared] : [];
  const { closed, toggle } = useClosed("closed-picks");
  const fold = (name: string, lists: unknown[], what = "playlist") => ({
    name,
    note: counted(lists.length, what),
    isOpen: !closed.includes(name),
    onToggle: () => toggle(name),
  });
  return (
    <Page
      title="Picks"
      tools={
        <>
          <PlayerMenu />
          {(canMake(player) || canMakeCourse) && (
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button variant="outline" className="ml-auto">
                  <PlusIcon />
                  New
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuItem disabled={!canMake(player)} onSelect={() => setMaking("playlist")}>
                  Playlist
                </DropdownMenuItem>
                <DropdownMenuItem disabled={!canMakeCourse || !first} onSelect={() => setMaking("course")}>
                  Course {isEditor ? "from a playlist" : "(only an Editor can)"}
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          )}
        </>
      }
    >
      {error && (
        <ErrorNotice
          error={error}
          action={
            <Button variant="outline" onClick={() => void Promise.all([refetch(), courses.refetch()])}>
              Try again
            </Button>
          }
        />
      )}
      {making === "course" && first && (
        <Dialog open onOpenChange={() => setMaking(undefined)}>
          <NewCourse playlists={[first, ...others]} />
        </Dialog>
      )}
      {making === "playlist" && (
        <Dialog open onOpenChange={() => setMaking(undefined)}>
          <DialogContent title="New playlist">
            <NewPlaylist
              player={player}
              onMade={(path) =>
                void navigate({
                  to: "/picks/playlists/$playlist",
                  params: { playlist: path.slice("playlists/".length) },
                })
              }
            />
          </DialogContent>
        </Dialog>
      )}
      {!playlists && !error && <Loading />}
      {playlists && (
        <ListBox>
          {player === "" ? (
            <p className="border-b px-4 py-3 text-muted-foreground">
              <NoPlayer /> Then your hearts and playlists show here.
            </p>
          ) : (
            <>
              <Link to="/picks/hearts" className={ROW}>
                <HeartIcon className="size-5 fill-current text-heart" />
                <RowText name="Hearts" note={hearts !== undefined && counted(hearts, "chart")} />
              </Link>
              <Fold {...fold("Playlists", playlists.own)}>
                <Rows playlists={playlists.own} />
              </Fold>
            </>
          )}
          {playlists.shared.length > 0 && (
            <Fold {...fold("Playlists for everybody", playlists.shared)}>
              <Rows playlists={playlists.shared} />
            </Fold>
          )}
          {courses.data && courses.data.length > 0 && (
            <Fold {...fold("Courses", courses.data, "course")}>
              <CourseRows courses={courses.data} />
            </Fold>
          )}
        </ListBox>
      )}
    </Page>
  );
}

const ROW =
  "flex h-12 items-center gap-3 border-b px-4 outline-none hover:bg-muted focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring";

function RowText({ name, note }: { name: string; note: ReactNode }) {
  return (
    <>
      <span className="min-w-0 flex-1 truncate font-medium">{name}</span>
      <span className="text-muted-foreground tabular-nums">{note}</span>
    </>
  );
}

function Rows({ playlists }: { playlists: Playlist[] }) {
  const gameName = useGameName();
  if (playlists.length === 0) return <li className="border-b px-4 py-3 text-muted-foreground">No playlists yet.</li>;
  return playlists.map(({ path, displayName, songCount, game }) => (
    <li key={path}>
      <Link to="/picks/playlists/$playlist" params={{ playlist: path.slice("playlists/".length) }} className={ROW}>
        <ListMusicIcon className="size-5 text-muted-foreground" />
        <RowText name={displayName} note={[gameName(game), counted(songCount, "song")].filter(Boolean).join(" · ")} />
      </Link>
    </li>
  ));
}

function CourseRows({ courses }: { courses: Course[] }) {
  const gameName = useGameName();
  return courses.map(({ path, displayName, entries, lengthSeconds, game }) => (
    <li key={path}>
      <Link to="/picks/courses/$course" params={{ course: path.slice("courses/".length) }} className={ROW}>
        <RouteIcon className="size-5 text-muted-foreground" />
        <RowText
          name={displayName}
          note={[
            gameName(game),
            counted(entries.length, "song"),
            lengthSeconds > 0 && `${Math.round(lengthSeconds / 60)} min`,
          ]
            .filter(Boolean)
            .join(" · ")}
        />
      </Link>
    </li>
  ));
}
