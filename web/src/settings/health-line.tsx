import { useSuspenseQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";

import { meQuery } from "@/api/client";
import { Button } from "@/components/ui/button";
import type { HealthIssue } from "@/gen/api/grooverr/v1/health_issue_pb";
import { Problem_Reason } from "@/gen/api/grooverr/v1/problem_pb";
import { useLinks } from "@/players/use-site-profiles";

type Words = { title: string; help: string };

const WORDS: Record<Problem_Reason, Words> = {
  [Problem_Reason.REASON_UNSPECIFIED]: { title: "Something is wrong", help: "" },
  [Problem_Reason.INVALID_FILE]: {
    title: "A file cannot be read",
    help: "Correct the file, or get a new copy of it.",
  },
  [Problem_Reason.STORAGE_FAILED]: {
    title: "A folder does not work",
    help: "Check that its disk is there and has room, and that Grooverr can read and write the folder.",
  },
  [Problem_Reason.SITE_DOWN]: { title: "A site does not answer", help: "Grooverr asks again by itself. You can wait." },
  [Problem_Reason.SITE_BLOCKED]: {
    title: "A site blocks programs",
    help: "Grooverr asks it again by itself in about a day.",
  },
  [Problem_Reason.SITE_CHANGED]: {
    title: "A site has changed",
    help: "Use another site until there is a new version of Grooverr.",
  },
  [Problem_Reason.ARCHIVE_REFUSED]: {
    title: "A download is no good",
    help: "Clear the download, and get the songs from another site.",
  },
  [Problem_Reason.PLAYER_MISSING]: {
    title: "A player is gone",
    help: "Bring the profile back in the game, or choose another player for this person.",
  },
  [Problem_Reason.UNEXPECTED]: { title: "A fault in Grooverr", help: "The log of the server says more." },
  [Problem_Reason.NOT_IN_ARCHIVE]: {
    title: "A song is not in its pack",
    help: "Clear the download, and get the whole pack.",
  },
  [Problem_Reason.SONGS_IGNORED]: {
    title: "The game leaves out songs",
    help: "All other songs of the pack work. If you want these too, move them into a pack of their own.",
  },
  [Problem_Reason.LINK_UNSUPPORTED]: {
    title: "A link does not give a file",
    help: "Open the link in a browser, get the file, and upload it.",
  },
  [Problem_Reason.CONFLICT_COPY]: {
    title: "A file was changed in two places",
    help: "Set again what is missing, and then delete the copy.",
  },
  [Problem_Reason.WRONG_DIRECTORY]: {
    title: "A folder is the wrong one",
    help: "Choose the right one in the settings of the library.",
  },
  [Problem_Reason.STORAGE_LOW]: {
    title: "The disk is almost full",
    help: "Delete packs that nobody plays, or make room in another way. Else downloads fail soon.",
  },
  [Problem_Reason.STORAGE_NOT_KEPT]: {
    title: "Files are lost with the next upgrade",
    help: "Connect a folder of the computer to this place in the container.",
  },
  [Problem_Reason.NOT_WRITABLE]: {
    title: "Grooverr may not write in a folder",
    help: "Start Grooverr as the user who owns it, or mount it as read-only if nothing in it must change.",
  },
  [Problem_Reason.SITE_PROFILE_MISSING]: {
    title: "A player is not on the site any more",
    help: "Link the new one, or take this one away.",
  },
};

/** One thing that is wrong, what to do, and the way there. */
export function HealthLine({ issue: { resource, problem } }: { issue: HealthIssue }) {
  const reason = problem?.reason ?? Problem_Reason.REASON_UNSPECIFIED;
  const { title, help } = WORDS[reason];
  // The message is long, and the name of the pack is enough to know what it is about.
  const folder = reason === Problem_Reason.SONGS_IGNORED ? problem?.directory.split("/").at(-1) : undefined;
  return (
    <li className="flex items-start gap-3 p-3">
      <div className="min-w-0 flex-1">
        <h3 className="font-medium">{folder === undefined ? title : `${title} of ${folder}`}</h3>
        {folder === undefined && <p className="wrap-anywhere text-muted-foreground">{problem?.message}</p>}
        <p>{help}</p>
        {folder !== undefined && (
          <details className="text-muted-foreground">
            <summary className="w-fit cursor-pointer outline-none focus-visible:ring-2 focus-visible:ring-ring">
              Which ones
            </summary>
            <p className="wrap-anywhere">{problem?.message}</p>
          </details>
        )}
      </div>
      <PlaceOf resource={resource} reason={reason} />
    </li>
  );
}

/** Your own player on a site is on the account page, and that of another person is at their name. */
function PlaceOfPlayer({ siteProfile }: { siteProfile: string }) {
  const { data: me } = useSuspenseQuery(meQuery);
  const { data: player } = useLinks(me.player);
  const isMine = player?.siteProfiles.includes(siteProfile) ?? false;
  return (
    <Button asChild variant="outline" className="shrink-0">
      {isMine ? <Link to="/settings/account">Account</Link> : <Link to="/settings/people">People</Link>}
    </Button>
  );
}

function PlaceOf({ resource, reason }: { resource: string; reason: Problem_Reason }) {
  const [kind] = resource.split("/");
  if (kind === "sites" && resource.includes("/profiles/")) return <PlaceOfPlayer siteProfile={resource} />;
  const link =
    reason === Problem_Reason.STORAGE_LOW ? (
      <Link to="/library" search={{ show: "packs", sort: "-size_bytes" }}>
        Largest packs
      </Link>
    ) : kind === "packs" ? (
      <Link to="/library" search={{ pack: resource }}>
        Pack
      </Link>
    ) : kind === "sites" ? (
      <Link to="/settings/sites">Sites</Link>
    ) : kind === "users" ? (
      <Link to="/settings/people">People</Link>
    ) : kind === "song-folders" || kind === "games" ? (
      <Link to="/settings/library">Folder</Link>
    ) : undefined;
  return (
    link && (
      <Button asChild variant="outline" className="shrink-0">
        {link}
      </Button>
    )
  );
}
