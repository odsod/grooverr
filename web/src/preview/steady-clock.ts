/** How long the mean looks back, in seconds. */
const MEMORY = 0.25;
/** A larger step is no noise: the sound has stopped for a while. */
const JUMP = 0.05;

/**
 * The clock of the sound, without its steps. That clock goes on only when the browser makes the next block of sound, so this
 * counts with the clock of the computer, and takes the mean of the distance between the two. All is in seconds.
 */
export class SteadyClock {
  #distance = 0;
  #count = 0;
  #last = 0;

  /** Both clocks at the same moment. */
  measure(sound: number, computer: number) {
    const distance = sound - computer;
    if (this.#count === 0 || Math.abs(distance - this.#distance) > JUMP) {
      this.#distance = distance;
      this.#count = 1;
    } else {
      this.#count += 1;
      // At first the plain mean, because one measurement alone can be far off.
      const share = Math.max(1 / this.#count, 1 - Math.exp((this.#last - computer) / MEMORY));
      this.#distance += share * (distance - this.#distance);
    }
    this.#last = computer;
  }

  /** The time of the sound at a time of the computer. */
  at(computer: number): number {
    return computer + this.#distance;
  }
}
