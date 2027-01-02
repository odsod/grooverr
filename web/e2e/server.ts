import { type ChildProcess, spawn } from "node:child_process";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { createInterface } from "node:readline";

import { test as base, expect, type Page } from "@playwright/test";

const PROGRAM = resolve(import.meta.dirname, "../../target/debug/grooverr");
export const PASSWORD = "correct horse";
/** The path of the song folder that each server has after `setUp`. */
export const SONG_FOLDER = "song-folders/packs-3e784f";

/** A song that nobody has made, with an easy and a hard chart. `Ten Pack` is in `Ten Series`, and without `pack` it has none. */
export type TestSong = { title: string; artist: string; easy: number; hard: number; pack?: string };

/** The file of one more song, for a pack that comes later. */
export const SLOW_TIDE = `#TITLE:Slow Tide;
#ARTIST:Ada Reef;
#OFFSET:0;
#BPMS:0=120;
#NOTES:
dance-single:
:
Hard:
6:
0,0,0,0,0:
1001
0110
1001
0110
;
`;

/** Twenty seconds of a quiet tone, as a WAV file. */
export function tone(): Buffer {
  const rate = 8000;
  const samples = Buffer.from(Array.from({ length: 20 * rate }, (_, at) => 128 + Math.round(9 * Math.sin(at / 3))));
  const header = Buffer.alloc(44);
  header.write("RIFF", 0);
  header.writeUInt32LE(36 + samples.length, 4);
  header.write("WAVEfmt ", 8);
  header.writeUInt32LE(16, 16);
  header.writeUInt16LE(1, 20);
  header.writeUInt16LE(1, 22);
  header.writeUInt32LE(rate, 24);
  header.writeUInt32LE(rate, 28);
  header.writeUInt16LE(1, 32);
  header.writeUInt16LE(8, 34);
  header.write("data", 36);
  header.writeUInt32LE(samples.length, 40);
  return Buffer.concat([header, samples]);
}

/** Ten seconds of silence, as an MP3 with the header of LAME. A browser leaves out the first 2257 samples, and the game does not. */
export function silentMp3(): Buffer {
  const frame = Buffer.alloc(417);
  frame.writeUInt32BE(0xfffb9000, 0);
  const header = Buffer.from(frame);
  header.write("Info", 36);
  header.write("LAME3.100", 44);
  header.writeUIntBE(0x240211, 65, 3);
  return Buffer.concat([header, ...Array.from({ length: 383 }, () => frame)]);
}

/** A program of its own for one test, with its own folder, database and port. */
export type Grooverr = {
  url: string;
  /** Calls a method as the first user. */
  call: (method: string, request: object) => Promise<Record<string, unknown>>;
  /** Makes the first user, who has a player, without the page. */
  setUp: () => Promise<void>;
  /** Writes files into its folder as the game does, by their paths, and starts it again so that it reads them now. */
  addFiles: (files: Record<string, Buffer>) => Promise<void>;
};

export const test = base.extend<{ songs: { list: TestSong[] }; grooverr: Grooverr }>({
  songs: [
    {
      list: [
        { title: "Neon Harbor", artist: "Kite Parade", easy: 3, hard: 9 },
        { title: "Paper Comet", artist: "Ida Volt", easy: 5, hard: 10 },
        { title: "Glass Runner", artist: "The Low Tides", easy: 4, hard: 12 },
      ],
    },
    { option: true },
  ],
  grooverr: async ({ songs: { list: songs } }, provide) => {
    const folder = await mkdtemp(join(tmpdir(), "grooverr-e2e-"));
    await mkdir(join(folder, "config"));
    const packs = join(folder, "packs");
    await Promise.all(
      songs.map((song, index) => writeSong(join(packs, song.pack ?? "Made-up Pack", song.title), song, index)),
    );
    await Promise.all(songs.map(({ pack }) => writePack(packs, pack)));
    let { process, url } = await start(folder, "0");
    const call = caller(url);
    const setUp = async () => {
      await call("UserService/CreateUser", { id: "alice", user: { password: PASSWORD } });
      await call("SessionService/CreateSession", { parent: "users/alice", session: { password: PASSWORD } });
      await mkdir(join(folder, "save/profiles"), { recursive: true });
      await call("GameService/CreateGame", { game: { type: "DEADSYNC", directory: folder, displayName: "Game" } });
      const player = await call("PlayerService/CreatePlayer", { player: { displayName: "Alice" } });
      const access = { path: "users/alice/access", userAccess: { player: player.path } };
      await call("UserService/UpdateUserAccess", access);
      await call("SongFolderService/CreateSongFolder", { songFolder: { directory: packs, displayName: "Packs" } });
      const count = async () => (await call("SongService/ListSongs", { parent: "packs/-" })).totalSize;
      await expect.poll(count, { timeout: 15_000 }).toBe(songs.length);
    };
    const stop = async () => {
      process.kill("SIGTERM");
      await new Promise((done) => process.once("exit", done));
    };
    const addFiles = async (files: Record<string, Buffer>) => {
      await stop();
      for (const [path, content] of Object.entries(files)) {
        await mkdir(dirname(join(folder, path)), { recursive: true });
        await writeFile(join(folder, path), content);
      }
      ({ process } = await start(folder, new URL(url).port));
    };
    await provide({ url, call, setUp, addFiles });
    await stop();
    await rm(folder, { recursive: true });
  },
  baseURL: async ({ grooverr }, provide) => provide(grooverr.url),
  // A made-up answer that is still on its way when the test ends is done before the page closes.
  page: async ({ page }, provide) => {
    await provide(page);
    await page.unrouteAll({ behavior: "wait" });
  },
});

