import type { Steps_Note } from "@/gen/api/grooverr/v1/steps_pb";
import { isStep } from "@/preview/notes";

/** Enough for a short clap, and a small part of the memory that the music needs. */
const SAMPLE_RATE = 24_000;
const CLAP_SECONDS = 0.02;

/** When a player steps, once for arrows at the same time. Steps before the music have no clap. */
export function clapTimes(notes: Steps_Note[]): number[] {
  const times = notes.filter(isStep).map((note) => note.startOffsetSeconds);
  return [...new Set(times)].filter((time) => time >= 0);
}

/** One sound with a clap at each time, to play beside the music. Not set if there is none. */
export function clapSound(times: number[]): AudioBuffer | undefined {
  const end = times.at(-1);
  if (end === undefined) return undefined;
  const length = Math.ceil((end + CLAP_SECONDS) * SAMPLE_RATE) + 1;
  const sound = new AudioBuffer({ length, sampleRate: SAMPLE_RATE });
  const samples = sound.getChannelData(0);
  const clap = Float32Array.from({ length: CLAP_SECONDS * SAMPLE_RATE }, (_, at) => {
    const seconds = at / SAMPLE_RATE;
    // It starts with its loudest sample, so that its start is its time.
    return 0.5 * Math.cos(2 * Math.PI * 1800 * seconds) * Math.exp(-seconds / 0.004);
  });
  for (const time of times) samples.set(clap, Math.round(time * SAMPLE_RATE));
  return sound;
}
