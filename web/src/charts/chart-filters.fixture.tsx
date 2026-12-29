import { useState } from "react";

import { ChartFilters } from "@/charts/chart-filters";
import type { ChartSearch } from "@/charts/search";

export default function Filters() {
  const [value, setValue] = useState<ChartSearch>({ q: "neon", min: 7, max: 9 });
  return (
    <div className="self-stretch">
      <ChartFilters value={value} onChange={(change) => setValue({ ...value, ...change })} />
    </div>
  );
}
