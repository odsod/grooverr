import { FEW, Few } from "@/components/few";
import { ErrorNotice, Notice } from "@/components/notice";
import { ListBox, Loading } from "@/components/page";
import { ResultTabs } from "@/components/result-tabs";
import { ofRelease } from "@/discover/offer";
import { type Opened, PackOffers, SongOffers } from "@/discover/release-rows";
import type { DiscoverSearch } from "@/discover/search";
import { Unreachable } from "@/discover/unreachable";
import { useFoundReleases } from "@/discover/use-releases";
import { Release_Type } from "@/gen/api/grooverr/v1/release_pb";

type Show = NonNullable<DiscoverSearch["show"]>;
type FoundOffersProps = Opened & { q: string; site: string | undefined; show: Show; onShow: (show: Show) => void };

/** What the sites have for some words, with a tab for each type. */
export function FoundOffers({ q, site, show, onShow, ...opened }: FoundOffersProps) {
  const { data, error, isFetching } = useFoundReleases(q, site);
  if (error) return <ErrorNotice error={error} />;
  if (!data) return <Loading />;
  const ofType = (type: Release_Type) =>
    data.results.filter((each) => each.type === type).map((each) => ofRelease(each));
  const packs = ofType(Release_Type.PACK);
  const songs = ofType(Release_Type.SONG);
  const tabs = [
    { type: "all", name: "All", total: undefined },
    { type: "packs", name: "Packs", total: packs.length },
    { type: "songs", name: "Songs", total: songs.length },
  ] as const;
  return (
    <>
      <div className="flex flex-wrap items-center gap-x-6 gap-y-2">
        <ResultTabs tabs={tabs} value={show} onChange={onShow} />
        {/* What was found before stays until the sites answer. */}
        {isFetching && <span className="animate-pulse text-muted-foreground">Asking the sites…</span>}
        <Unreachable sites={data.unreachable} read={data.results} />
      </div>
      {packs.length + songs.length === 0 ? (
        <Notice title="Nothing found">
          {site === undefined ? "No site has a pack or a song" : "This site has no pack and no song"} with these words.
        </Notice>
      ) : (
        <ListBox>
          {show === "all" && (
            <>
              <Few name="Packs" total={packs.length} onAll={() => onShow("packs")}>
                <PackOffers offers={packs.slice(0, FEW)} {...opened} />
              </Few>
              <Few name="Songs" total={songs.length} onAll={() => onShow("songs")}>
                <SongOffers offers={songs.slice(0, FEW)} withSites {...opened} />
              </Few>
            </>
          )}
          {show === "packs" && <PackOffers offers={packs} {...opened} />}
          {show === "songs" && <SongOffers offers={songs} withSites {...opened} />}
        </ListBox>
      )}
    </>
  );
}
