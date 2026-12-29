/** Light or dark, as this browser has it. `system` follows the settings of the computer or phone. */
export const MODES = ["system", "light", "dark"] as const;
export type Mode = (typeof MODES)[number];

const KEY = "mode";

export function savedMode(): Mode {
  return MODES.find((mode) => mode === localStorage.getItem(KEY)) ?? "system";
}

/** Shows a mode, and keeps it for the next visit. */
export function setMode(mode: Mode) {
  localStorage.setItem(KEY, mode);
  document.documentElement.dataset.mode = mode;
}
