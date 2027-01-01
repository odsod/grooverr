import { create } from "@bufbuild/protobuf";
import { CompassIcon, DownloadIcon } from "lucide-react";
import type { ReactNode } from "react";

import { type PackFacts, type PackNumber, PackRow, usePackTable } from "@/components/pack-row";
import { Table, TableHeading } from "@/components/table/table";
import { Button } from "@/components/ui/button";
import { LevelCountSchema } from "@/gen/api/grooverr/v1/level_count_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";

const nothing = () => {};
const NUMBERS: PackNumber[] = ["plays", "players"];
const levels = [3, 6, 9, 10, 12].map((level, index) =>
  create(LevelCountSchema, { stepsType: StepsType.DANCE_SINGLE, level, chartCount: 2 + index * 3 }),
);
const unknown: PackFacts = {
  name: "Quiet Attic",
  tags: [],
  stepArtists: [],
  isIncomplete: false,
  levels: [],
  numbers: {},
};
const event = { path: "events/lantern-cup-2026", name: "Lantern Cup 2026", isOn: true };
const full: PackFacts = {
  ...unknown,
  name: "Lantern Nights",
  event,
  tags: ["stream", "technical"],
  stepArtists: [
    { path: "step-artists/m-vale", name: "M. Vale" },
    { path: "step-artists/oda-north", name: "Oda North" },
  ],
  songCount: 24,
  levels,
  numbers: {
    plays: { value: 905, byWeek: [18, 25, 33, 41, 55, 72, 88, 110, 145, 210, 304, 905] },
    players: { value: 129, byWeek: [9, 12, 15, 18, 24, 31, 38, 47, 58, 72, 89, 129] },
  },
  year: 2026,
};
const get = (
  <Button variant="outline" className="w-32">
    <DownloadIcon />
    Get
  </Button>
);
const inDiscover = (
  <Button variant="ghost" size="icon" aria-label="In Discover">
    <CompassIcon />
  </Button>
);

type ListProps = {
  packs: PackFacts[];
  hasPictures?: boolean;
  open?: string;
  actionOf?: (facts: PackFacts) => ReactNode;
};

function List({ packs, hasPictures = false, open, actionOf = () => get }: ListProps) {
  const lines = packs.map((facts) => ({ path: facts.name, facts, picture: "", levels: { min: 9, max: 11 } }));
  const { table, layout, menu, measure } = usePackTable({ lines, numbers: NUMBERS, hasPictures });
  return (
    <Table ref={measure} aria-label="Packs" className="rounded-lg border bg-card text-card-foreground">
      <TableHeading table={table} layout={layout} menu={menu} expands />
      {table.getRowModel().rows.map((row) => (
        <PackRow
          key={row.id}
          row={row}
          layout={layout}
          isOpen={row.id === open}
          onToggle={nothing}
          action={actionOf(row.original.facts)}
        >
          <p className="border-b p-3">What is in it.</p>
        </PackRow>
      ))}
    </Table>
  );
}

const last = { ...full, name: "Lantern Nights 2025", event: { ...event, name: "Lantern Cup 2025", isOn: false } };
const discovered = [full, last, unknown];
const owned = [
  full,
  { ...full, name: "Copper Garden", songCount: 7, publishedSongCount: 24, isIncomplete: true },
  { ...unknown, name: "Tide Pack", songCount: 7, isIncomplete: true },
  { ...unknown, name: "Moss & Machines", songCount: 12 },
];
const long = { ...full, name: "A Pack Whose Name Is Much Too Long for a Phone", songCount: 7, isIncomplete: true };

/** Wide, in Library, beside an open chart, and as narrow as on a phone. */
export default (
  <div className="grid gap-4">
    <div className="w-300">
      <List packs={discovered} open={last.name} />
    </div>
    <div className="w-300">
      <List packs={owned} hasPictures actionOf={({ isIncomplete }) => (isIncomplete ? get : inDiscover)} />
    </div>
    <div className="w-200">
      <List packs={owned} hasPictures />
    </div>
    <div className="w-90">
      <List packs={discovered} open={last.name} />
      <List packs={[long]} hasPictures />
    </div>
  </div>
);
