import { create } from "@bufbuild/protobuf";
import { expect, test } from "vitest";

import { formatMovement } from "@/charts/format";
import { ChartSchema } from "@/gen/api/grooverr/v1/chart_pb";

const text = (stats?: { movementRating?: number }) => formatMovement(create(ChartSchema, stats ? { stats } : {}));

test("what a chart plays like is rounded down, and not zero if nobody knows", () => {
  expect(text({ movementRating: 12.96 })).toBe("12.9");
  expect(text({ movementRating: 7 })).toBe("7.0");
  expect(text({})).toBe("–");
  expect(text()).toBe("–");
});
