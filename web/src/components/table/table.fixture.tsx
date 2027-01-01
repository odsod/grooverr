import { createColumnHelper } from "@tanstack/react-table";
import { useState } from "react";

import type { Features } from "@/components/table/features";
import { Table, TableHeading, TableRow } from "@/components/table/table";
import { useColumns } from "@/components/table/use-columns";

type Song = { title: string; artist: string; bpm: number; length: string };
const SONGS: Song[] = [
  { title: "Glass Runner", artist: "The Low Tides", bpm: 180, length: "1:54" },
  { title: "A Title That Is Much Too Long for the Small Screen of a Phone", artist: "Ida Volt", bpm: 75, length: "" },
  { title: "Neon Harbor", artist: "Kite Parade", bpm: 140, length: "2:10" },
];

const helper = createColumnHelper<Features, Song>();
const COLUMNS = helper.columns([
  helper.accessor("title", {
    id: "display_name",
    header: "Song",
    enableHiding: false,
    meta: { width: 12, isName: true, words: ({ artist }) => artist },
  }),
  helper.accessor(({ bpm }) => String(bpm), {
    id: "max_bpm",
    header: "BPM",
    meta: { width: 5, align: "right", words: ({ bpm }) => `${bpm} BPM` },
  }),
  helper.accessor("length", {
    id: "length_seconds",
    header: "Length",
    meta: { width: 4, align: "right", words: ({ length }) => length },
  }),
]);

function Songs({ isSorted, isFixed }: { isSorted: boolean; isFixed: boolean }) {
  const [open, setOpen] = useState("Neon Harbor");
  const [orderBy, setOrderBy] = useState("-max_bpm");
  const { table, layout, menu, measure } = useColumns({
    kind: "fixture",
    columns: COLUMNS,
    rows: SONGS,
    getRowId: ({ title }) => title,
    actions: 0,
    ...(isSorted && { orderBy, onOrderBy: setOrderBy }),
  });
  return (
    <Table ref={measure} aria-label="Songs" className="rounded-lg border bg-card text-card-foreground">
      <TableHeading table={table} layout={layout} menu={menu} />
      <tbody className="block">
        {table.getRowModel().rows.map((row) => (
          <TableRow
            key={row.id}
            row={row}
            layout={layout}
            isOpen={row.id === open}
            onPress={() => setOpen(row.id)}
            isFixed={isFixed}
          />
        ))}
      </tbody>
    </Table>
  );
}

/** With room for all columns, for some, and for none. */
export default (
  <div className="grid gap-4">
    <div className="w-160">
      <Songs isSorted isFixed />
    </div>
    <div className="w-88">
      <Songs isSorted isFixed />
    </div>
    <div className="w-64">
      <Songs isSorted={false} isFixed={false} />
    </div>
  </div>
);
