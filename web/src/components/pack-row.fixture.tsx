import { create } from "@bufbuild/protobuf";
import { CompassIcon, DownloadIcon } from "lucide-react";

import { type PackFacts, PackHeadings, type PackNumber, PackRow } from "@/components/pack-row";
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

function List({ children }: { children: React.ReactNode }) {
  return (
    <div className="@container rounded-lg border bg-card text-card-foreground">
      <PackHeadings numbers={NUMBERS} />
      <ul>{children}</ul>
    </div>
  );
}

const rows = (
  <>
    <PackRow facts={full} numbers={NUMBERS} isOpen={false} onToggle={nothing} action={get}>
      {null}
    </PackRow>
    <PackRow
      facts={{ ...full, name: "Lantern Nights 2025", event: { ...event, name: "Lantern Cup 2025", isOn: false } }}
      levels={{ min: 9, max: 11 }}
      numbers={NUMBERS}
      isOpen
      onToggle={nothing}
      action={get}
    >
      <p className="border-b p-3">What is in it.</p>
    </PackRow>
    <PackRow facts={unknown} numbers={NUMBERS} isOpen={false} onToggle={nothing} action={get}>
      {null}
    </PackRow>
  </>
);

/** Wide, in Library, and as narrow as on a phone. */
export default (
  <div className="grid gap-4">
    <div className="w-300">
      <List>{rows}</List>
    </div>
    <div className="w-300">
      <List>
        {[
          full,
          { ...full, name: "Copper Garden", songCount: 7, publishedSongCount: 24, isIncomplete: true },
          { ...unknown, name: "Tide Pack", songCount: 7, isIncomplete: true },
          { ...unknown, name: "Moss & Machines", songCount: 12 },
        ].map((facts) => (
          <PackRow
            key={facts.name}
            facts={facts}
            picture=""
            numbers={NUMBERS}
            isOpen={false}
            onToggle={nothing}
            action={facts.isIncomplete ? get : inDiscover}
          >
            {null}
          </PackRow>
        ))}
      </List>
    </div>
    <div className="w-90">
      <List>
        {rows}
        <PackRow
          facts={{ ...full, name: "A Pack Whose Name Is Much Too Long for a Phone", songCount: 7, isIncomplete: true }}
          picture=""
          numbers={NUMBERS}
          isOpen={false}
          onToggle={nothing}
          action={get}
        >
          {null}
        </PackRow>
      </List>
    </div>
  </div>
);
