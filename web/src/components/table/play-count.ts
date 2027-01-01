import { createColumnHelper, type RowData } from "@tanstack/react-table";

import { counted } from "@/components/counted";
import type { Features } from "@/components/table/features";

/** The plays of all players of this server. A number of a site says the name of the site, or its week. */
export function playCount<T extends RowData>(read: (row: T) => number | undefined) {
  return createColumnHelper<Features, T>().accessor((row) => read(row)?.toLocaleString("en") ?? "", {
    id: "play_count",
    header: "Plays",
    meta: {
      width: 3.5,
      align: "right",
      title: "How often all players of this server played it",
      words: (row) => {
        const count = read(row);
        return count ? counted(count, "play") : "";
      },
    },
  });
}
