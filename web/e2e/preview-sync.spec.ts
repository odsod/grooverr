import { expect, type Page } from "@playwright/test";

import { logIn, silentMp3, test } from "./server.ts";

/** What the page does with sound and pictures, seen from outside it. */
type Seen = {
  /** When each click of the music and each clap was in the sound, in seconds of its clock. */
  music: number[];
  claps: number[];
  /** Each start of the music or of the claps. */
  starts: { kind: "music" | "claps"; when: number; offset: number; /** Since the last press. */ wait: number }[];
  /** The last press, in milliseconds. */
  pressed: number;
  /** For each picture: its time, the place that it shows, both clocks at one moment, and the delay of the output then. */
  pictures: { frame: number; shown: number; sound: number; computer: number; latency: number }[];
  /** How high the lowest arrow was in the last picture, and how large it is, in real pixels. */
  lowest: { y: number; size: number };
};
declare global {
  interface Window {
    seen: Seen;
    spyOn: typeof spyOn;
  }
}

// The worklet that listens comes from the test, and the page allows only its own scripts.
test.use({ bypassCSP: true });

const BEAT = 0.5;

/** A click on each beat, and else silence. */
function clicks(seconds: number): Buffer {
  const rate = 24_000;
  const samples = Buffer.alloc(seconds * rate, 128);
  for (let beat = 0; beat * BEAT < seconds; beat += 1) samples.fill(250, beat * BEAT * rate, beat * BEAT * rate + 48);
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

const level = (difficulty: string, meter: number, measure: string, measures: number) =>
  `#NOTES:\ndance-single:\n:\n${difficulty}:\n${meter}:\n0,0,0,0,0:\n${Array.from({ length: measures }, () => measure).join(",\n")};\n`;

/** Steps on each beat in one level, and on each second beat in the other. */
const simfile = (music: string, measures: number) =>
  Buffer.from(
    `#TITLE:Clicks;\n#ARTIST:Nobody;\n#MUSIC:${music};\n#OFFSET:0;\n#BPMS:0=120;\n${
      level("Hard", 6, "1000\n0100\n0010\n0001\n", measures) + level("Easy", 2, "1000\n0000\n0010\n0000\n", measures)
    }`,
  );

/** Calls `look` before each call of a method of the browser. The call waits if `look` gives something to wait for. */
function spyOn(owner: object, name: string, look: (self: unknown, given: unknown[]) => void | Promise<unknown>) {
  const method: unknown = Reflect.get(owner, name);
  if (typeof method !== "function") throw new Error(`the browser has no ${name}`);
  const apply = (target: typeof method, self: unknown, given: unknown[]): unknown => {
    const ready = look(self, given);
    const call = (): unknown => Reflect.apply(target, self, given);
    return ready ? ready.then(call) : call();
  };
  Reflect.set(owner, name, new Proxy(method, { apply }));
}

/** Listens to what the page plays, and looks at what it draws. */
function watch() {
  const { spyOn: spy } = window;
  const seen: Seen = { music: [], claps: [], starts: [], pressed: 0, pictures: [], lowest: { y: 0, size: 0 } };
  window.seen = seen;
  const listener = `registerProcessor("listener", class extends AudioWorkletProcessor {
    last = [-1, -1];
    process(inputs) {
      inputs.forEach(([samples], input) => samples?.forEach((sample, at) => {
        if (Math.abs(sample) < 0.2) return;
        const time = currentTime + at / sampleRate;
        if (time - this.last[input] > 0.1) this.port.postMessage([input, time]);
        this.last[input] = time;
      }));
      return true;
    }
  })`;
  const ears = new WeakMap<BaseAudioContext, Promise<AudioWorkletNode>>();
  let context: BaseAudioContext | undefined;
  const listen = async (to: BaseAudioContext) => {
    await to.audioWorklet.addModule(URL.createObjectURL(new Blob([listener], { type: "text/javascript" })));
    const ear = new AudioWorkletNode(to, "listener", { numberOfInputs: 2 });
    ear.port.addEventListener("message", ({ data: [input, time] }) =>
      (input === 0 ? seen.music : seen.claps).push(time),
    );
    ear.port.start();
    return ear;
  };
  // The browser moves the sound to another thread for the first worklet, and its clock then stands still for about 10 ms.
  // So the page gets its music only when somebody listens, and not in the middle of the first pictures.
  spy(BaseAudioContext.prototype, "decodeAudioData", (to) => {
    if (!(to instanceof BaseAudioContext)) return undefined;
    const ear = ears.get(to) ?? listen(to);
    ears.set(to, ear);
    return ear;
  });
  spy(AudioBufferSourceNode.prototype, "start", (source, [when, offset]) => {
    if (!(source instanceof AudioBufferSourceNode)) return;
    context = source.context;
    // Only the claps have this rate.
    const kind = source.buffer?.sampleRate === 24_000 ? "claps" : "music";
    void ears.get(context)?.then((node) => source.connect(node, 0, kind === "music" ? 0 : 1));
    const wait = Number(when) - context.currentTime + (performance.now() - seen.pressed) / 1000;
    seen.starts.push({ kind, when: Number(when), offset: Number(offset), wait });
  });
  spy(CanvasRenderingContext2D.prototype, "clearRect", () => {
    seen.lowest = { y: 0, size: 0 };
  });
  // Each arrow is drawn around its middle.
  spy(CanvasRenderingContext2D.prototype, "setTransform", (drawn, given) => {
    const y = given[5];
    if (!(drawn instanceof CanvasRenderingContext2D) || typeof y !== "number" || y <= seen.lowest.y) return;
    const { canvas } = drawn;
    // A level of singles has four lanes, and none is wider than 72.
    seen.lowest = { y, size: Math.min(canvas.clientWidth / 4, 72) * window.devicePixelRatio };
  });
  window.addEventListener("click", () => (seen.pressed = performance.now()), { capture: true });
  // The page moves the slider in each picture.
  let frame = 0;
  const nextPicture = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (draw) =>
    nextPicture((time) => {
      frame = time / 1000;
      draw(time);
    });
  const value = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
  Object.defineProperty(HTMLInputElement.prototype, "value", {
    ...value,
    set(this: HTMLInputElement, shown: string) {
      value?.set?.call(this, shown);
      if (this.type !== "range" || !(context instanceof AudioContext)) return;
      const { currentTime: sound, outputLatency: latency } = context;
      seen.pictures.push({ frame, shown: Number(shown), sound, computer: performance.now() / 1000, latency });
    },
  });
}

async function open(page: Page, grooverr: Parameters<Parameters<typeof test>[2]>[0]["grooverr"], files: object) {
  await grooverr.setUp();
  await grooverr.addFiles(
    Object.fromEntries(Object.entries(files).map(([name, file]) => [`packs/Bench Pack/Clicks/${name}`, file])),
  );
  await expect
    .poll(async () => JSON.stringify(await grooverr.call("PackService/ListPacks", {})))
    .toContain("Bench Pack");
  await page.addInitScript(`window.spyOn = ${spyOn.toString()}`);
  await page.addInitScript(watch);
  await page.goto("/library");
  await logIn(page);
  await page.getByRole("button", { name: /^Bench Pack/ }).click();
  await page.getByRole("button", { name: /^Clicks/ }).click();
  await page.getByRole("button", { name: "Play this chart" }).click();
  return page.getByRole("region", { name: "Preview" });
}

const middle = (values: number[]) => values.toSorted((one, other) => one - other)[values.length >> 1] ?? Number.NaN;

test("AC-2, AC-9: arrows and claps stay with the music after a pause, a jump, another level, and at ten minutes", async ({
  page,
  grooverr,
}) => {
  const bar = await open(page, grooverr, { "song.sm": simfile("song.wav", 300), "song.wav": clicks(620) });
  const place = bar.getByRole("slider", { name: "Place in the song" });
  const levels = page.getByRole("region", { name: "Clicks" });

  const measure = async (when: string) => {
    await page.evaluate(() => Object.assign(window.seen, { music: [], claps: [], pictures: [] }));
    await expect.poll(() => page.evaluate(() => window.seen.claps.length), { timeout: 8000 }).toBeGreaterThan(2);
    const { music, claps, pictures, starts } = await page.evaluate(() => window.seen);

    // Of a clap whose click is not heard yet, or was before, nothing is known.
    const apart = claps
      .filter((clap) => clap >= (music[0] ?? 0) - BEAT / 2 && clap <= (music.at(-1) ?? 0) + BEAT / 2)
      .map((clap) => Math.min(...music.map((click) => Math.abs(click - clap))));
    expect(apart.length, when).toBeGreaterThan(1);
    expect(Math.max(...apart), `claps ${when}`).toBeLessThan(0.001);

    const begun = starts.findLast(({ kind }) => kind === "music");
    const zero = (begun?.when ?? 0) - (begun?.offset ?? 0);
    // The clock of the sound goes in steps, so its mean over a second says where the sound is.
    const errors = pictures.flatMap(({ frame, shown, latency }, index) => {
      const near = pictures.slice(Math.max(index - 30, 0), index + 30);
      const distance = near.reduce((sum, { sound, computer }) => sum + sound - computer, 0) / near.length;
      // Until the sound that was planned ahead is heard, the picture waits.
      const heard = frame + distance - latency;
      return heard < (begun?.when ?? 0) ? [] : [Math.abs(shown - (heard - zero))];
    });
    const worst = errors.toSorted((one, other) => one - other)[Math.floor(errors.length * 0.99)] ?? Number.NaN;
    test.info().annotations.push({
      type: "sync",
      description: `${when}: claps ${(Math.max(...apart) * 1000).toFixed(2)} ms, pictures ${(middle(errors) * 1000).toFixed(2)} ms, 99% ${(worst * 1000).toFixed(2)} ms of ${errors.length}`,
    });
    expect(worst, `pictures ${when}`).toBeLessThan(0.005);
  };

  await bar.getByRole("button", { name: "Claps" }).click();
  await measure("at the start");
  await bar.getByRole("button", { name: "Pause" }).click();
  await bar.getByRole("button", { name: "Play", exact: true }).click();
  await measure("after a pause");
  await place.fill("100.3");
  await measure("after a jump");
  await levels.getByRole("button", { name: "Easy 2" }).click();
  await measure("in another level");
  await place.fill("595.2");
  await measure("at ten minutes");
});

test("AC-3: a song of three minutes starts within a second", async ({ page, grooverr }) => {
  await open(page, grooverr, { "song.sm": simfile("song.wav", 90), "song.wav": clicks(180) });
  await expect.poll(() => page.evaluate(() => window.seen.starts.length)).toBeGreaterThan(0);
  const wait = await page.evaluate(() => window.seen.starts[0]?.wait);
  test.info().annotations.push({ type: "sync", description: `starts after ${wait?.toFixed(3)} s` });
  expect(wait).toBeLessThan(1);
});

test("AC-10: the delay of a device moves the arrows, and not the claps", async ({ page, grooverr }) => {
  const bar = await open(page, grooverr, { "song.sm": simfile("song.mp3", 5), "song.mp3": silentMp3() });
  await bar.getByRole("button", { name: "Claps" }).click();
  await expect.poll(() => page.evaluate(() => window.seen.starts.map(({ kind }) => kind))).toContain("claps");
  const startsOf = (kind: string) =>
    page.evaluate((of) => window.seen.starts.filter((start) => start.kind === of).at(-1), kind);
  const zeroOf = async (kind: string) => {
    const start = await startsOf(kind);
    return (start?.when ?? 0) - (start?.offset ?? 0);
  };
  // The browser has cut silence from the start of the music, so its sound starts that much later in the song.
  const skipped = (await zeroOf("music")) - (await zeroOf("claps"));
  expect(skipped).toBeCloseTo(2257 / 44100, 4);

  await bar.getByRole("button", { name: "Pause" }).click();
  await bar.getByRole("slider", { name: "Place in the song" }).fill("9");
  const lowest = () => page.evaluate(() => window.seen.lowest);
  await expect.poll(async () => (await lowest()).size).toBeGreaterThan(0);
  // The first of these pictures can still have the old place.
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
  const before = await lowest();
  const starts = await page.evaluate(() => window.seen.starts.length);
  const arrows = page.getByRole("region", { name: "Arrows" });
  await arrows.getByLabel("Delay of the sound").selectOption("100");
  // C500 is 500 arrows in a minute.
  const expected = before.y + 0.1 * (500 / 60) * before.size;
  await expect.poll(async () => Math.abs((await lowest()).y - expected)).toBeLessThan(1.5);
  expect(await page.evaluate(() => window.seen.starts.length)).toBe(starts);

  await page.reload();
  await page.getByRole("button", { name: "Play this chart" }).click();
  await expect(arrows.getByLabel("Delay of the sound")).toHaveValue("100");
});
