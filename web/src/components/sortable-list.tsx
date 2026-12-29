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

type Item = { id: string; name: string; isHeading?: boolean };

type SortableListProps<T extends Item> = {
  items: T[];
  /** `items` in the new order. */
  onMove: (items: T[], moved: T) => void;
  onRemove: (item: T) => void;
  /** The last one must stay. */
  keepsOne?: boolean;
  /** What is between the handle and the button to remove. */
  children: (item: T) => ReactNode;
};

/** A list whose lines a person moves and removes, with a mouse, a finger or the keyboard. */
export function SortableList<T extends Item>({ items, onMove, onRemove, keepsOne, children }: SortableListProps<T>) {
  const sensors = useSensors(
    useSensor(PointerSensor),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }),
  );
  const drop = ({ active, over }: DragEndEvent) => {
    const from = items.findIndex(({ id }) => id === active.id);
    const to = items.findIndex(({ id }) => id === over?.id);
    const item = items[from];
    if (item && to !== -1 && from !== to) onMove(arrayMove(items, from, to), item);
  };
  // For a person who hears the page. Without these, they hear the IDs.
  const place = (wanted: UniqueIdentifier | undefined) => items.findIndex(({ id }) => id === wanted) + 1;
  const announcements: Announcements = {
    onDragStart: ({ active }) => `Picked up line ${place(active.id)}`,
    onDragOver: ({ over }) => (over ? `Now at line ${place(over.id)} of ${items.length}` : undefined),
    onDragEnd: ({ over }) => `Dropped at line ${place(over?.id)}`,
    onDragCancel: ({ active }) => `Back at line ${place(active.id)}`,
  };
  return (
    <DndContext sensors={sensors} collisionDetection={closestCenter} onDragEnd={drop} accessibility={{ announcements }}>
      <SortableContext items={items} strategy={verticalListSortingStrategy}>
        <ul>
          {items.map((item) => (
            <SortableLine
              key={item.id}
              item={item}
              onRemove={keepsOne && items.length === 1 ? undefined : () => onRemove(item)}
            >
              {children(item)}
            </SortableLine>
          ))}
        </ul>
      </SortableContext>
    </DndContext>
  );
}

type SortableLineProps = { item: Item; onRemove: (() => void) | undefined; children: ReactNode };

function SortableLine({ item: { id, name, isHeading }, onRemove, children }: SortableLineProps) {
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({ id });
  return (
    <li
      ref={setNodeRef}
      style={{ transform: CSS.Translate.toString(transform), transition }}
      className={cn(
        "flex items-center bg-card",
        isHeading && "border-b bg-secondary text-secondary-foreground",
        isDragging && "relative z-10 shadow-glow",
      )}
    >
      {/* `touch-none`, so that a finger on it moves the line and not the page. */}
      <Button
        variant="ghost"
        size="icon"
        aria-label={`Move ${name}`}
        className="cursor-grab touch-none text-muted-foreground"
        {...attributes}
        {...listeners}
      >
        <GripVerticalIcon />
      </Button>
      <div className="min-w-0 flex-1">{children}</div>
      <Button variant="ghost" size="icon" aria-label={`Remove ${name}`} disabled={!onRemove} onClick={onRemove}>
        <XIcon />
      </Button>
    </li>
  );
}
