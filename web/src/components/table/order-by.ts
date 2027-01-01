import type { SortingState } from "@tanstack/react-table";

/** The `order_by` of a list (AEP-132), such as `-level`, as the state of a table. The ID of a column is the name of its field. */
export function toSorting(orderBy: string | undefined): SortingState {
  if (!orderBy) return [];
  return orderBy.split(",").map((part) => {
    const field = part.trim();
    return field.startsWith("-") ? { id: field.slice(1), desc: true } : { id: field, desc: false };
  });
}

export function toOrderBy(sorting: SortingState): string {
  return sorting.map(({ id, desc }) => (desc ? `-${id}` : id)).join(",");
}
