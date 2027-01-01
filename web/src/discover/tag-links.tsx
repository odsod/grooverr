import { Link } from "@tanstack/react-router";

import { Button } from "@/components/ui/button";
import { TAGS } from "@/discover/search";

/** The kinds of packs, each with its packs behind it. */
export function TagLinks() {
  return (
    // On a phone it is one line that scrolls, so that the lists stay near the top. The space is for the ring of the focus.
    <nav
      aria-label="Kinds of packs"
      className="-m-1 flex shrink-0 items-center gap-2 overflow-x-auto p-1 [scrollbar-width:none] md:flex-wrap"
    >
      <span className="shrink-0 text-muted-foreground">Packs by kind</span>
      {TAGS.map((tag) => (
        <Button key={tag} asChild variant="outline" size="small">
          <Link to="/discover" search={{ show: "packs", tag }}>
            {tag}
          </Link>
        </Button>
      ))}
    </nav>
  );
}
