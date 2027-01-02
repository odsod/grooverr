import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { Activity_Change_Type as Type, ActivitySchema } from "@/gen/api/grooverr/v1/activity_pb";
import { keyName, wordsOf } from "@/settings/activity-words";

const did = (type: Type, ...resources: string[]) =>
  wordsOf(
    create(ActivitySchema, {
      changeCount: resources.length,
      changes: resources.map((resource) => ({ type, resource, displayName: resource.toUpperCase() })),
    }),
  );

test("the largest thing that a call changed gives the words", () => {
  expect(did(Type.DELETE, "packs/a/songs/b", "packs/a", "packs/a/songs/c")).toEqual({
    what: "deleted the pack",
    name: "PACKS/A",
    others: 2,
  });
});

test("each kind has its own words", () => {
  expect(did(Type.CREATE, "players/a/favorites/chart-b").what).toBe("added the heart on");
  expect(did(Type.UPDATE, "players/a/playlists/b").what).toBe("changed the playlist");
  expect(did(Type.UPDATE, "users/a/access").what).toBe("changed the role or the player of");
  expect(did(Type.CREATE, "downloads/1").what).toBe("started the download of");
  expect(did(Type.UPDATE, "sites/a/profiles/b").what).toBe("changed the player on a site");
  expect(did(Type.UPDATE, "sites/a").what).toBe("changed the site");
  expect(did(Type.CREATE, "users/a").what).toBe("added the person");
});

test("deleted videos are not a deleted library", () => {
  const changes = [
    { type: Type.UPDATE, resource: "library", displayName: "Library", fields: ["deletable_video_count"] },
  ];
  expect(wordsOf(create(ActivitySchema, { changeCount: 1, changes }))).toEqual({
    what: "deleted the videos of",
    name: "the library",
    others: 0,
  });
});

test("a key has the name that a person gave it", () => {
  expect(keyName("users/alice/api-keys/laptop-agent-3f2a91")).toBe("laptop-agent");
  expect(keyName("")).toBe("");
});
