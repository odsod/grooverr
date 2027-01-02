import { isFieldSet } from "@bufbuild/protobuf";
import { timestampDate } from "@bufbuild/protobuf/wkt";
import { createColumnHelper } from "@tanstack/react-table";
import { ExternalLinkIcon, EyeIcon } from "lucide-react";

import { UNKNOWN } from "@/charts/format";
import { counted } from "@/components/counted";
import { ErrorNotice } from "@/components/notice";
import type { Features } from "@/components/table/features";
import { Table, TableHeading, TableRow } from "@/components/table/table";
import { useColumns } from "@/components/table/use-columns";
import { Button } from "@/components/ui/button";
import { dayText } from "@/discover/format";
import { useSiteNames } from "@/discover/use-catalogue";
import { type SiteProfile, SiteProfile_State, SiteProfileSchema } from "@/gen/api/grooverr/v1/site_profile_pb";
import { aboutText, stateText } from "@/players/site-profile-words";
import { isReading, useSiteProfile, useSiteProfileChanges } from "@/players/use-site-profiles";
import { useIsEditor } from "@/playlists/use-can-change";

type PlayerLine = { player: SiteProfile; site: string };

const helper = createColumnHelper<Features, PlayerLine>();

/** Not each site says it. */
const hasPlayCount = (player: SiteProfile) => isFieldSet(player, SiteProfileSchema.field.playCount);

const lastOf = ({ player: { lastReceiveTime } }: PlayerLine) => (lastReceiveTime ? dayText(lastReceiveTime) : "");

const COLUMNS = helper.columns([
  helper.accessor(({ player }) => player.displayName, {
    id: "display_name",
    header: "Player",
    enableHiding: false,
    meta: {
      width: 10,
      isName: true,
      words: ({ player }) =>
        isReading(player) || player.state === SiteProfile_State.FAILED ? (stateText(player) ?? "") : "",
    },
  }),
  helper.accessor(({ site }) => site, {
    id: "site",
    header: "Site",
    meta: { width: 7, words: ({ site }) => site },
  }),
  helper.accessor(({ player }) => (hasPlayCount(player) ? player.playCount.toLocaleString("en") : UNKNOWN), {
    id: "play_count",
    header: "Plays",
    meta: {
      width: 5,
      align: "right",
      words: ({ player }) => (hasPlayCount(player) ? counted(player.playCount, "play") : ""),
    },
  }),
  helper.accessor(lastOf, {
    id: "last_receive_time",
    header: "Last play",
    meta: { width: 6, align: "right", words: lastOf },
    cell: ({ row, getValue }) => {
      const { lastReceiveTime } = row.original.player;
      return lastReceiveTime && <time dateTime={timestampDate(lastReceiveTime).toISOString()}>{getValue()}</time>;
    },
  }),
]);

/** Players of the sites. Those that Grooverr reads lead to what they played. */
export function PlayerList({ players }: { players: SiteProfile[] }) {
  const { watch } = useSiteProfileChanges();
  const canWatch = useIsEditor();
  const nameOf = useSiteNames();
  const { table, layout, menu, measure } = useColumns({
    kind: "site-profiles",
    columns: COLUMNS,
    rows: players.map((player) => ({ player, site: nameOf(player.path.split("/profiles/")[0] ?? "") })),
    getRowId: ({ player }) => player.path,
    actions: 9.25,
  });
  return (
    <>
      {watch.error && <ErrorNotice error={watch.error} />}
      {!canWatch && <p className="p-3 text-muted-foreground">Only an Editor can choose who shows here.</p>}
      <Table ref={measure} aria-label="Players">
        <TableHeading table={table} layout={layout} menu={menu} />
        <tbody className="block">
          {table.getRowModel().rows.map((row) => {
            const { player } = row.original;
            const isRead = player.state !== SiteProfile_State.STATE_UNSPECIFIED;
            return (
              <TableRow
                key={row.id}
                row={row}
                layout={layout}
                {...(isRead && { link: { show: "songs", player: row.id } })}
                actions={
                  <PlayerButtons
                    player={player}
                    isSaving={watch.isPending}
                    onWatch={(monitored) => watch.mutate({ path: row.id, monitored })}
                  />
                }
              />
            );
          })}
        </tbody>
      </Table>
    </>
  );
}

type PlayerButtonsProps = { player: SiteProfile; isSaving: boolean; onWatch: (monitored: boolean) => void };

function PlayerButtons({ player, isSaving, onWatch }: PlayerButtonsProps) {
  const { displayName, pageUrl, monitored } = player;
  const canWatch = useIsEditor();
  return (
    <span className="flex gap-1">
      <Button asChild variant="ghost" size="icon">
        <a href={pageUrl} target="_blank" rel="noreferrer" aria-label={`Page of ${displayName}`}>
          <ExternalLinkIcon />
        </a>
      </Button>
      <Button
        variant="outline"
        className="w-27 px-2 aria-pressed:border-primary aria-pressed:bg-accent"
        aria-label={`Watch ${displayName}`}
        aria-pressed={monitored}
        disabled={!canWatch || isSaving}
        onClick={() => onWatch(!monitored)}
      >
        <EyeIcon />
        {monitored ? "Watching" : "Watch"}
      </Button>
    </span>
  );
}

/** Who it is whose songs show, and if there can be more soon. */
export function OpenedPlayer({ path }: { path: string }) {
  const { data: player } = useSiteProfile(path);
  if (!player) return null;
  return (
    <div className="flex flex-wrap items-center gap-x-4 text-muted-foreground">
      <p>{[aboutText(player), stateText(player)].filter(Boolean).join(". ")}</p>
      <Button asChild variant="ghost" className="h-8 px-2">
        <a href={player.pageUrl} target="_blank" rel="noreferrer">
          <ExternalLinkIcon />
          Page
        </a>
      </Button>
    </div>
  );
}
