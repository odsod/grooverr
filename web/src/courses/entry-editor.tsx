import { DIFFICULTY_NAMES } from "@/components/difficulty-names";
import { Select } from "@/components/select";
import { SortableList } from "@/components/sortable-list";
import { atDifficulty, difficultiesOf, type Row, toItems } from "@/courses/stages";
import type { Chart } from "@/gen/api/grooverr/v1/chart_pb";
import type { Course_Entry } from "@/gen/api/grooverr/v1/course_pb";
import type { Difficulty } from "@/gen/api/grooverr/v1/difficulty_pb";

type EntryEditorProps = {
  entries: Course_Entry[];
  /** What a person reads for each entry. */
  rows: Row[];
  /** Those of all songs of the course, in one style. */
  charts: Chart[];
  /** `what` says it to the person, such as "Moved Neon Harbor". */
  onChange: (entries: Course_Entry[], what: string) => void;
};

/** Changes the order, the songs and the levels of a course. */
export function EntryEditor({ entries, rows, charts, onChange }: EntryEditorProps) {
  return (
    <SortableList
      items={toItems(entries, rows)}
      keepsOne
      onMove={(moved, { name }) =>
        onChange(
          moved.map(({ entry }) => entry),
          `Moved ${name}`,
        )
      }
      onRemove={({ entry, name }) =>
        onChange(
          entries.filter((each) => each !== entry),
          `Removed ${name}`,
        )
      }
    >
      {({ entry, name, row }) => (
        <div className="flex items-center gap-2 py-1.5">
          <p className="min-w-0 flex-1">
            <span className="block truncate">{name}</span>
            {row.about && <span className="block truncate text-xs text-muted-foreground">{row.about}</span>}
          </p>
          {entry.pick.case === "song" ? (
            <LevelSelect
              name={name}
              row={row}
              choices={difficultiesOf(entry.pick.value, charts)}
              hasRange={entry.maxLevel > 0}
              onChoose={(difficulty) =>
                onChange(
                  entries.map((each) => (each === entry ? atDifficulty(entry, difficulty) : each)),
                  `Changed the level of ${name}`,
                )
              }
            />
          ) : (
            <span className="w-14 shrink-0 text-center font-display text-lg text-muted-foreground tabular-nums">
              {levelsOf(row)}
            </span>
          )}
        </div>
      )}
    </SortableList>
  );
}

type LevelSelectProps = {
  name: string;
  row: Row;
  choices: ReturnType<typeof difficultiesOf>;
  /** The course asks for a range of levels, and not for one difficulty. */
  hasRange: boolean;
  onChoose: (difficulty: Difficulty) => void;
};

function LevelSelect({ name, row, choices, hasRange, onChoose }: LevelSelectProps) {
  const isOne = row.chart !== undefined && !hasRange;
  return (
    <Select
      aria-label={`Level of ${name}`}
      className="w-32 shrink-0"
      value={isOne ? row.difficulty : ""}
      onChange={({ target }) => {
        const chosen = choices.find(({ difficulty }) => String(difficulty) === target.value);
        if (chosen) onChoose(chosen.difficulty);
      }}
    >
      {!isOne && (
        <option value="" disabled>
          {levelsOf(row)}
        </option>
      )}
      {choices.map(({ difficulty, level }) => (
        <option key={difficulty} value={difficulty}>
          {level} {DIFFICULTY_NAMES[difficulty]}
        </option>
      ))}
    </Select>
  );
}

function levelsOf({ min, max }: Row): string {
  if (min === undefined || max === undefined) return "None";
  return min === max ? `${min}` : `${min}-${max}`;
}
