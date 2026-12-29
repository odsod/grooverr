import { Link } from "@tanstack/react-router";
import { CompassIcon, LibraryIcon, ListMusicIcon, TrophyIcon } from "lucide-react";

/** The places of Grooverr (ADR-0033). */
const PLACES = [
  { to: "/library", name: "Library", icon: LibraryIcon },
  { to: "/picks", name: "Picks", icon: ListMusicIcon },
  { to: "/scores", name: "Scores", icon: TrophyIcon },
  { to: "/discover", name: "Discover", icon: CompassIcon },
] as const;

/** In the top bar on a computer. */
export function PlaceTabs() {
  return (
    <nav aria-label="Places" className="hidden h-full md:flex">
      {PLACES.map(({ to, name }) => (
        <Link
          key={to}
          to={to}
          className="flex items-center border-b-2 border-transparent px-4 font-display text-base text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring aria-[current=page]:border-primary aria-[current=page]:text-foreground"
        >
          {name}
        </Link>
      ))}
    </nav>
  );
}

/** At the bottom on a phone, where a thumb is. */
export function PlaceBar() {
  return (
    <nav aria-label="Places" className="flex shrink-0 border-t bg-card md:hidden">
      {PLACES.map(({ to, name, icon: Icon }) => (
        <Link
          key={to}
          to={to}
          className="flex flex-1 flex-col items-center gap-0.5 py-2 font-display text-xs text-muted-foreground outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-inset aria-[current=page]:text-primary"
        >
          <Icon className="size-5" />
          {name}
        </Link>
      ))}
    </nav>
  );
}
