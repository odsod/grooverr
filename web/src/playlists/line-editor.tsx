import { useState } from "react";

import { SortableList } from "@/components/sortable-list";
import { Input } from "@/components/ui/input";
import { type Line, toLines, toSections } from "@/playlists/lines";

type LineEditorProps = {
  lines: Line[];
  /** `what` says it to the person, such as "Moved Neon Harbor". */
  onChange: (lines: Line[], what: string) => void;
};

/** Changes the order, the songs and the headings of a playlist. */
export function LineEditor({ lines, onChange }: LineEditorProps) {
  // The ID of a heading has its name in it. A new name keeps the old ID, so that the line stays and keeps the focus.
  const [kept, setKept] = useState(new Map<string, string>());
  const ids = new Set<string>();
  const items = lines.map((line) => {
    const wanted = kept.get(line.id) ?? line.id;
    const id = ids.has(wanted) ? line.id : wanted;
    ids.add(id);
    return { id, name: nameOf(line), isHeading: line.type === "heading", line };
  });
  const rename = (item: (typeof items)[number], name: string) => {
    const next = items.map(({ line }) => (line === item.line && line.type === "heading" ? { ...line, name } : line));
    const renamed = toLines(toSections(next))[items.indexOf(item)];
    if (renamed) setKept(new Map(kept).set(renamed.id, item.id));
    onChange(next, `Renamed ${item.name}`);
  };
  return (
    <SortableList
      items={items}
      onMove={(moved, { name }) =>
        onChange(
          moved.map(({ line }) => line),
          `Moved ${name}`,
        )
      }
      onRemove={({ line, name }) =>
        onChange(
          lines.filter((each) => each !== line),
          `Removed ${name}`,
        )
      }
    >
      {(item) =>
        item.isHeading ? (
          <HeadingInput name={item.name} onRename={(name) => rename(item, name)} />
        ) : (
          <p className="truncate py-3">{item.name}</p>
        )
      }
    </SortableList>
  );
}

/** What a heading is called until a person names it. */
export const NEW_HEADING = "New heading";

function nameOf(line: Line): string {
  if (line.type === "heading") return line.name;
  return line.entry.displayName || (line.entry.line.value ?? "");
}

function HeadingInput({ name, onRename }: { name: string; onRename: (name: string) => void }) {
  return (
    <Input
      aria-label={`Heading ${name}`}
      defaultValue={name}
      // A new one is at the top of the list, perhaps far from what is in sight.
      autoFocus={name === NEW_HEADING}
      onFocus={({ currentTarget }) => name === NEW_HEADING && currentTarget.select()}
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
