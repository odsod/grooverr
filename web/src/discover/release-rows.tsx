import { cn } from "cn";
import { ChevronRightIcon } from "lucide-react";

import { ErrorNotice } from "@/components/notice";
import { Loading } from "@/components/page";
import { GetButton } from "@/discover/get-button";
import { type Offer, ofRelease, siteOf } from "@/discover/offer";
import { columnsOf, PopularityHeadings, PopularityOf } from "@/discover/popularity";
import { SiteBadge } from "@/discover/site-badge";
import type { Wanted } from "@/discover/use-downloads";
import { usePackReleaseSongs, useSiteNames } from "@/discover/use-releases";

/** What is open, and how to open or get something else. */
export type Opened = {
  pack: string | undefined;
  onPack: (pack: string | undefined) => void;
  song: string | undefined;
  onSong: (song: string | undefined) => void;
  onGet: (wanted: Wanted) => void;
};

const ROW =
  "wheel relative flex min-h-14 items-center gap-3 border-b px-3 py-1.5 hover:bg-muted has-[>button[aria-current=true]]:bg-accent";
/** The whole row takes the press, but what is above it, such as "Get". */
const OPEN =
  "min-w-0 flex-1 cursor-pointer text-left outline-none after:absolute after:inset-0 after:rounded-[inherit] focus-visible:after:outline-2 focus-visible:after:outline-ring";

/** Packs that open to their songs, as in the library. */
export function PackOffers({ offers, ...opened }: Opened & { offers: Offer[] }) {
  const columns = columnsOf(offers);
  return (
    <>
      <PopularityHeadings {...columns} />
      <ul>
        {offers.map((offer) => {
          const [release] = offer.releases;
          const isOpen = release === opened.pack;
          return (
            <li key={release}>
              <div className={cn(ROW, isOpen && "bg-accent")}>
                <ChevronRightIcon className={cn("size-4 shrink-0 transition-transform", isOpen && "rotate-90")} />
                <button
                  type="button"
                  aria-expanded={isOpen}
                  onClick={() => opened.onPack(isOpen ? undefined : release)}
                  className={OPEN}
                >
                  <OfferText offer={offer} withSites />
                </button>
                <PopularityOf offer={offer} {...columns} />
                <span className="relative">
                  <GetButton offer={offer} onGet={opened.onGet} />
                </span>
              </div>
              {isOpen && <SongsOf {...opened} pack={release} />}
            </li>
          );
        })}
      </ul>
    </>
  );
}

function SongsOf({ pack, ...opened }: Omit<Opened, "pack"> & { pack: string }) {
  const { data: songs, error } = usePackReleaseSongs(pack);
  return (
    <div className="border-l-4 border-primary">
      {error && <ErrorNotice error={error} />}
      {!songs && !error && <Loading />}
      {songs?.length === 0 && (
        <p className="border-b px-3 py-3 text-muted-foreground">The site does not say which songs are in this pack.</p>
      )}
      {songs && songs.length > 0 && <SongOffers offers={songs.map((song) => ofRelease(song, true))} {...opened} />}
    </div>
  );
}

type SongOffersProps = Pick<Opened, "song" | "onSong" | "onGet"> & {
  offers: Offer[];
  /** For songs of many packs. */
  withSites?: boolean;
};

export function SongOffers({ offers, withSites = false, song, onSong, onGet }: SongOffersProps) {
  return (
    <ul>
      {offers.map((offer) => {
        const [release] = offer.releases;
        return (
          <li key={release} className={ROW}>
            <button type="button" aria-current={release === song} onClick={() => onSong(release)} className={OPEN}>
              <OfferText offer={offer} withSites={withSites} />
            </button>
            <span className="relative">
              <GetButton offer={offer} onGet={onGet} />
            </span>
          </li>
        );
      })}
    </ul>
  );
}

function OfferText({ offer: { name, releases, about, aboutShort }, withSites }: { offer: Offer; withSites: boolean }) {
  const nameOf = useSiteNames();
  return (
    <>
      <span className="block truncate font-medium">{name}</span>
      <span className="flex items-center gap-1.5 text-xs text-muted-foreground">
        {withSites && releases.map((release) => <SiteBadge key={release} name={nameOf(siteOf(release))} />)}
        <span className="truncate md:hidden">{aboutShort}</span>
        <span className="hidden truncate md:inline">{about}</span>
      </span>
    </>
  );
}
