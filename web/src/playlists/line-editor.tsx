import { SortableList } from "@/components/sortable-list";
import { Input } from "@/components/ui/input";
import type { Line } from "@/playlists/lines";

type LineEditorProps = {
  lines: Line[];
  /** `what` says it to the person, such as "Moved Neon Harbor". */
  onChange: (lines: Line[], what: string) => void;
};

/** Changes the order, the songs and the headings of a playlist. */
export function LineEditor({ lines, onChange }: LineEditorProps) {
  const items = lines.map((line) => ({ id: line.id, name: nameOf(line), isHeading: line.type === "heading", line }));
  return (
    <SortableList
      items={items}
      onMove={(moved, { name }) =>
        onChange(
          moved.map(({ line }) => line),
          `Moved ${name}`,
        )
      }
      onRemove={({ id, name }) =>
        onChange(
          lines.filter((line) => line.id !== id),
          `Removed ${name}`,
        )
      }
    >
      {({ line, name }) =>
        line.type === "heading" ? (
          <HeadingInput
            name={name}
            onRename={(next) =>
              onChange(
                lines.map((each) => (each === line ? { ...line, name: next } : each)),
                `Renamed ${name}`,
              )
            }
          />
        ) : (
          <p className="truncate py-3">{name}</p>
        )
      }
    </SortableList>
  );
}

function nameOf(line: Line): string {
  if (line.type === "heading") return line.name;
  return line.entry.displayName || (line.entry.line.value ?? "");
}

function HeadingInput({ name, onRename }: { name: string; onRename: (name: string) => void }) {
  return (
    <Input
      aria-label={`Heading ${name}`}
      defaultValue={name}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
      }}
      onBlur={({ currentTarget }) => {
        const next = currentTarget.value.trim();
        if (next === "") currentTarget.value = name;
        else if (next !== name) onRename(next);
      }}
      className="my-1 font-display"
    />
  );
}
