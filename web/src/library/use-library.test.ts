import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { PackSchema } from "@/gen/api/grooverr/v1/pack_pb";
import { SeriesSchema } from "@/gen/api/grooverr/v1/series_pb";
import { bySeries } from "@/library/use-library";

const series = (id: string, displayName: string, position = 0) =>
  create(SeriesSchema, { path: `series/${id}`, displayName, position });
const pack = (id: string, of: string) => create(PackSchema, { path: `packs/${id}`, series: of });

test("series stay in the order of the server, and packs without one are last", () => {
  const packs = [pack("a", ""), pack("b", "series/late"), pack("c", "series/early"), pack("d", "series/late")];
  const all = [series("early", "Early", 2), series("late", "Late"), series("empty", "Empty")];
  expect(bySeries(packs, all).map(({ name, packs: own }) => [name, own.map(({ path }) => path)])).toEqual([
    ["Early", ["packs/c"]],
    ["Late", ["packs/b", "packs/d"]],
    ["No series", ["packs/a"]],
  ]);
  expect(bySeries(packs, all, true).map(({ name }) => name)).toEqual(["2 Early", "Late", "No series"]);
});
