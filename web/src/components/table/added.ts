import type { Timestamp } from "@bufbuild/protobuf/wkt";
import { createColumnHelper, type RowData } from "@tanstack/react-table";

import type { Features } from "@/components/table/features";
import { dayText } from "@/discover/format";

/** When it came into the library. */
export function added<T extends RowData>(read: (row: T) => Timestamp | undefined) {
  const textOf = (row: T) => {
    const time = read(row);
    return time ? dayText(time) : "";
  };
  return createColumnHelper<Features, T>().accessor(textOf, {
    id: "create_time",
    header: "Added",
    meta: {
      width: 6,
      align: "right",
      isExtra: true,
      title: "When it came into the library",
      words: (row) => textOf(row) && `added ${textOf(row)}`,
    },
  });
}
