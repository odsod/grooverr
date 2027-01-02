import { readFile } from "node:fs/promises";
import { join } from "node:path";

import type { Page } from "@playwright/test";

/**
 * A library for the pictures in the README, with real packs of In The Golf and In The Groove: their names, songs, levels and small banners. The
 * steps and the music are made here, because those of the packs belong to their makers. Only the open song has its real steps.
 */
import packs from "./library.json" with { type: "json" };

type Song = (typeof packs)[number]["songs"][number];

export const SONG_COUNT = packs.flatMap(({ songs }) => songs).length;
/** The song that is open in the pictures. It is the real one, so that its arrows and its radar are. */
export const OPEN = { pack: "In The Groove", song: "Bend Your Mind" };

const banner = (name: string) => readFile(new URL(`banners/${name}.jpg`, import.meta.url));

/** A file of the open song. It belongs to its makers, so it is not in the repo. */
async function realFile(name: string): Promise<Buffer> {
  const pack = process.env.IN_THE_GROOVE;
  if (!pack) throw new Error(`set IN_THE_GROOVE to the folder of the pack "${OPEN.pack}"`);
  const file = await readFile(join(pack, OPEN.song, name));
  if (!name.endsWith(".sm")) return file;
  const text = file.toString("latin1");
  const named = text
    .replace(/#MUSIC:[^;]*;/, "#MUSIC:song.wav;")
    .replace(/#BANNER:[^;]*;/, "#BANNER:banner.png;");
  return Buffer.from(named, "latin1");
}

/** The files of the library, by their paths. */
export async function demoLibrary(): Promise<Record<string, Buffer>> {
  const files: Record<string, Buffer> = {};
  let seed = 7;
  for (const { name, series, year, songs } of packs) {
    const pack = `packs/${name}`;
    files[`${pack}/Pack.ini`] = Buffer.from(
      `[Group]\nVersion=1\nDisplayTitle=${name}\nSeries=${series}\nYear=${year}\nBanner=banner.jpg\nSyncOffset=NULL\n`,
    );
    files[`${pack}/banner.jpg`] = await banner(name);
    for (const [index, song] of songs.entries()) {
      seed += 1;
      files[`${pack}/${index}/song.wav`] = silence(song.seconds);
      if (name === OPEN.pack && song.title === OPEN.song) {
        files[`${pack}/${index}/song.sm`] = await realFile(`${song.title}.sm`);
        files[`${pack}/${index}/banner.png`] = await realFile(`${song.title}-banner.png`);
      } else files[`${pack}/${index}/song.ssc`] = Buffer.from(simfile(song, seed));
    }
  }
  return files;
}

/** Each song is in sync, as if it was measured with its real music. */
export async function useDemoSync(page: Page) {
  const syncMeasurement = { state: "IN_SYNC", offsetSeconds: 0, biasSeconds: 0, confidence: 1 };
  await page.route("**/grooverr.v1.SongService/ListSongs", async (route) => {
    const response = await route.fetch();
    const answer = await response.json();
    const results = answer.results?.map((song: object) => ({ ...song, syncMeasurement }));
    await route.fulfill({ response, json: { ...answer, results } });
  });
}

/** Always the same numbers, so that the pictures change only when the page does. */
function numbers(seed: number) {
  let state = seed * 7919;
  return () => {
    state = (state * 48271) % 2147483647;
    return state / 2147483647;
  };
}

/** Some signs have a meaning in a simfile. */
const escaped = (text: string) => text.replaceAll(/[\\:;#]/g, "\\$&");

function simfile(song: Song, seed: number): string {
  const random = numbers(seed);
  const charts = song.charts.map(([type, difficulty, level]) => {
    const isDouble = type === "DANCE_DOUBLE";
    const notes = steps(Number(level), song, random, isDouble ? 8 : 4);
    return `#NOTEDATA:;\n#STEPSTYPE:${isDouble ? "dance-double" : "dance-single"};\n#DIFFICULTY:${difficulty};\n#METER:${level};\n#RADARVALUES:0,0,0,0,0;\n#NOTES:\n${notes};\n`;
  });
  return `#VERSION:0.83;\n#TITLE:${escaped(song.title)};\n#ARTIST:${escaped(song.artist)};\n#MUSIC:song.wav;\n#BANNER:banner.jpg;\n#OFFSET:0;\n#SAMPLESTART:40;\n#SAMPLELENGTH:15;\n#BPMS:0=${song.bpm};\n${charts.join("")}`;
}

/** Steps that alternate feet, with quiet and busy parts, jumps on some beats and a hold now and then. */
function steps(
  level: number,
  { bpm, seconds }: Song,
  random: () => number,
  columns: number,
): string {
  const measures = Math.floor((seconds * bpm) / 240) - 2;
  const grid = [1, 3, 7, 9].filter((each) => level > each).reduce((notes) => notes * 2, 1);
  let last = 0;
  const rows = 16;
  return Array.from({ length: measures }, (_, measure) => {
    const busy = 0.35 + 0.65 * Math.abs(Math.sin((measure / measures) * Math.PI * 2.5));
    // Only the busiest parts have sixteenths, as a chart of this level has.
    const isFull = busy > (grid === rows ? 0.88 : 0.5);
    const every = rows / Math.max(1, isFull ? grid : grid / 2);
    const lines = Array.from({ length: rows }, () => Array.from({ length: columns }, () => "0"));
    if (measure > 1)
      for (let row = 0; row < rows; row += every) {
        const column = (last + 1 + Math.floor(random() * 3)) % columns;
        const line = lines[row];
        if (!line) continue;
        line[column] = "1";
        if (row % 8 === 0 && grid > 2 && random() < 0.3) line[(column + 2) % columns] = "1";
        last = column;
      }
    if (measure > 1 && every >= 2 && random() < 0.4) {
      const [first, end] = [lines[0], lines[3]];
      const free = first?.indexOf("1") ?? -1;
      if (first && end && free >= 0) {
        [first[free], end[free]] = ["2", "3"];
        // The arrow is held, so no other step is on it.
        for (const line of lines.slice(1, 3)) line[free] = "0";
      }
    }
    return lines.map((line) => line.join("")).join("\n");
  }).join("\n,\n");
}

/** Music that is as long as the song. Nobody hears a picture. */
function silence(seconds: number): Buffer {
  const rate = 4000;
  const size = rate * seconds;
  const header = Buffer.alloc(44);
  header.write("RIFF", 0);
  header.writeUInt32LE(36 + size, 4);
  header.write("WAVEfmt ", 8);
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(1, 20);
  header.writeUInt16LE(1, 22);
  header.writeUInt32LE(rate, 24);
  header.writeUInt32LE(rate, 28);
  header.writeUInt16LE(1, 32);
  header.writeUInt16LE(8, 34);
  header.write("data", 36);
  header.writeUInt32LE(size, 40);
  return Buffer.concat([header, Buffer.alloc(size, 128)]);
}
