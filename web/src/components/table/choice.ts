/** What a person changed of the columns. What they did not change stays ours, so a better default still reaches them (ADR-0047). */
export type Choice = {
  /** Only the columns that are not as they were at first. */
  shown: Record<string, boolean>;
  /** All columns that could move at that time. Empty if none was moved. */
  order: string[];
};

export const NO_CHOICE: Choice = { shown: {}, order: [] };

/** The chosen order. A column that came later is behind the one that it is behind at first. */
export function orderOf(defaults: string[], { order }: Choice): string[] {
  const ids = order.filter((id) => defaults.includes(id));
  if (ids.length === 0) return defaults;
  for (const [index, id] of defaults.entries()) {
    if (ids.includes(id)) continue;
    const before = defaults[index - 1];
    ids.splice(before === undefined ? 0 : ids.indexOf(before) + 1, 0, id);
  }
  return ids;
}

/** `moved` can lack some columns, because not each place has all of them. Those keep their places. */
export function withOrder(defaults: string[], choice: Choice, moved: string[]): Choice {
  const next = [...moved];
  const order = orderOf(defaults, choice).map((id) => (moved.includes(id) ? (next.shift() ?? id) : id));
  return { ...choice, order: order.join() === defaults.join() ? [] : order };
}

export function withShown(choice: Choice, id: string, isOn: boolean, isOnAtFirst: boolean): Choice {
  const others = Object.entries(choice.shown).filter(([each]) => each !== id);
  return { ...choice, shown: Object.fromEntries(isOn === isOnAtFirst ? others : [...others, [id, isOn]]) };
}

/** What the browser kept. What makes no sense in it is left out. */
export function readChoice(saved: string | null): Choice {
  const value: unknown = JSON.parse(saved ?? "{}");
  if (typeof value !== "object" || value === null) return NO_CHOICE;
  const shown = "shown" in value && typeof value.shown === "object" ? Object.entries(value.shown ?? {}) : [];
  const order: unknown[] = "order" in value && Array.isArray(value.order) ? value.order : [];
  return {
    shown: Object.fromEntries(shown.filter((entry): entry is [string, boolean] => typeof entry[1] === "boolean")),
    order: order.filter((id) => typeof id === "string"),
  };
}
