import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { change } from "@/api/message";
import { PackSchema } from "@/gen/api/grooverr/v1/pack_pb";

test("a field that is not set is still empty in the copy", () => {
  const pack = create(PackSchema, { displayName: "Neon Harbor", songCount: 20 });
  const copy = change(PackSchema, pack, { songCount: 4 });
  expect([copy.displayName, copy.songCount, copy.series, copy.bannerUrl]).toEqual(["Neon Harbor", 4, "", ""]);
  expect(pack.songCount).toBe(20);
});
