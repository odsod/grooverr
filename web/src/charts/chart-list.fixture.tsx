import { useState } from "react";

import { ChartList } from "@/charts/chart-list";
import { madeUpCharts } from "@/charts/made-up-charts";

/** Two more than are loaded. */
const TOTAL = madeUpCharts.length + 2;

export default function List() {
  const [open, setOpen] = useState<string | undefined>("charts/2");
  const [hearts, setHearts] = useState<ReadonlySet<string>>(new Set(["charts/2", "charts/3"]));
  return (
    <div className="flex h-120 self-stretch">
      <ChartList
        charts={madeUpCharts}
        total={TOTAL}
        open={open}
        hearts={hearts}
        onHeart={({ path }, on) =>
          setHearts(new Set(on ? [...hearts, path] : [...hearts].filter((heart) => heart !== path)))
        }
        onOpen={(chart) => setOpen(chart.path)}
        onMore={undefined}
      />
    </div>
  );
}
