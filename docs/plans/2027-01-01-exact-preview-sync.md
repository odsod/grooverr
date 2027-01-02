---
status: done
done: 2027-01-02
design:
  - ../adr/0052-exact-preview-sync.md
  - ../adr/0014-chart-preview.md
  - ../prd/preview.md
---

# Plan: Exact sync in the preview

Issue: [#47](https://github.com/odsod/grooverr/issues/47)

## Goal

- The preview is exact enough to judge the steps of a song, by eye and with a clap on each step.

## Scope

- **In:** the sound, the clock, the clap, the offset of a device, cheaper drawing, and a bench that runs without a person.
- **Out:** the speed of the music, an offset found by tapping, a worker, WebGL, and measurements on a real phone or with a camera.

## Steps

1. **The sound and the clock.** `playback.ts` decodes the whole file and plays it in one `AudioContext`. `steady-clock.ts` smooths the distance between the clock of the sound and that of
   the computer. The `<audio>` element goes away.
2. **The clap.** `clap.ts` makes one sound of all steps of a level. It plays through the same function as the music, which knows how much silence the browser cut.
3. **The offset** of the device, beside the speed of the arrows. It moves only the arrows.
4. **The drawing.** Each kind of arrow is drawn once, and only the notes on the screen are looked at.
5. **The bench,** in Playwright with the real program: claps against the music, and pictures against the clock of the sound. It also runs after a pause, a jump and another level, and
   at 10 minutes.

To a worker only if more than 1% of the pictures are lost while the page is busy. To WebGL 2 only if the drawing of one picture takes more than 4 ms.

## Open questions

None.

## Done when

- AC-2, AC-3, AC-9 and AC-10 of the preview pass.
- A song without music, or with music that the browser cannot play, still shows its arrows.

## Progress log

- 2027-01-02: Done. Not tried: Firefox, Safari, a real phone and real speakers.
- 2027-01-01: All steps are built. In the bench, 99% of the pictures are less than 3 ms off and the claps less than 0.1 ms. The drawing takes about 1 ms with a
  processor that is six times slower, so it needs no worker and no WebGL.
- 2027-01-01: The latency is no longer in the mean. It changes in steps of 8 ms, and the mean was up to 7 ms off after each.
- 2027-01-01: Two designs made apart, and one check of the merged one. The maintainer accepted it, without the checks that need a person.
