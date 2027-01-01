import { isFieldSet } from "@bufbuild/protobuf";

import { LevelChip } from "@/components/level-chip";
import { LEVEL_CLASS, LevelPlaces } from "@/components/level-places";
import { STEPS_TYPES } from "@/discover/search";
import { type PublicationSong, PublicationSongSchema } from "@/gen/api/grooverr/v1/publication_song_pb";
import { type Release_Steps, Release_StepsSchema } from "@/gen/api/grooverr/v1/release_pb";
import { StepsType } from "@/gen/api/grooverr/v1/steps_type_pb";
import { keyOf } from "@/library/search";
import { usePlayStyle } from "@/songs/play-style";

type SongLevelsProps = {
  song: PublicationSong;
  /** If something else knows them better. */
  steps?: Release_Steps[];
  /** Each difficulty has its own place, as in a table. */
  hasPlaces?: boolean;
};

/** Exact levels have the color of the game, and a range is gray. So nobody takes a guess for a fact. */
export function SongLevels({ song, steps = song.steps, hasPlaces = false }: SongLevelsProps) {
  const { stepsType } = usePlayStyle();
  // Some sites name the charts, and not their levels. Nobody dances the lights.
  const exact = steps
    .filter((each) => isFieldSet(each, Release_StepsSchema.field.level) && each.stepsType !== StepsType.LIGHTS_CABINET)
    .toSorted((a, b) => a.level - b.level);
  const byType = Map.groupBy(exact, (each) => each.stepsType);
  const own = byType.get(stepsType);
  if (own && hasPlaces)
    return (
      <LevelPlaces
        levels={own.map(({ difficulty, level }, index) => ({
          // A song can have many edits.
          key: String(index),
          difficulty,
          chip: <LevelChip difficulty={difficulty} level={level} className={LEVEL_CLASS} />,
        }))}
      />
    );
  if (own) return <Chips steps={own} />;
  // Without steps of the chosen style, those that it has, with their name.
  if (byType.size > 0)
    return (
      <span className="flex flex-wrap gap-x-3 gap-y-1">
        {[...byType].map(([type, others]) => (
          <span key={type} className="flex items-center gap-1.5 text-muted-foreground">
            <Chips steps={others} />
            {nameOf(type)}
          </span>
        ))}
      </span>
    );
  const { minLevel, maxLevel } = song;
  const text = !isFieldSet(song, PublicationSongSchema.field.minLevel)
    ? "Levels not known"
    : minLevel === maxLevel
      ? `Level ${minLevel}`
      : `Level ${minLevel}–${maxLevel}`;
  return <span className="text-muted-foreground tabular-nums">{text}</span>;
}

function Chips({ steps }: { steps: Release_Steps[] }) {
  return (
    <ul aria-label="Levels" className="flex flex-wrap gap-y-1 pl-2">
      {steps.map(({ difficulty, level }, index) => (
        // A song can have many edits.
        <li key={index} className="-ml-2">
          <LevelChip difficulty={difficulty} level={level} className="w-12 text-base" />
        </li>
      ))}
    </ul>
  );
}

/** Such as `doubles`. */
function nameOf(type: StepsType): string {
  const key = keyOf(STEPS_TYPES, StepsType[type]);
  return key ? STEPS_TYPES[key].name.toLowerCase() : "other steps";
}
