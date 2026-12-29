import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { PackSchema } from "@/gen/api/grooverr/v1/pack_pb";
import { SeriesSchema } from "@/gen/api/grooverr/v1/series_pb";
import { bySeries } from "@/library/use-library";

const series = (id: string, displayName: string) => create(SeriesSchema, { path: `series/${id}`, displayName });
const pack = (id: string, of: string) => create(PackSchema, { path: `packs/${id}`, series: of });

test("series are in the order of their numbers, which do not show, and packs without one are last", () => {
  const packs = [pack("a", ""), pack("b", "series/ten"), pack("c", "series/two"), pack("d", "series/ten")];
  const groups = bySeries(packs, [series("ten", "10 Late"), series("two", "2 Early"), series("empty", "Empty")]);
  expect(groups.map(({ name, packs: own }) => [name, own.map(({ path }) => path)])).toEqual([
    ["Early", ["packs/c"]],
    ["Late", ["packs/b", "packs/d"]],
    ["No series", ["packs/a"]],
  ]);
  expect(bySeries(packs, [series("two", "2 Early")], true)[0]?.name).toBe("2 Early");
});
