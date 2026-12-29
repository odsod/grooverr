import {
  type Announcements,
  closestCenter,
  DndContext,
  type DragEndEvent,
  KeyboardSensor,
  PointerSensor,
  type UniqueIdentifier,
  useSensor,
  useSensors,
} from "@dnd-kit/core";
import {
  arrayMove,
  SortableContext,
  sortableKeyboardCoordinates,
  useSortable,
  verticalListSortingStrategy,
} from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import { cn } from "cn";
import { GripVerticalIcon, XIcon } from "lucide-react";
import type { ReactNode } from "react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import type { Line } from "@/playlists/lines";

type LineEditorProps = {
  lines: Line[];
  /** `what` says it to the person, such as "Moved Neon Harbor". */
  onChange: (lines: Line[], what: string) => void;
};

/** Changes the order, the songs and the headings of a playlist. */
export function LineEditor({ lines, onChange }: LineEditorProps) {
  const sensors = useSensors(
    useSensor(PointerSensor),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }),
  );
  const drop = ({ active, over }: DragEndEvent) => {
    const from = lines.findIndex((line) => line.id === active.id);
    const to = lines.findIndex((line) => line.id === over?.id);
    const line = lines[from];
    if (line && to !== -1 && from !== to) onChange(arrayMove(lines, from, to), `Moved ${nameOf(line)}`);
  };
  // For a person who hears the page. Without these, they hear the paths of the songs.
  const place = (id: UniqueIdentifier | undefined) => lines.findIndex((line) => line.id === id) + 1;
  const announcements: Announcements = {
    onDragStart: ({ active }) => `Picked up line ${place(active.id)}`,
    onDragOver: ({ over }) => (over ? `Now at line ${place(over.id)} of ${lines.length}` : undefined),
    onDragEnd: ({ over }) => `Dropped at line ${place(over?.id)}`,
    onDragCancel: ({ active }) => `Back at line ${place(active.id)}`,
  };
  return (
    <DndContext sensors={sensors} collisionDetection={closestCenter} onDragEnd={drop} accessibility={{ announcements }}>
      <SortableContext items={lines} strategy={verticalListSortingStrategy}>
        <ul>
          {lines.map((line) => (
            <EditedLine
              key={line.id}
              line={line}
              onRemove={() =>
                onChange(
                  lines.filter((each) => each !== line),
                  `Removed ${nameOf(line)}`,
                )
              }
            >
              {line.type === "heading" ? (
                <HeadingInput
                  name={line.name}
                  onRename={(name) =>
                    onChange(
                      lines.map((each) => (each === line ? { ...line, name } : each)),
                      `Renamed ${line.name}`,
                    )
                  }
                />
              ) : (
                <p className="truncate py-3">{nameOf(line)}</p>
              )}
            </EditedLine>
          ))}
        </ul>
      </SortableContext>
    </DndContext>
  );
}

export function nameOf(line: Line): string {
  if (line.type === "heading") return line.name;
  return line.entry.displayName || (line.entry.line.value ?? "");
}

function EditedLine({ line, onRemove, children }: { line: Line; onRemove: () => void; children: ReactNode }) {
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({ id: line.id });
  return (
    <li
      ref={setNodeRef}
      style={{ transform: CSS.Translate.toString(transform), transition }}
      className={cn(
        "flex items-center bg-card",
        line.type === "heading" && "border-b bg-secondary text-secondary-foreground",
        isDragging && "relative z-10 shadow-glow",
      )}
    >
      {/* `touch-none`, so that a finger on it moves the line and not the page. */}
      <Button
        variant="ghost"
        size="icon"
        aria-label={`Move ${nameOf(line)}`}
        className="cursor-grab touch-none text-muted-foreground"
        {...attributes}
        {...listeners}
      >
        <GripVerticalIcon />
      </Button>
      <div className="min-w-0 flex-1">{children}</div>
      <Button variant="ghost" size="icon" aria-label={`Remove ${nameOf(line)}`} onClick={onRemove}>
        <XIcon />
      </Button>
    </li>
  );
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
