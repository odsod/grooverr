import { type Activity, type Activity_Change, Activity_Change_Type as Type } from "@/gen/api/grooverr/v1/activity_pb";

/** What a resource is called, by the form of its path. The first that fits counts. */
const KINDS: [RegExp, string][] = [
  [/^packs\/[^/]+$/, "the pack"],
  [/^packs\//, "the song"],
  [/^series\//, "the place of the series"],
  [/^playlists\/|\/playlists\//, "the playlist"],
  [/^courses\//, "the course"],
  [/\/favorites\//, "the heart on"],
  [/^players\//, "the player"],
  [/\/access$/, "the role or the player of"],
  [/\/api-keys\//, "the key"],
  [/\/sessions\//, "the login on"],
  [/^users\//, "the person"],
  [/^sites\/[^/]+\/profiles\//, "the player on a site"],
  [/^sites\//, "the site"],
  [/^downloads\//, "the download of"],
  [/^song-folders\//, "the song folder"],
  [/^games\/[^/]+$/, "the game"],
  [/^games\//, "the profile of"],
  [/^library$/, "the library"],
];

const VERBS: Record<Type, string> = {
  [Type.TYPE_UNSPECIFIED]: "changed",
  [Type.CREATE]: "added",
  [Type.UPDATE]: "changed",
  [Type.DELETE]: "deleted",
};

function depth({ resource }: Activity_Change): number {
  return resource.split("/").length;
}

/** What a call did, such as `deleted the pack` with the name `Neon Nights`, and how much more it changed. */
export function wordsOf({ changes, changeCount }: Pick<Activity, "changes" | "changeCount">) {
  // A pack comes with each of its songs, and is what the person pressed on.
  const [main] = changes.toSorted((a, b) => depth(a) - depth(b));
  if (!main) return { what: "changed", name: "something", others: 0 };
  // The only change of a library that deletes files.
  if (main.fields.includes("deletable_video_count"))
    return { what: "deleted the videos of", name: "the library", others: 0 };
  const kind = KINDS.find(([form]) => form.test(main.resource))?.[1] ?? "";
  // It is not there yet when somebody asks for it.
  const isStart = main.type === Type.CREATE && main.resource.startsWith("downloads/");
  // No file is deleted.
  const isTakenOut = main.type === Type.DELETE && /^(song-folders|games)\//.test(main.resource);
  const verb = isStart ? "started" : isTakenOut ? "took out" : VERBS[main.type];
  return { what: `${verb} ${kind}`.trim(), name: main.displayName, others: changeCount - 1 };
}

/** The name of a key, such as `laptop-agent`, from its path. Empty for a call from a browser. */
export function keyName(apiKey: string): string {
  return (apiKey.split("/").at(-1) ?? "").replace(/-[0-9a-f]{6}$/, "");
}
