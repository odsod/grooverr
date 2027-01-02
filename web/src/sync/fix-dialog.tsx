import { useState } from "react";

import { counted } from "@/components/counted";
import { ErrorNotice } from "@/components/notice";
import { Segments } from "@/components/segments";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import type { Pack } from "@/gen/api/grooverr/v1/pack_pb";
import type { Song } from "@/gen/api/grooverr/v1/song_pb";
import { Sync } from "@/gen/api/grooverr/v1/sync_pb";
import { type Choice, defaultTick, newOffset, notHeard } from "@/sync/choice";
import { SongRuler } from "@/sync/song-ruler";
import { isProbablyItg, LABELS, offsetText, readOffset, syncOf, syncText } from "@/sync/sync-words";
import type { useSyncChanges } from "@/sync/use-sync";

const CHOICES: { value: Choice; name: string; what: string }[] = [
  { value: "measured", name: "Measured", what: "Each song gets the offset that was measured." },
  { value: "itg", name: "9 ms off (ITG)", what: "Each song gets 9 ms less. For a pack made for ITG." },
  { value: "pack", name: "Only the pack", what: "No song changes." },
];

type FixDialogProps = {
  pack: Pack;
  songs: Song[];
  fix: ReturnType<typeof useSyncChanges>["fix"];
  onClose: () => void;
};

