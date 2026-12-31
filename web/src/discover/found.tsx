import { Link } from "@tanstack/react-router";
import { CalendarIcon, FootprintsIcon } from "lucide-react";

import { FEW, Few } from "@/components/few";
import { ListBox } from "@/components/page";
import { ResultTabs } from "@/components/result-tabs";
import { Button } from "@/components/ui/button";
import { type Opened, PublicationList } from "@/discover/publication-list";
import { PublicationSongs } from "@/discover/publication-songs";
import { type DiscoverSearch, wordFilter } from "@/discover/search";
import {
  ANY_PACK,
  useFoundEvents,
  useFoundStepArtists,
  usePublications,
  usePublicationSongs,
} from "@/discover/use-catalogue";

type Show = NonNullable<DiscoverSearch["show"]>;
type FoundProps = Opened & { q: string; site: string | undefined; show: Show; onShow: (show: Show) => void };

/** What there is for some words. The packs are there at once. The songs take longer, because the sites look for them. */
export function Found({ q, site, show, onShow, ...opened }: FoundProps) {
  const filter = wordFilter(q, site);
  const packs = usePublications(filter);
  const songs = usePublicationSongs(ANY_PACK, filter);
  const packCount = packs.data?.pages[0]?.totalSize;
  const songCount = songs.data?.pages[0]?.totalSize;
  const tabs = [
    { type: "all", name: "All", total: undefined },
    { type: "packs", name: "Packs", total: packCount },
    { type: "songs", name: "Songs", total: songCount },
  ] as const;
  const noPacks = "No pack has these words in its name.";
  const noSongs = "No site has a song with these words.";
  return (
    <>
      <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
        <ResultTabs tabs={tabs} value={show} onChange={onShow} />
        {songs.isPending && (
          <output className="animate-pulse text-muted-foreground">Asking the sites for songs…</output>
        )}
        <FoundLinks q={q} />
      </div>
      <ListBox key={`${filter} ${show}`}>
        {show === "packs" && <PublicationList filter={filter} empty={noPacks} {...opened} />}
        {show === "songs" && <PublicationSongs filter={filter} empty={noSongs} opened={opened} />}
        {show === "all" && (
          <>
            {/* An empty list says why it is empty. */}
            <Few name="Packs" total={Math.max(1, packCount ?? 1)} onAll={() => onShow("packs")}>
              <PublicationList filter={filter} only={FEW} empty={noPacks} {...opened} />
            </Few>
            <Few name="Songs" total={Math.max(1, songCount ?? 1)} onAll={() => onShow("songs")}>
              <PublicationSongs filter={filter} only={FEW} empty={noSongs} opened={opened} />
            </Few>
          </>
        )}
      </ListBox>
    </>
  );
}

/** The events and step artists with these words in their names. */
function FoundLinks({ q }: { q: string }) {
  const events = useFoundEvents(q) ?? [];
  const artists = useFoundStepArtists(q, 5).data?.results ?? [];
  if (events.length + artists.length === 0) return null;
  return (
    <nav aria-label="Events and step artists" className="flex w-full gap-2 overflow-x-auto p-0.5 md:w-auto">
      {events.map(({ path, displayName }) => (
        <Button key={path} asChild variant="outline" className="h-8 px-3">
          <Link to="/discover" search={{ view: "events", event: path }}>
            <CalendarIcon aria-label="Event" />
            {displayName}
          </Link>
        </Button>
      ))}
      {artists.map(({ path, displayName }) => (
        <Button key={path} asChild variant="outline" className="h-8 px-3">
          <Link to="/discover" search={{ view: "artists", artist: path }}>
            <FootprintsIcon aria-label="Step artist" />
            {displayName}
          </Link>
        </Button>
      ))}
    </nav>
  );
}
