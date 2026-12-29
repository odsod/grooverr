import { SortableList } from "@/components/sortable-list";

const items = [
  { id: "a", name: "Calm end", isHeading: true },
  { id: "b", name: "Neon Harbor" },
  { id: "c", name: "Glass Runner" },
];

export default (
  <div className="grid gap-4">
    <SortableList items={items} onMove={() => {}} onRemove={() => {}}>
      {({ name }) => <p className="truncate py-3">{name}</p>}
    </SortableList>
    <SortableList items={items.slice(1)} onMove={undefined}>
      {({ name }) => <p className="truncate py-3">{name}</p>}
    </SortableList>
  </div>
);
