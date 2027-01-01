import { createColumnHelper, type RowData } from "@tanstack/react-table";

import { counted } from "@/components/counted";
import type { Features } from "@/components/table/features";
import type { Event } from "@/gen/api/grooverr/v1/event_pb";
import type { StepArtist } from "@/gen/api/grooverr/v1/step_artist_pb";

/** How many packs an event or a step artist has, and how many of them the library has. */
export function packCounts<T extends RowData>(read: (row: T) => Event | StepArtist) {
  const helper = createColumnHelper<Features, T>();
  return helper.columns([
    helper.accessor((row) => read(row).publicationCount.toLocaleString("en"), {
      id: "publication_count",
      header: "Packs",
      meta: { width: 4, align: "right", words: (row) => counted(read(row).publicationCount, "pack") },
    }),
    helper.accessor((row) => read(row).libraryPublicationCount.toLocaleString("en"), {
      id: "library_publication_count",
      header: "In library",
      meta: {
        width: 4,
        align: "right",
        words: (row) => {
          const count = read(row).libraryPublicationCount;
          return count > 0 ? `${count.toLocaleString("en")} in library` : "";
        },
      },
    }),
  ]);
}
