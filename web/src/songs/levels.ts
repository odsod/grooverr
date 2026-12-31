export const HIGHEST_LEVEL = 99;

/** The levels that a person looks for, from and to. */
export type LevelRange = { min?: number | undefined; max?: number | undefined };

/** A level in the address, or nothing if it is none. */
export function readLevel(value: unknown): number | undefined {
  const level = value === "" || value === null ? Number.NaN : Number(value);
  return Number.isInteger(level) && level >= 0 && level <= HIGHEST_LEVEL ? level : undefined;
}