/** The program says in its log on which port it runs. */
async function start(folder: string, port: string): Promise<{ process: ChildProcess; url: string }> {
  // No test asks a real site: nothing is read in the background, and nothing answers at the proxy.
  const nowhere = "http://127.0.0.1:9";
  const env = {
    GROOVERR_CONFIG_DIR: join(folder, "config"),
    GROOVERR_DATA_DIR: folder,
    GROOVERR_PORT: port,
    GROOVERR_CATALOGUE: "off",
    HTTP_PROXY: nowhere,
    HTTPS_PROXY: nowhere,
  };
  const child = spawn(PROGRAM, { env, stdio: ["ignore", "pipe", "inherit"] });
  const lines: string[] = [];
  for await (const line of createInterface({ input: child.stdout })) {
    lines.push(line);
    const found = /address=\S+:(\d+)/.exec(line)?.[1];
    if (found !== undefined) {
      child.stdout.resume();
      return { process: child, url: `http://localhost:${found}` };
    }
  }
  throw new Error(`Grooverr did not start:\n${lines.join("\n")}`);
}

/** Calls as a browser does, with the cookie of the last login. */
function caller(url: string): Grooverr["call"] {
  let cookie = "";
  return async (method, request) => {
    const response = await fetch(`${url}/grooverr.v1.${method}`, {
      method: "POST",
      headers: { "Content-Type": "application/json", Origin: url, Cookie: cookie },
      body: JSON.stringify(request),
    });
    const answer = await response.text();
    if (!response.ok) throw new Error(`${method}: ${answer}`);
    cookie = response.headers.getSetCookie()[0]?.split(";")[0] ?? cookie;
    const value: Record<string, unknown> = JSON.parse(answer);
    return value;
  };
}

/** Only a pack with a series needs a `Pack.ini`. */
async function writePack(packs: string, pack: TestSong["pack"]) {
  if (pack === undefined) return;
  const series = pack.replace(/ Pack$/, " Series");
  await writeFile(join(packs, pack, "Pack.ini"), `[Group]\nVersion=1\nDisplayTitle=${pack}\nSeries=${series}\n`);
}

/** The arrows depend on the index, because two charts with the same arrows are one chart. */
async function writeSong(folder: string, { title, artist, easy, hard }: TestSong, index: number) {
  const row = (part: number) => ["1000", "0100", "0010", "0001"][Math.floor(index / 4 ** part) % 4];
  const arrows = Array.from({ length: 8 }, (_, part) => row(part)).join("\n");
  const chart = (slot: string, level: number, end: string) =>
    `#NOTES:\ndance-single:\n:\n${slot}:\n${level}:\n0,0,0,0,0:\n${arrows}\n,\n${end}\n0000\n0000\n0000\n;\n`;
  // Each song has the same level in doubles, on the left pad only.
  const wide = arrows.replaceAll(/$/gm, "0000");
  const doubles = `#NOTES:\ndance-double:\n:\nHard:\n6:\n0,0,0,0,0:\n${wide}\n;\n`;
  const header = `#TITLE:${title};\n#ARTIST:${artist};\n#OFFSET:0;\n#BPMS:0=150;\n#STOPS:;\n`;
  await mkdir(folder, { recursive: true });
  await writeFile(
    join(folder, "song.sm"),
    header + chart("Easy", easy, "1000") + chart("Hard", hard, "1001") + doubles,
  );
}

/** Fills the login, from any page that asked for it. */
export async function logIn(page: Page, name = "alice") {
  await page.getByLabel("Name").fill(name);
  await page.getByLabel("Password").fill(PASSWORD);
  await page.getByRole("button", { name: "Log in" }).click();
}
