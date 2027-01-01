export type PlaybackState = {
  isPlaying: boolean;
  /** Why there is no sound. The arrows move also then. */
  noSound: string | undefined;
  /** How long the music is. Not set until it is known. */
  seconds: number | undefined;
};

const START: PlaybackState = { isPlaying: false, noSound: undefined, seconds: undefined };

/**
 * The music of the preview, and where it is. The clock of the sound decides that. Without sound, the clock of the computer
 * does.
 */
export class Playback {
  // One for all songs, because some browsers let only an element play that a press has started before.
  readonly #audio = new Audio();
  readonly #listeners = new Set<() => void>();
  #state = START;
  /** Without sound: where it was, at which time of the computer. */
  #silent = { position: 0, at: 0 };
  /** The next song is on its way. */
  #isWaiting = false;
  /** Asks again for a song that did not come. Not set if the last one did. */
  #askAgain: (() => void) | undefined;

  constructor() {
    this.#audio.addEventListener("play", () => this.#follow());
    this.#audio.addEventListener("pause", () => this.#follow());
    this.#audio.addEventListener("durationchange", () => {
      if (Number.isFinite(this.#audio.duration)) this.#set({ seconds: this.#audio.duration });
    });
    this.#audio.addEventListener("error", () => {
      // An empty address is one too, after the preview was closed.
      if (this.#audio.hasAttribute("src")) this.#goSilent("This browser cannot play the music of this song.");
    });
  }

  /** Starts a song. `url` is empty if it has no music. */
  load(url: string, position: number) {
    // A person can press "Pause" while they wait for it.
    const isPaused = this.#isWaiting && !this.#state.isPlaying;
    this.stop();
    this.#silent = { position, at: performance.now() };
    if (url === "") this.#goSilent("This song has no music.");
    else {
      this.#audio.src = url;
      this.#audio.currentTime = position;
      if (!isPaused) this.#set({ isPlaying: true });
    }
    if (isPaused) this.pause();
    else this.play();
  }

  /** Until the next song is there. It plays then, so for a person it plays already. */
  wait() {
    this.stop();
    this.#isWaiting = true;
    this.#set({ isPlaying: true });
  }

  /** It does not come. The next press on "Play" asks again. */
  fail(askAgain: () => void) {
    this.stop();
    this.#askAgain = askAgain;
  }

  stop() {
    this.#isWaiting = false;
    this.#askAgain = undefined;
    this.#audio.pause();
    this.#audio.removeAttribute("src");
    this.#audio.load();
    this.#set(START);
  }

  play() {
    if (this.#askAgain) {
      const askAgain = this.#askAgain;
      this.wait();
      askAgain();
      return;
    }
    if (this.#isWaiting) {
      this.#set({ isPlaying: true });
      return;
    }
    if (this.#state.noSound !== undefined) {
      this.#silent.at = performance.now();
      this.#set({ isPlaying: true });
      return;
    }
    // A browser can want a press first. Then the button still says "Play". Music that cannot be played is an `error` too.
    this.#audio.play().catch(() => this.#follow());
  }

  pause() {
    this.#silent.position = this.now();
    this.#audio.pause();
    this.#set({ isPlaying: false });
  }

  toggle() {
    if (this.#state.isPlaying) this.pause();
    else this.play();
  }

  seek(position: number) {
    this.#silent = { position, at: performance.now() };
    if (this.#state.noSound === undefined) this.#audio.currentTime = position;
  }

  /** Seconds from the start of the music. */
  now(): number {
    if (this.#state.noSound === undefined) return this.#audio.currentTime;
    const { position, at } = this.#silent;
    return this.#state.isPlaying ? position + (performance.now() - at) / 1000 : position;
  }

  readonly state = () => this.#state;

  readonly subscribe = (listener: () => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  #follow() {
    // An event of the song before can come late.
    if (this.#state.noSound === undefined && this.#audio.hasAttribute("src"))
      this.#set({ isPlaying: !this.#audio.paused });
  }

  #goSilent(noSound: string) {
    this.#silent.at = performance.now();
    this.#set({ noSound, isPlaying: true });
  }

  #set(change: Partial<PlaybackState>) {
    this.#state = { ...this.#state, ...change };
    for (const listener of this.#listeners) listener();
  }
}
