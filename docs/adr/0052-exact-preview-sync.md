---
status: accepted
date: 2027-01-01
---

# ADR-0052: Exact sync in the preview

## Context

- A person uses the [preview](../prd/preview.md) to judge if the steps fit the music. An error of the preview looks like an error of the steps.
- The two sync conventions are only 9 ms apart ([research](../research/9ms-sync.md)), so the preview must be more exact than that.
- An `<audio>` element does not tell the delay of the sound output, and cannot place a clap exactly.
- Many servers are at home and have no HTTPS. Browsers then refuse WebGPU, `AudioWorklet` and WebCodecs.
- How other games in the browser do it is in the [research](../research/browser-rhythm-games.md).

## Decision

**The music and the claps play on the clock of one `AudioContext`, and each picture shows the moment that a person hears.**

- **Music:** the browser decodes the whole file first, and then plays it from memory. A jump or a pause is then exact too.
- **Claps:** all claps of a level are one more piece of sound, which plays beside the music and starts, stops and jumps with it. So neither a slow page, a tab in the
  background nor the delay of the output moves them against the music.
- **Clock:** the time of the context, less `outputLatency`. The time goes in steps, so the clock of the computer fills the time between them. Only the
  distance between the two clocks is smoothed, and not the position, so a jump or a pause needs no special care. The latency is taken as the browser
  says it: it changes seldom but by several milliseconds, and a mean would be wrong for a while after each change. We do not use
  `getOutputTimestamp()`, because browsers do not agree on what it means.
- **Start of the music:** the server says how much silence at the start of an MP3 a browser leaves out, in `skipped_silence_seconds`. The notes stay as DeadSync
  gives them, so an agent and the page read the same times.
- **Picture:** the 2D canvas stays. Each kind of arrow is drawn once, and then copied.
- **Delay that no browser knows,** such as of some Bluetooth headphones: the person sets an offset. It belongs to the device, so it stays in that browser
  and not in the user.
- **No fallback to `<audio>`.** Two ways to play would need two checks. Music that cannot be decoded is as today: the arrows move, and a message says why.
- On an iPhone, the page asks for the audio session of a player, so that the silent switch does not mute the music.

## Alternatives considered

### Keep the `<audio>` element

- It starts before the whole file is there, and needs little memory. But its delay is unknown, and claps would be on another clock.

### Place each clap a moment ahead, with a timer

- It needs no memory for a whole song, and is usual in music programs. But it must plan again after each pause, jump and change of level, and a browser slows the timers
  of a tab in the background.

### Decode in parts, with WebCodecs and `AudioWorklet`

- Little memory also for a long song. But it needs HTTPS, and much more code.

### WebGPU, or a library such as PixiJS

- WebGPU needs HTTPS, and is not in all browsers. A preview has about a hundred arrows on the screen, which a 2D canvas can draw. WebGL 2 is the next step if a bench
  shows that it cannot.

### Draw in a worker

- The arrows would move on while the page is busy. It adds messages between two threads, so it waits until a bench shows lost pictures.

### Move the notes on the server instead of `skipped_silence_seconds`

- The page would need no change. But then the times are not those of the game, and wrong for who decodes the file as the game does.

## Consequences

- The sync is as exact as what the browser says about its output, and a person can correct the rest.
- Decoded music takes about 20 MB for each minute, and the claps a few more, so a very long song can be too much for a phone.
- The music starts only when all of it is there and decoded. So a long song starts later than a short one.
