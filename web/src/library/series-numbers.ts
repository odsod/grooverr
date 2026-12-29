const KEY = "series-numbers";

/** If the page shows the number before the name of a series. The choice is of this browser. */
export function showsSeriesNumbers(): boolean {
  return localStorage.getItem(KEY) === "show";
}

export function setSeriesNumbers(show: boolean) {
  if (show) localStorage.setItem(KEY, "show");
  else localStorage.removeItem(KEY);
}
