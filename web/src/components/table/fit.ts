/** In rem: between two columns, and at both ends of a row together. */
const GAP = 0.75;
const ENDS = 1.5;

type Wanted = { id: string; width: number; stays: boolean };

type FitOptions = {
  /** In rem. */
  room: number;
  /** In rem, for the buttons at the end of each row. */
  actions: number;
  /** The column that the list is sorted by. It is the last one to go. */
  sortedBy?: string | undefined;
};

/** The columns that have no room. The order is also the importance, so those at the end go first (ADR-0047). */
export function withoutRoom(columns: Wanted[], { room, actions, sortedBy }: FitOptions): string[] {
  const optional = columns.filter(({ stays }) => !stays);
  const byImportance = [
    ...optional.filter(({ id }) => id === sortedBy),
    ...optional.filter(({ id }) => id !== sortedBy),
  ];
  const left = room - ENDS - actions - widthOf(columns.filter(({ stays }) => stays));
  const firstWithout = byImportance.findIndex((_, index) => widthOf(byImportance.slice(0, index + 1)) > left);
  return firstWithout === -1 ? [] : byImportance.slice(firstWithout).map(({ id }) => id);
}

function widthOf(columns: Wanted[]): number {
  return columns.reduce((sum, { width }) => sum + width + GAP, 0);
}
