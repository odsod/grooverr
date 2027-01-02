import { SteadyClock } from "@/preview/steady-clock";

type Music = {
  /** Empty if the song has no music. */
  audioUrl: string;
  sampleOffsetSeconds: number;
  skippedSilenceSeconds: number;
};

export type PlaybackState = {
  isPlaying: boolean;
  /** Why there is no sound. The arrows move also then. */
  noSound: string | undefined;
  /** How long the music is. Not set until it is known. */
  seconds: number | undefined;
};

const START: PlaybackState = { isPlaying: false, noSound: undefined, seconds: undefined };
/** A sound that should have started already starts late, so each is planned a little ahead. In seconds. */
const AHEAD = 0.05;

/**
 * The music of the preview with its claps, and where a person hears it (ADR-0052). The clock of the sound decides that.
 * Without sound, the clock of the computer does.
 */
export class Playback {
  readonly #clock = new SteadyClock();
  readonly #listeners = new Set<() => void>();
  #state = START;
  /** Made when a person first plays something, because a browser lets no page make a sound before. */
  #context: AudioContext | undefined;
  #loading = new AbortController();
  /** The server has not said yet what the next song is. */
  #isWaiting = false;
  /** Asks again for a song that did not come. Not set if the last one did. */
  #askAgain: (() => void) | undefined;
  #music: AudioBuffer | undefined;
  /** The silence at the start that the game plays and the browser does not. The notes count it. */
  #skipped = 0;
  #claps: AudioBuffer | undefined;
  #playingMusic: AudioBufferSourceNode | undefined;
  #playingClaps: AudioBufferSourceNode | undefined;
  /** Where it was when it last started or stopped. */
  #position = 0;
  /** When position 0 was or would be, on the clock that decides. Not set while nothing moves. */
  #zero: number | undefined;

  /** Starts a song, at its sample. */
  async load({ audioUrl, sampleOffsetSeconds, skippedSilenceSeconds }: Music) {
    // A person can press "Pause" while they wait for it.
    const context = this.#begin(!this.#isWaiting || this.#state.isPlaying);
    const { signal } = this.#loading;
    this.#position = sampleOffsetSeconds;
    this.#skipped = skippedSilenceSeconds;
    if (audioUrl === "") {
      this.#goSilent("This song has no music.");
      return;
    }
    try {
      const response = await fetch(audioUrl, { signal });
      if (!response.ok) throw new Error(`the music answers ${response.status}`);
      const music = await context.decodeAudioData(await response.arrayBuffer());
      if (signal.aborted) return;
      this.#music = music;
      this.#set({ seconds: music.duration + this.#skipped });
      if (this.#state.isPlaying) this.#start();
    } catch {
      if (!signal.aborted) this.#goSilent("This browser cannot play the music of this song.");
    }
  }

  /** Until the next song is there. It plays then, so for a person it plays already. */
  wait() {
    this.#begin(true);
    this.#isWaiting = true;
  }

  /** It does not come. The next press on "Play" asks again. */
  fail(askAgain: () => void) {
    this.stop();
    this.#askAgain = askAgain;
  }

  stop() {
    this.#clear();
    this.#set(START);
    void this.#context?.suspend();
  }

  play() {
    if (this.#askAgain) {
      const askAgain = this.#askAgain;
      this.wait();
      askAgain();
      return;
    }
    if (this.#state.seconds !== undefined && this.#position >= this.#state.seconds) this.#position = 0;
    void this.#context?.resume();
    this.#set({ isPlaying: true });
    this.#start();
  }

  pause() {
    this.#halt(this.now());
    this.#set({ isPlaying: false });
  }

  toggle() {
    if (this.#state.isPlaying) this.pause();
    else this.play();
  }

  seek(position: number) {
    this.#halt(position);
    if (this.#state.isPlaying) this.#start();
  }

  /** The claps of the chosen level, from the start of the song. The music goes on. */
  setClaps(claps: AudioBuffer | undefined) {
    this.#claps = claps;
    this.#playingClaps?.stop();
    this.#playingClaps = this.#playingMusic && this.#sound(claps, 0);
  }

  /** Where a person hears the song at a time of the computer, in seconds from the start of the music as the game plays it. */
  now(time = performance.now()): number {
    if (this.#zero === undefined) return this.#position;
    if (this.#state.noSound !== undefined) return time / 1000 - this.#zero;
    const context = this.#context;
    if (!context) return this.#position;
    if (context.state === "running") this.#clock.measure(context.currentTime, performance.now() / 1000);
    // Not every browser knows how long the sound needs to the ear.
    const heard = this.#clock.at(time / 1000) - (context.outputLatency || 0);
    // What was planned ahead is not heard yet.
    return Math.max(heard - this.#zero, this.#position);
  }

  readonly state = () => this.#state;

  readonly subscribe = (listener: () => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  /** From where it is now. Nothing while the music is not there yet. */
  #start() {
    if (this.#state.noSound !== undefined) {
      this.#zero = performance.now() / 1000 - this.#position;
      return;
    }
    if (!this.#context || !this.#music) return;
    this.#zero = this.#context.currentTime + AHEAD - this.#position;
    this.#playingMusic = this.#sound(this.#music, this.#skipped);
    this.#playingClaps = this.#sound(this.#claps, 0);
    this.#playingMusic?.addEventListener("ended", ({ target }) => {
      // One that was stopped ends too, but it is not the present one then.
      if (target !== this.#playingMusic) return;
      this.#halt(this.#state.seconds ?? 0);
      this.#set({ isPlaying: false });
    });
  }

  /** Plays a sound that starts `first` seconds into the song, from where the song is. */
  #sound(buffer: AudioBuffer | undefined, first: number): AudioBufferSourceNode | undefined {
    if (!this.#context || !buffer || this.#zero === undefined) return undefined;
    const source = new AudioBufferSourceNode(this.#context, { buffer });
    source.connect(this.#context.destination);
    const when = Math.max(this.#context.currentTime + AHEAD, this.#zero + first);
    // Rounding can make this a little less than zero, and then the browser does not play.
    source.start(when, Math.max(when - this.#zero - first, 0));
    return source;
  }

  #halt(position: number) {
    const sounds = [this.#playingMusic, this.#playingClaps];
    this.#playingMusic = undefined;
    this.#playingClaps = undefined;
    for (const sound of sounds) sound?.stop();
    this.#position = position;
    this.#zero = undefined;
  }

  #begin(isPlaying: boolean): AudioContext {
    this.#clear();
    this.#set({ ...START, isPlaying });
    this.#context ??= newContext();
    void this.#context.resume();
    return this.#context;
  }

  /** Lets go of the song. */
  #clear() {
    this.#isWaiting = false;
    this.#askAgain = undefined;
    this.#loading.abort();
    this.#loading = new AbortController();
    this.#halt(0);
    this.#music = undefined;
  }

  #goSilent(noSound: string) {
    this.#set({ noSound });
    if (this.#state.isPlaying) this.#start();
  }

  #set(change: Partial<PlaybackState>) {
    this.#state = { ...this.#state, ...change };
    for (const listener of this.#listeners) listener();
  }
}

function newContext(): AudioContext {
  // Else the silent switch of an iPhone also mutes the music. Only Safari has this.
  if ("audioSession" in navigator && navigator.audioSession instanceof Object)
    Object.assign(navigator.audioSession, { type: "playback" });
  return new AudioContext();
}
