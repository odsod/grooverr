import {
  type Song,
  Song_AudioFormat as AudioFormat,
  Song_SyncMeasurement_State as State,
} from "@/gen/api/grooverr/v1/song_pb";
import { Sync } from "@/gen/api/grooverr/v1/sync_pb";

/** `unchecked` comes by itself. `cannot` has a problem, such as no music. */
export type SyncState = "in" | "off" | "unsure" | "unchecked" | "cannot";

/** What `Pack.ini` says. Only "Details" and "Advanced" have these words. */
export const LABELS = {
  [Sync.SYNC_UNSPECIFIED]: "not set",
  [Sync.SYNC_UNKNOWN]: "not set",
  [Sync.NULL_SYNC]: "NULL",
  [Sync.ITG_SYNC]: "ITG",
};

/** The format of the music. A song without music has none. */
export const FORMATS = {
  [AudioFormat.AUDIO_FORMAT_UNSPECIFIED]: undefined,
  [AudioFormat.AUDIO_FORMAT_UNKNOWN]: "unknown format",
  [AudioFormat.OGG_VORBIS]: "Ogg Vorbis",
  [AudioFormat.MP3]: "MP3",
  [AudioFormat.WAV]: "WAV",
  [AudioFormat.FLAC]: "FLAC",
  [AudioFormat.OPUS]: "Opus",
};

export function syncOf({ syncMeasurement }: Song): SyncState {
  switch (syncMeasurement?.state) {
    case undefined:
      return "unchecked";
    case State.IN_SYNC:
      return "in";
    case State.OUT_OF_SYNC:
      return "off";
    case State.UNCERTAIN:
      return "unsure";
    default:
      return "cannot";
  }
}

/** Such as `9 ms early`. */
function awayText(song: Song): string {
  const seconds = song.syncMeasurement?.biasSeconds ?? 0;
  return `${milliseconds(seconds)} ms ${seconds > 0 ? "early" : "late"}`;
}

function milliseconds(seconds: number): number {
  return Math.round(Math.abs(seconds) * 1000);
}

/** What a song says about its sync, and a quieter note. */
export function syncText(song: Song): { text: string; note: string } {
  const state = syncOf(song);
  switch (state) {
    case "in":
      return { text: "In sync", note: song.corrected ? "fixed" : "" };
    case "off":
      return { text: `Arrows ${awayText(song)}`, note: "" };
    case "unsure":
      return { text: "Not sure", note: `maybe ${awayText(song)}` };
    case "unchecked":
      return { text: "Not checked yet", note: "" };
    default:
      return { text: "Cannot check", note: problemText(song) };
  }
}

/** Why it has no measurement, such as `has no music file`. The path of the file says nothing to a player. */
function problemText({ syncMeasurement }: Song): string {
  const [problem] = syncMeasurement?.problems ?? [];
  return problem?.message.replace(`\`${problem.file}\` `, "").replace(/\.$/, "") ?? "";
}

/** The songs of a pack made for In The Groove are about 9 ms early. */
export function isProbablyItg(song: Song): boolean {
  const bias = song.syncMeasurement?.biasSeconds ?? 0;
  return syncOf(song) === "off" && bias >= 0.005 && bias <= 0.013;
}

/** With the sign of the typographers, such as `−0.377`. */
export function offsetText(seconds: number): string {
  return seconds
    .toFixed(3)
    .replace(/^-(0\.000)$/, "$1")
    .replace("-", "−");
}

/** Reads what a person typed, to 1 ms, or nothing if it is no number. */
export function readOffset(text: string): number | undefined {
  const typed = text.trim().replace("−", "-").replace(",", ".");
  const seconds = Number(typed);
  return typed === "" || !Number.isFinite(seconds) ? undefined : toMilliseconds(seconds);
}

/** Without `-0`. */
export function toMilliseconds(seconds: number): number {
  return Math.round(seconds * 1000) / 1000 + 0;
}

/** What another offset does to the arrows. */
export function moveText(from: number, to: number): string {
  const moved = milliseconds(to - from);
  // A smaller offset is a later arrow.
  return moved === 0 ? "Does not move the arrows." : `Moves the arrows ${moved} ms ${to < from ? "later" : "earlier"}.`;
}

/** What a pack says about all its songs, and if there is something to fix. */
export function packSyncText(songs: Song[], label: Sync): { text: string; isToFix: boolean } {
  const count = (state: SyncState) => songs.filter((song) => syncOf(song) === state).length;
  const [off, unsure, unchecked, cannot] = [count("off"), count("unsure"), count("unchecked"), count("cannot")];
  const isMarked = label === Sync.NULL_SYNC;
  const all = songs.length.toLocaleString("en");
  const word = songs.length === 1 ? "song" : "songs";
  if (off > 0) return { text: `${off} of ${all} ${word} out of sync`, isToFix: true };
  if (unchecked > 0) return { text: `${songs.length - unchecked} of ${all} ${word} checked`, isToFix: false };
  const open = [unsure > 0 && `${unsure} not sure`, cannot > 0 && `${cannot} cannot be checked`].filter(Boolean);
  if (count("in") === 0) return { text: open.join(" · "), isToFix: false };
  if (isMarked) {
    const fixed = songs.filter((song) => song.corrected && syncOf(song) === "in").length;
    const first = fixed > 0 ? `${fixed} ${fixed === 1 ? "song" : "songs"} fixed` : "In sync";
    return { text: [first, ...open].join(" · "), isToFix: false };
  }
  if (open.length === 0) return { text: "In sync, but 9 ms late in ITGmania", isToFix: true };
  return { text: ["No problem found", ...open].join(" · "), isToFix: true };
}
