import { useSuspenseQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";

import { meQuery } from "@/api/client";
import { CopyText } from "@/components/copy-text";
import { counted } from "@/components/counted";
import { Notice } from "@/components/notice";
import { Library_State } from "@/gen/api/grooverr/v1/library_pb";
import { useIsEditor } from "@/playlists/use-can-change";
import { useLibraryState } from "@/settings/use-library-state";

/** In place of a library without packs: where it looks, and a prompt with which an agent gets the first ones. */
export function FirstLibrary() {
  const { data: me } = useSuspenseQuery(meQuery);
  const { data: library } = useLibraryState();
  const problems = library?.problems ?? [];
  // An Editor can download. While Grooverr reads the folder, or cannot, or it is the wrong one, there are perhaps packs.
  const canStart = useIsEditor() && library?.state === Library_State.ACTIVE && problems.length === 0;
  if (library?.state === Library_State.CREATING)
    return (
      <Notice title="Grooverr reads the library">
        The first packs show here soon.
        {library.pendingSongCount > 0 && ` ${counted(library.pendingSongCount, "song")} still to read.`}
      </Notice>
    );
  return (
    <Notice
      title="No packs"
      action={
        canStart && (
          <div className="w-full max-w-2xl">
            <CopyText name="Prompt for a coding agent" rows={6} text={prompt(me.path)} />
          </div>
        )
      }
    >
      <p>
        The library has no packs yet.{" "}
        <Link to="/settings/library" className="underline">
          See where it looks.
        </Link>
      </p>
      {problems.map(({ message }) => (
        <p key={message} role="alert" className="pt-2 wrap-anywhere text-destructive">
          {message}
        </p>
      ))}
      {canStart && (
        <p className="pt-2">
          Find some in{" "}
          <Link to="/discover" className="underline">
            Discover
          </Link>
          , or give this prompt to your coding agent. It asks what you like, and gets the packs that you agree to.
        </p>
      )}
    </Notice>
  );
}

function prompt(user: string): string {
  const { origin } = window.location;
  return [
    `Help me start my simfile library with Grooverr at ${origin}. Read ${origin}/docs/guides/start-a-library first.`,
    `My user is ${user.slice("users/".length)}.`,
    "Ask me what I like to play, at which levels, and how much space I have.",
    "Then show me some packs with their sizes, and get only those that I agree to.",
  ].join(" ");
}
