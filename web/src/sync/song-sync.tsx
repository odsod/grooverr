import { useId, useState } from "react";

import { ErrorNotice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import { type Song, Song_AudioFormat as AudioFormat } from "@/gen/api/grooverr/v1/song_pb";
import { Sync } from "@/gen/api/grooverr/v1/sync_pb";
import { useIsEditor } from "@/playlists/use-can-change";
import { bitrateText, formatText } from "@/songs/audio";
import { FixDialog } from "@/sync/fix-dialog";
import { FixResult } from "@/sync/fix-result";
import { RestoreDialog } from "@/sync/restore-dialog";
import { SongRuler } from "@/sync/song-ruler";
import { isProbablyItg, LABELS, moveText, offsetText, readOffset, syncOf, syncText } from "@/sync/sync-words";
import { usePack, useSongsOfPack, useSyncChanges } from "@/sync/use-sync";

/** If the arrows of a song are in time with its music, and what a person can do about it. */
export function SongSync({ song }: { song: Song }) {
  const pack = usePack(song.pack);
  const canChange = useIsEditor();
  const changes = useSyncChanges();
  const { fix } = changes;
  const [dialog, setDialog] = useState<{ ask: number } | "pack" | "restore">();
  const close = () => setDialog(undefined);
  const write = (offsetSeconds: number) => fix.mutate({ songs: [{ song, offsetSeconds }], pack: undefined });
  // In a pack that says that it is in sync, one right song is right in each game.
  const set = (offsetSeconds: number) =>
    pack?.sync === Sync.NULL_SYNC ? write(offsetSeconds) : setDialog({ ask: offsetSeconds });
  return (
    <>
      <SongSyncCard
        song={song}
        pack={pack}
        onSet={canChange && pack && !fix.isPending ? set : undefined}
        onRestore={canChange && song.corrected ? () => setDialog("restore") : undefined}
      />
      {fix.error && dialog !== "pack" && <ErrorNotice error={fix.error} />}
      <FixResult {...changes} />
      {typeof dialog === "object" && (
        <WholePackQuestion
          name={song.displayName}
          onSong={() => {
            write(dialog.ask);
            close();
          }}
          onPack={() => setDialog("pack")}
          onClose={close}
        />
      )}
      {dialog === "pack" && pack && <WholePack pack={pack} fix={fix} onClose={close} />}
      {dialog === "restore" && <RestoreDialog of={{ song }} restore={changes.restore} onClose={close} />}
    </>
  );
}

function WholePack({ pack, ...rest }: Omit<Parameters<typeof FixDialog>[0], "songs">) {
  const { data: songs } = useSongsOfPack(pack.path);
  return songs ? <FixDialog pack={pack} songs={songs} {...rest} /> : null;
}

type WholePackQuestionProps = { name: string; onSong: () => void; onPack: () => void; onClose: () => void };

function WholePackQuestion({ name, onSong, onPack, onClose }: WholePackQuestionProps) {
  return (
    <Dialog open onOpenChange={onClose}>
      <DialogContent title="Fix the whole pack?">
        <p>
          ITGmania moves all songs of this pack by 9 ms. If you fix only {name}, it is right in DeadSync, but 9 ms late
          in ITGmania.
        </p>
        <div className="flex flex-wrap justify-end gap-2">
          <Button variant="outline" onClick={onSong}>
            Only this song
          </Button>
          <Button onClick={onPack}>Fix the whole pack…</Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}

type SongSyncCardProps = {
  song: Song;
  /** Not there while it is read. */
  pack: Pack | undefined;
  /** Gives the song another offset. Not set for a person who cannot, or while it is written. */
  onSet: ((offsetSeconds: number) => void) | undefined;
  onRestore: (() => void) | undefined;
};

export function SongSyncCard({ song, pack, onSet, onRestore }: SongSyncCardProps) {
  const state = syncOf(song);
  const { text, note } = syncText(song);
  const suggested = song.syncMeasurement?.offsetSeconds;
  return (
    <section aria-label="Sync" className="grid gap-2 border-t pt-3">
      <div className="flex justify-between gap-4">
        <h3 className="text-muted-foreground">Sync</h3>
        <output className="text-right wrap-anywhere">
          <span className="font-medium">{text}</span>
          {note && <span className="text-muted-foreground"> · {note}</span>}
        </output>
      </div>
      <SongRuler song={song} withWords />
      {state === "unsure" && (
        <p className="text-xs text-muted-foreground">
          {song.audioFormat === AudioFormat.MP3
            ? "The music is an MP3, and those are often measured wrong. Listen to it yourself."
            : "This is only a guess. Listen to it yourself."}
        </p>
      )}
      {(state === "in" || state === "off") && (
        <p className="text-xs text-muted-foreground">Estimated from the music.</p>
      )}
      <div className="flex flex-wrap gap-2 empty:hidden">
        {state === "off" && suggested !== undefined && onSet && (
          <Button variant="outline" size="small" onClick={() => onSet(suggested)}>
            Fix sync
          </Button>
        )}
        {onRestore && (
          <Button variant="ghost" size="small" onClick={onRestore}>
            Restore original…
          </Button>
        )}
      </div>
      <details>
        <summary className="w-fit cursor-pointer text-muted-foreground">Details</summary>
        {/* After each change, the field starts again with the new offset. */}
        <Details key={song.offsetSeconds} song={song} pack={pack} onSet={onSet} />
      </details>
    </section>
  );
}

function Details({ song, pack, onSet }: Omit<SongSyncCardProps, "onRestore">) {
  const { offsetSeconds, syncMeasurement } = song;
  const [typed, setTyped] = useState(offsetText(offsetSeconds));
  const own = readOffset(typed);
  const id = useId();
  const isMeasured = syncMeasurement && syncMeasurement.problems.length === 0;
  const [format, bitrate] = [formatText(song), bitrateText(song)];
  const facts = [
    format && ["Format", format],
    bitrate && ["Bitrate", bitrate],
    ["Offset in the file", `${offsetText(offsetSeconds)} s`],
    isMeasured && ["Measured offset", `${offsetText(syncMeasurement.offsetSeconds)} s`],
    isMeasured && ["How clear", `${Math.round(syncMeasurement.confidence * 100)}%`],
    isProbablyItg(song) && ["Made for", "probably ITG"],
    pack && ["Pack.ini", LABELS[pack.sync]],
  ].filter((fact) => Array.isArray(fact));
  return (
    <div className="grid gap-2 pt-2">
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
        {facts.map(([name, value]) => (
          <div key={name} className="contents">
            <dt className="text-muted-foreground">{name}</dt>
            <dd className="text-right tabular-nums">{value}</dd>
          </div>
        ))}
      </dl>
      {onSet && (
        <form
          className="grid gap-1"
          onSubmit={(event) => {
            event.preventDefault();
            if (own !== undefined) onSet(own);
          }}
        >
          <div className="flex items-center gap-2">
            <label htmlFor={id} className="flex-1 text-muted-foreground">
              Your own
            </label>
            <Input
              id={id}
              inputMode="decimal"
              value={typed}
              aria-invalid={own === undefined}
              onChange={({ target }) => setTyped(target.value)}
              className="w-24 text-right tabular-nums"
            />
            <Button type="submit" variant="outline" disabled={own === undefined || moved(offsetSeconds, own) === 0}>
              Set
            </Button>
          </div>
          <output className="text-xs text-muted-foreground">
            {own === undefined ? "Type a number of seconds, such as −0.012." : moveText(offsetSeconds, own)}
          </output>
        </form>
      )}
    </div>
  );
}

function moved(from: number, to: number): number {
  return Math.round(Math.abs(to - from) * 1000);
}
