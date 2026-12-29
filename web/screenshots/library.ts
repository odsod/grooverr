import type { Browser } from "@playwright/test";

/** A library that nobody has made, for the pictures in the README. Real packs belong to their makers. */
type DemoPack = {
  name: string;
  series: string;
  year: number;
  colors: [string, string];
  songs: [string, string, number][];
};

/** The title, the artist and the beats per minute of each song. */
export const PACKS: DemoPack[] = [
  {
    name: "Night Bus Collective",
    series: "Night Bus",
    year: 2024,
    colors: ["#1b1464", "#e84393"],
    songs: [
      ["Last Stop Aurora", "Mira Vale", 128],
      ["Ticket to Nowhere", "Kite Parade", 140],
      ["Window Seat", "Ada Reef", 122],
    ],
  },
  {
    name: "Night Bus Collective 2",
    series: "Night Bus",
    year: 2025,
    colors: ["#0c2461", "#00d2d3"],
    songs: [
      ["Neon Harbor", "Kite Parade", 150],
      ["Paper Comet", "Ida Volt", 174],
      ["Glass Runner", "The Low Tides", 138],
      ["Rooftop Weather", "Mira Vale", 126],
      ["Static Bloom", "Juno Field", 160],
      ["Tram 9", "Otto Lind", 132],
      ["Violet Exit", "Ida Volt", 145],
    ],
  },
  {
    name: "Copper Garden",
    series: "Garden Party",
    year: 2023,
    colors: ["#7f3b08", "#fdae61"],
    songs: [
      ["Brass Orchid", "Otto Lind", 118],
      ["Greenhouse", "Juno Field", 136],
    ],
  },
  {
    name: "Moss & Machines",
    series: "Garden Party",
    year: 2025,
    colors: ["#0b3d2e", "#a3e635"],
    songs: [
      ["Fern Protocol", "Ada Reef", 155],
      ["Soft Circuit", "The Low Tides", 142],
      ["Rain Compiler", "Mira Vale", 168],
    ],
  },
  {
    name: "Stamina Hill",
    series: "Stamina Hill",
    year: 2025,
    colors: ["#3d0000", "#ff4d00"],
    songs: [
      ["Second Wind", "Ida Volt", 180],
      ["Long Way Up", "Otto Lind", 186],
    ],
  },
  {
    name: "Tiny Steps",
    series: "Tiny Steps",
    year: 2022,
    colors: ["#4a148c", "#ffd54f"],
    songs: [
      ["First Snow", "Ada Reef", 100],
      ["Paper Boats", "Juno Field", 110],
    ],
  },
];

const SECONDS = 105;

/** The files of the library, by their paths. */
export async function demoLibrary(browser: Browser): Promise<Record<string, Buffer>> {
  const files: Record<string, Buffer> = {};
  const page = await browser.newPage({ viewport: { width: 418, height: 164 }, deviceScaleFactor: 2 });
  let seed = 7;
  for (const { name, series, year, colors, songs } of PACKS) {
    const pack = `packs/${name}`;
    files[`${pack}/Pack.ini`] = Buffer.from(
      `[Group]\nVersion=1\nDisplayTitle=${name}\nSeries=${series}\nYear=${year}\nBanner=banner.png\n`,
    );
    files[`${pack}/banner.png`] = await banner(name, "", colors);
    for (const [title, artist, bpm] of songs) {
      seed += 1;
      files[`${pack}/${title}/banner.png`] = await banner(title, artist, seed % 2 ? colors : [colors[1], colors[0]]);
      files[`${pack}/${title}/song.ssc`] = Buffer.from(simfile(title, artist, bpm, seed));
      files[`${pack}/${title}/song.wav`] = silence();
    }
  }
  await page.close();
  return files;

  async function banner(title: string, artist: string, [from, to]: readonly [string, string]) {
    seed += 1;
    const angle = (seed * 47) % 180;
    await page.setContent(`<body style="margin:0;height:164px;overflow:hidden;display:grid;place-content:center;text-align:center;
      color:#fff;font:italic 900 ${title.length > 16 ? 34 : 44}px/1 sans-serif;text-transform:uppercase;letter-spacing:-.02em;
      text-shadow:0 3px 0 #0006,0 0 24px ${to};background:
      repeating-linear-gradient(${angle}deg,#fff1 0 2px,#0000 2px 26px),
      radial-gradient(circle at ${(seed * 31) % 100}% ${(seed * 53) % 100}%,${to},#0000 55%),
      linear-gradient(${angle}deg,${from},#000)"><div>${title}<div style="font:600 16px sans-serif;letter-spacing:.2em;margin-top:10px">${artist}</div></div>`);
    return page.screenshot();
  }
}

/** Always the same numbers, so that the pictures change only when the page does. */
function numbers(seed: number) {
  let state = seed * 7919;
  return () => {
    state = (state * 48271) % 2147483647;
    return state / 2147483647;
  };
}

const LEVELS = [
  ["Beginner", 1, 1],
  ["Easy", 4, 2],
  ["Medium", 6, 4],
  ["Hard", 9, 8],
  ["Challenge", 12, 16],
] as const;

function simfile(title: string, artist: string, bpm: number, seed: number): string {
  const random = numbers(seed);
  // Not each song has the easiest and the hardest chart.
  const slots = LEVELS.slice(seed % 5 === 0 ? 1 : 0, seed % 4 === 0 ? -1 : undefined);
  const chartOf =
    (type: string, columns: number) =>
    ([slot, level, grid]: (typeof LEVELS)[number]) =>
      `#NOTEDATA:;\n#STEPSTYPE:${type};\n#DIFFICULTY:${slot};\n#METER:${level + Math.floor(random() * (1 + level / 4))};\n#RADARVALUES:0,0,0,0,0;\n#NOTES:\n${steps(grid, bpm, random, columns)};\n`;
  const charts = [...slots.map(chartOf("dance-single", 4)), ...LEVELS.slice(1, 4).map(chartOf("dance-double", 8))];
  return `#VERSION:0.83;\n#TITLE:${title};\n#ARTIST:${artist};\n#MUSIC:song.wav;\n#BANNER:banner.png;\n#OFFSET:0;\n#SAMPLESTART:40;\n#SAMPLELENGTH:15;\n#BPMS:0=${bpm};\n${charts.join("")}`;
}

/** Steps that alternate feet, with quiet and busy parts, jumps on some beats and a hold now and then. */
function steps(grid: number, bpm: number, random: () => number, columns: number): string {
  const measures = Math.floor((SECONDS * bpm) / 240) - 2;
  let last = 0;
  const rows = 16;
  return Array.from({ length: measures }, (_, measure) => {
    const busy = 0.35 + 0.65 * Math.abs(Math.sin((measure / measures) * Math.PI * 2.5));
    const every = rows / Math.max(1, Math.min(grid, grid * busy > grid / 2 ? grid : grid / 2));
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
    if (measure > 1 && every >= 4 && random() < 0.4) {
      const [first, end] = [lines[0], lines[3]];
      const free = first?.indexOf("1") ?? -1;
      if (first && end && free >= 0) [first[free], end[free]] = ["2", "3"];
    }
    return lines.map((line) => line.join("")).join("\n");
  }).join("\n,\n");
}

/** Music that is as long as the steps. Nobody hears a picture. */
function silence(): Buffer {
  const rate = 8000;
  const size = rate * SECONDS;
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