/** Shows what a fix of a pack changes, before it does. */
export function FixDialog({ pack, songs, fix, onClose }: FixDialogProps) {
  const isMarked = pack.sync === Sync.NULL_SYNC;
  const off = songs.filter((song) => syncOf(song) === "off");
  // With nothing to fix, a person who comes here wants the exact numbers.
  const [isAdvanced, setIsAdvanced] = useState(isMarked && off.length === 0);
  const [choice, setChoice] = useState<Choice>("measured");
  const [ticks, setTicks] = useState<Record<string, boolean>>({});
  const [typed, setTyped] = useState<Record<string, string>>({});

  const isTicked = (song: Song) => ticks[song.path] ?? defaultTick(song, choice);
  const offsetOf = (song: Song) => {
    const text = typed[song.path];
    return text === undefined ? newOffset(song, choice) : readOffset(text);
  };
  const chosen = songs.filter(isTicked).map((song) => ({ song, offsetSeconds: offsetOf(song) }));
  const ready = chosen.flatMap(({ song, offsetSeconds }) =>
    offsetSeconds === undefined ? [] : [{ song, offsetSeconds }],
  );
  const start = (next: Choice) => {
    setChoice(next);
    setTicks({});
    setTyped({});
  };
  const close = () => {
    // An error belongs to this dialog, and a success to the page.
    if (fix.isError) fix.reset();
    onClose();
  };
  const onTick = (song: Song, isOn: boolean) => setTicks({ ...ticks, [song.path]: isOn });
  const isNothing = isMarked && chosen.length === 0;
  return (
    <Dialog open onOpenChange={close}>
      <DialogContent title={`Fix the sync of ${pack.displayName}`} className={isAdvanced ? "max-w-4xl" : "max-w-xl"}>
        {isAdvanced ? (
          <>
            <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
              <Segments label="New offsets" options={CHOICES} value={choice} onChange={start} />
              <p className="text-muted-foreground">{CHOICES.find(({ value }) => value === choice)?.what}</p>
            </div>
            <OffsetTable
              songs={songs}
              isTicked={isTicked}
              onTick={onTick}
              textOf={(song) => typed[song.path] ?? offsetText(newOffset(song, choice))}
              onType={(song, text) => setTyped({ ...typed, [song.path]: text })}
            />
            <p className="text-muted-foreground">
              Pack.ini: SyncOffset {LABELS[pack.sync]}
              {!isMarked && " → NULL"}
            </p>
          </>
        ) : (
          <Simple songs={songs} off={off} isMarked={isMarked} isTicked={isTicked} onTick={onTick} />
        )}
        {!isMarked && <ListenNote songs={notHeard(songs, isTicked)} />}
        {fix.error && (
          <div className="grid gap-2">
            <p>Nothing was changed.</p>
            <ErrorNotice error={fix.error} />
          </div>
        )}
        <div className="flex flex-wrap items-center justify-between gap-2">
          <Button
            variant="ghost"
            className="text-muted-foreground"
            onClick={() => {
              if (isAdvanced) start("measured");
              setIsAdvanced(!isAdvanced);
            }}
          >
            {isAdvanced ? "Simple" : "Advanced"}
          </Button>
          <Button
            disabled={isNothing || ready.length < chosen.length || fix.isPending}
            onClick={() => fix.mutate({ songs: ready, pack: isMarked ? undefined : pack }, { onSuccess: onClose })}
          >
            {isNothing && "Nothing to fix"}
            {!isNothing && (chosen.length > 0 ? `Fix ${counted(chosen.length, "song")}` : "Fix for ITGmania")}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}

type TicksProps = {
  songs: Song[];
  isTicked: (song: Song) => boolean;
  onTick: (song: Song, isOn: boolean) => void;
};

/** Only the songs that are off, because a pack can have hundreds. The others are behind one press. */
function Simple({ songs, off, isMarked, ...rest }: TicksProps & { off: Song[]; isMarked: boolean }) {
  const others = songs.filter((song) => !off.includes(song));
  if (off.length === 0)
    return (
      <p>
        {songs.every((song) => syncOf(song) === "in")
          ? "The songs of this pack are in time with the music."
          : "No song of this pack is known to be out of sync."}
        {!isMarked &&
          " But ITGmania plays them 9 ms late, because the pack does not say that it is in sync. Grooverr can write that into the pack. No song changes, and you can restore the original later."}
      </p>
    );
  return (
    <>
      <p>
        Grooverr estimates that the arrows of {counted(off.length, "song")} are not in time with the music. It can move
        them, and you can restore the originals later.
      </p>
      <TickList name="Out of sync" songs={off} {...rest} />
      {others.length > 0 && (
        <details>
          <summary className="w-fit cursor-pointer text-muted-foreground">
            {counted(others.length, "song")} {others.length === 1 ? "stays as it is" : "stay as they are"}
          </summary>
          <div className="pt-2">
            <TickList name="Others" songs={others} {...rest} />
          </div>
        </details>
      )}
    </>
  );
}

function TickList({ name, songs, isTicked, onTick }: TicksProps & { name: string }) {
  return (
    // A long list scrolls by itself, so that the button stays in sight.
    <ul
      aria-label={name}
      className="max-h-[40dvh] divide-y overflow-y-auto rounded-lg border bg-card text-card-foreground"
    >
      {songs.map((song) => {
        const { text, note } = syncText(song);
        return (
          <li key={song.path}>
            <label className="flex items-center gap-3 px-3 py-2">
              <input
                type="checkbox"
                checked={isTicked(song)}
                // Without a measurement there is no offset to give it here.
                disabled={syncOf(song) === "unchecked" || syncOf(song) === "cannot"}
                onChange={({ target }) => onTick(song, target.checked)}
                className="size-4 shrink-0 accent-primary"
              />
              <span className="min-w-0 flex-1">
                <span className="block font-medium wrap-anywhere">{song.displayName}</span>
                <span className="block text-xs text-muted-foreground">{song.artist}</span>
              </span>
              <span className="max-w-1/2 text-right wrap-anywhere">
                {text}
                {note && <span className="block text-xs text-muted-foreground">{note}</span>}
              </span>
              <span className="w-28 shrink-0 max-sm:hidden">
                <SongRuler song={song} />
              </span>
            </label>
          </li>
        );
      })}
    </ul>
  );
}

type OffsetTableProps = TicksProps & { textOf: (song: Song) => string; onType: (song: Song, text: string) => void };

function OffsetTable({ songs, isTicked, onTick, textOf, onType }: OffsetTableProps) {
  return (
    <div className="max-h-[50dvh] overflow-auto rounded-lg border bg-card text-card-foreground">
      <table aria-label="Offsets" className="w-full min-w-xl">
        <thead className="sticky top-0 z-10 border-b bg-card text-left font-display text-muted-foreground">
          <tr>
            <th className="p-2">
              <span className="sr-only">Change</span>
            </th>
            <th className="p-2">Song</th>
            <th className="p-2">Sync</th>
            <th className="p-2 text-right whitespace-nowrap">Offset now</th>
            <th className="p-2 text-right whitespace-nowrap">New offset</th>
          </tr>
        </thead>
        <tbody className="divide-y">
          {songs.map((song) => {
            const { text, note } = syncText(song);
            const isOn = isTicked(song);
            return (
              <tr key={song.path}>
                <td className="p-2">
                  <input
                    type="checkbox"
                    aria-label={`Change ${song.displayName}`}
                    checked={isOn}
                    onChange={({ target }) => onTick(song, target.checked)}
                    className="size-4 accent-primary"
                  />
                </td>
                <td className="p-2 font-medium wrap-anywhere">{song.displayName}</td>
                <td className="p-2">
                  {text}
                  <span className="block text-xs text-muted-foreground">
                    {isProbablyItg(song) ? "probably ITG" : note}
                  </span>
                </td>
                <td className="p-2 text-right tabular-nums">{offsetText(song.offsetSeconds)}</td>
                <td className="p-2 text-right tabular-nums">
                  {isOn ? (
                    <Input
                      inputMode="decimal"
                      aria-label={`New offset of ${song.displayName}`}
                      aria-invalid={readOffset(textOf(song)) === undefined}
                      value={textOf(song)}
                      onChange={({ target }) => onType(song, target.value)}
                      className="ml-auto w-24 text-right"
                    />
                  ) : (
                    <span className="text-muted-foreground">stays</span>
                  )}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

const WHY = { off: "not chosen", unsure: "not sure", unchecked: "not checked yet", cannot: "cannot check", in: "" };

/** The songs that nobody knows to be right, and that the new label of the pack moves in ITGmania. */
function ListenNote({ songs }: { songs: Song[] }) {
  if (songs.length === 0) return null;
  const isOne = songs.length === 1;
  const names = songs.map((song) => `${song.displayName} (${WHY[syncOf(song)]})`).join(", ");
  return (
    <output className="block rounded-md border border-l-4 border-l-primary bg-card px-3 py-2">
      <p className="font-medium wrap-anywhere">
        Listen to {isOne ? "this song" : `these ${songs.length} songs`} yourself: {names}.
      </p>
      <p className="text-muted-foreground">
        {isOne ? "It does" : "They do"} not change, but ITGmania will play {isOne ? "its" : "their"} arrows 9 ms earlier
        than before.
      </p>
    </output>
  );
}
