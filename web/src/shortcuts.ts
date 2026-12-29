import { defineAppHotkeys } from "@tanstack/react-hotkeys";

/** All shortcuts of the page. The list that `?` shows is made from this, and each one also has a button (ADR-0015). */
export const shortcuts = defineAppHotkeys({
  search: { hotkey: "/", meta: { name: "Search" } },
  next: { hotkey: { default: "ArrowDown", alternates: ["J"] }, meta: { name: "Next song or chart" } },
  previous: { hotkey: { default: "ArrowUp", alternates: ["K"] }, meta: { name: "Previous song or chart" } },
  nextPage: { hotkey: "PageDown", meta: { name: "Ten down" } },
  previousPage: { hotkey: "PageUp", meta: { name: "Ten up" } },
  first: { hotkey: "Home", meta: { name: "First song or chart" } },
  preview: { hotkey: "P", meta: { name: "Play or pause the chart" } },
  heart: { hotkey: "F", meta: { name: "Heart on the chart" } },
  close: { hotkey: "Escape", meta: { name: "Close the chart" } },
  help: { hotkey: "?", meta: { name: "All shortcuts" } },
});

declare module "@tanstack/react-hotkeys" {
  interface Register {
    appHotkeys: typeof shortcuts;
  }
}
