---
date: 2027-01-01
sources:
  - https://github.com/ming08108/stepzone
  - https://github.com/tillvit/smeditor
  - https://github.com/religa/stepfever
  - https://github.com/bemusic/bemuse
  - https://github.com/bsmg/beatmapper
  - https://github.com/harrisong/stepmania-browser
  - https://github.com/FelipeFlohr/YARG/pull/7
  - https://github.com/WebAudio/web-audio-api/issues/2461
  - https://github.com/mdn/browser-compat-data
  - https://github.com/mozilla-firefox/firefox
  - https://github.com/pnn64/deadsync
  - https://github.com/itgmania/itgmania
  - https://bugs.webkit.org/show_bug.cgi?id=237322
---

# Rhythm games in the browser

How they keep arrows and music together, what they draw with, and what that means for our
[preview](../adr/0014-chart-preview.md). For [issue 47](https://github.com/odsod/grooverr/issues/47).

## In short

1. **The graphics API is not the problem. The clock and the decoder are.**
2. **Browsers and the games do not start an MP3 at the same place.** With a file from LAME, our arrows are 25 or 51 ms late today. No change of
   the clock or the graphics corrects this.
3. The stack that fits us: music decoded in full, music and claps in one `AudioContext`, a smoothed clock less `outputLatency`, and a
   2D canvas with arrows that are drawn once and then copied.
4. WebGPU, `AudioWorklet` and WebCodecs need HTTPS. A server at home often has only HTTP.

## Method

- Read the source of each project at the commit below. None was run, and their numbers are their own.
- Browser support is from MDN's `browser-compat-data`, read on 2027-01-01.
- Own measurements: Chromium 161 without a window on Linux, and DeadSync's decoder @ `c0bff877`.

## The projects

| Project           | Commit     | Music                                  | Clock for the picture                            | Draws with     |
| ----------------- | ---------- | -------------------------------------- | ------------------------------------------------ | -------------- |
| Stepzone          | `4aa774a2` | Decoded in full                        | `getOutputTimestamp()`, smoothed                 | WebGPU only    |
| SMEditor          | `bff17f08` | Decoded in full                        | `currentTime`, without the output latency        | PixiJS 7       |
| StepFever         | `bfc32322` | Tone.js player                         | The clock of Tone.js, and a calibration          | PixiJS 8       |
| Bemuse            | `4bf3e7d9` | Decoded in full, many short sounds     | System clock plus the mean offset of 60 pictures | PixiJS 4       |
| Beatmapper        | `29873b6d` | Decoded in full                        | `currentTime`, without the output latency        | three.js       |
| stepmania-browser | `c46b59ca` | StepMania's own decoder, in one thread | StepMania's own                                  | WebGL 2 (WASM) |

- All five that are written for the browser play the music through Web Audio. We found none that uses an `<audio>` element as its clock.
- Stepzone has the same aim as we do, and explains its choices in `docs/LATENCY.md` and `docs/RENDER-PERF.md`. It has no license, so we can
  learn from it but copy nothing.

## What they report

### The clock

- **`currentTime` goes in steps.** Stepzone says 2.7 to 5.8 ms, and that arrows drawn from it look like a low frame rate on a fast screen. It
  reads the sound clock each 250 ms, and counts on with `performance.now()` in between.
- **Bemuse** found `currentTime` not precise on Android. It uses the mean of the offset between both clocks over 60 pictures.
- **YARG**, a game in Unity with a web version, first aimed at the position without the output latency, about 49 ms. The music sped up and
  changed pitch to catch up. A smoothed clock and the latency corrected it: at most 5 ms of drift in its tests.
- **`currentTime` is ahead of what a person hears,** by the output latency. SMEditor and Beatmapper do not correct for it.
- **No API knows the whole delay.** Stepzone says that Bluetooth adds 100 to 300 ms. Stepzone, StepFever and Bemuse have a calibration
  or an offset that the player sets.

### `getOutputTimestamp()` is not the same in all browsers

- Chrome gives a pair: this moment of the music is heard at this moment of the system clock.
- **Firefox takes the latency off both values** (`AudioContext.cpp`, `main` on 2027-01-01). Who counts on from that pair, as Stepzone does,
  gets a clock with no correction for the latency. In the issue of the standard, its developers call it a probable bug of Firefox.
- Safari gave wrong values until a correction in February 2024 (WebKit bug 264247).
- A developer of Firefox calls `outputLatency` the most useful value. Chrome has it since 102, Firefox since 70, and Safari since 18.4.

### Claps

- SMEditor plans each clap up to 0.2 s ahead, on the sound clock. But it has an `AudioContext` for the claps and another for the music, so the two have
  no common clock.
- In one context, a clap and the music are placed on the same samples. Then their distance does not depend on the latency or on the picture.

### Graphics

Stepzone had a 2D canvas, measured it, and changed to WebGPU. Its numbers, on an RTX 3080 with a 238 Hz screen, for a chart with about 100 things on
screen:

| Renderer                                         | CPU for each picture | Pictures missed |
| ------------------------------------------------ | -------------------- | --------------- |
| 2D canvas, arrows drawn once and then copied     | 0.59 ms              | 0.1%            |
| 2D canvas, shadows and gradients drawn each time | 1.02 ms              | 50.6%           |
| WebGPU                                           | 0.15 ms              | 0.1%            |

- A picture at 60 Hz has 16.7 ms. Its own text says that the first canvas was never the bottleneck on that computer.
- So **how** a canvas is used matters more than which API. It gives no numbers for a phone.

## What browsers support

| API                               | Chrome                       | Firefox                                          | Safari | Works on HTTP |
| --------------------------------- | ---------------------------- | ------------------------------------------------ | ------ | ------------- |
| `decodeAudioData`, buffer sources | Yes                          | Yes                                              | Yes    | Yes           |
| `outputLatency`                   | 102                          | 70                                               | 18.4   | Yes           |
| `OffscreenCanvas` in a worker, 2D | 69                           | 105                                              | 16.4   | Yes           |
| WebGL 2                           | Yes                          | Yes                                              | Yes    | Yes           |
| `AudioWorklet`                    | Yes                          | Yes                                              | Yes    | **No**        |
| WebCodecs `AudioDecoder`          | 94                           | 130, not on Android                              | 26     | **No**        |
| WebGPU                            | 144, on Linux only some GPUs | 141 on Windows, 145 on some Macs, not on Android | 26     | **No**        |

The last column was tested in Chromium with a page on `http://` and a name that is not `localhost`.

### iPhone

- The silent switch mutes Web Audio, but not an `<audio>` element. `navigator.audioSession.type = "playback"` corrects it (WebKit bug 237322).
- iOS stopped Web Audio when the page went to the background, also with that setting. Corrected in iOS 17.5 (WebKit bug 261554).

## Where an MP3 starts

An MP3 has silence at its start that the encoder adds. A header, `Info` or `Xing`, can say how much.

- **Browsers cut this silence off.**
- **DeadSync keeps it,** and adds one silent frame for an `Info` header: "ITG charts include encoder delay, padding, and one silent Info header
  frame."
- **ITGmania** also plays the `Info` frame as silence, to match the sync of Dance With Intensity (`RageSoundReader_MP3.cpp` @ `8a3bf888`). We found no
  code in it that removes the delay.

So a chart is timed to a file with the silence, and the browser plays one without it. We made a click at exactly 1 s, and looked where it is after
decoding:

| File                                | DeadSync, as in the game | Chromium | Arrows late by |
| ----------------------------------- | ------------------------ | -------- | -------------- |
| WAV                                 | 0 ms                     | 0 ms     | 0 ms           |
| Ogg Vorbis                          | 0 ms                     | 0 ms     | 0 ms           |
| MP3 by LAME, constant rate (`Info`) | +51.2 ms                 | 0 ms     | **51 ms**      |
| MP3 by LAME, variable rate (`Xing`) | +25.1 ms                 | 0 ms     | **25 ms**      |
| MP3 by LAME, without a header       | +25.1 ms                 | +25.1 ms | 0 ms           |

- The `<audio>` element that we use now does the same as `decodeAudioData`, for all files of the table.
- Both late cases break the 20 ms of [AC-2](../prd/preview.md).
- In [one library](songs-filesystem.md), 3056 of 18,052 songs have no `.ogg`, and most of those have an `.mp3`. How many have a header is not known.
- The size differs for each encoder, so one fixed number does not correct it. Who reads the header knows it exactly.

## Cost of decoding all music first

A song of 180 s, with two channels, in Chromium on a desktop computer:

| File            | Size   | Time to decode | Memory when decoded |
| --------------- | ------ | -------------- | ------------------- |
| Ogg Vorbis      | 4.3 MB | 180 to 335 ms  | 64 to 69 MB         |
| MP3, 192 kbit/s | 4.3 MB | 195 to 365 ms  | 64 to 69 MB         |

- The higher times are for a context of 48 kHz, which changes the sample rate of a 44.1 kHz file.
- Memory grows by about 21 to 23 MB for each minute, so a marathon of 15 minutes takes about 330 MB.
- The 1 s of AC-3 looks possible on a computer. A phone is slower, and was not measured.

## What this means for Grooverr

A proposal for [ADR-0014](../adr/0014-chart-preview.md), which decides:

| For       | Use                                                                   | Why not the next larger thing                                                          |
| --------- | --------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| Music     | `decodeAudioData` and one `AudioBufferSourceNode`                     | WebCodecs and `AudioWorklet` need HTTPS, and only save memory                          |
| Claps     | Buffer sources in the same `AudioContext`, planned a little ahead     | No second clock                                                                        |
| Clock     | `currentTime` less `outputLatency`, smoothed with `performance.now()` | `getOutputTimestamp()` differs between browsers                                        |
| MP3 start | The server says how much silence the browser cuts off                 | It has DeadSync's decoder, and a second parser in the browser could disagree           |
| Picture   | 2D canvas, each arrow drawn once and then copied                      | WebGPU needs HTTPS and is not in all browsers. WebGL 2 is next, if a bench asks for it |
| Library   | None                                                                  | PixiJS brings a scene and a loader for about 100 pictures of arrows                    |
| Bluetooth | An offset that the person sets, kept in that browser                  | No API knows the whole delay                                                           |

- **The MP3 start comes first.** It is the largest error, and it can be corrected without the rest.
- Our `draw.ts` reads the styles and goes through all notes several times for each picture. That is cheaper to correct than to move to a worker.
- A worker with `OffscreenCanvas` helps if the page itself is busy, such as with a long list. Measure that before we add it.

## Not checked

- Firefox, Safari and any phone, by our own measurement. This includes where they start an MP3. The bugs about it are closed as corrected in both
  (Mozilla 1566389, WebKit 228215).
- Real sound output. The test computer had none, so we did not measure `outputLatency` or the steps of the clocks.
- Files of other encoders, and broken files.
- Ogg files whose first time is not 0. ITGmania pull request 1534 says that its decoder adds 7 ms of silence to some of them.
- How long the browser takes to show a picture after we draw it. No API that we found says it.
- If many claps, all planned at the start, are a problem. This matters in a background tab, where no pictures are drawn.
