---
date: 2026-12-28
sources:
  - https://itgwiki.dominick.cc/en/packs-and-simfiles/the-9ms-bias
  - https://wiki.clubfantastic.dance/Sync
  - https://web.archive.org/web/2023/https://meow.garden/killing-the-9ms-bias
  - https://github.com/itgmania/itgmania/issues/266
  - https://github.com/telperion/nine-or-null
  - https://github.com/pnn64/null-or-die
  - https://github.com/pnn64/deadsync
  - https://github.com/itgmania/itgmania
  - https://github.com/itgmania/itgmania/blob/v1.3.0/src/RageSoundReader_MP3.cpp
---

# The 9 ms sync bias

Studied 2026-12-28. Two conventions exist for the `#OFFSET` of a simfile:

| Name                 | `#OFFSET`                        | Used by                     |
| -------------------- | -------------------------------- | --------------------------- |
| **NULL** sync        | The true value                   | DDR-style packs, StepMania  |
| **ITG** sync (+9 ms) | 0.009 s more than the true value | Many packs in the ITG style |

A game with one global offset can suit only one of them. The other plays 9 ms
early or late.

## History

- In The Groove 2 took 12 ms off every `#OFFSET`. The comment in its code spoke of
  "ITG's late arrows". It is widely seen as a mistake.
- Revision 21 of the game let players add their own songs, and these were late. A
  player known as mute found the cause, and proposed to add 12 ms to each file.
- winDEU changed this to 9 ms, because sound needs about 3 ms from the speakers to
  the player's ears.
- Players then set the global offset of other machines by these files. This kept
  the convention alive after the ITG 2 cabinets.
- 2022: "Killing the 9ms bias" proposed to label packs and let the game correct
  them.
- 2024: ITGmania issue 266 proposed `Pack.ini`, with a sync value for the pack.

Sources: [ITG Wiki](https://itgwiki.dominick.cc/en/packs-and-simfiles/the-9ms-bias),
[Club Fantastic Wiki](https://wiki.clubfantastic.dance/Sync),
[Killing the 9ms bias](https://web.archive.org/web/2023/https://meow.garden/killing-the-9ms-bias)
(archived),
[ITGmania issue 266](https://github.com/itgmania/itgmania/issues/266).

## How the games handle it

`SyncOffset` in `Pack.ini` is `NULL` or `ITG`, for a whole pack. For `ITG`, both
games take 9 ms off. Neither has a value for one song.

|                        | ITGmania               | DeadSync                                       |
| ---------------------- | ---------------------- | ---------------------------------------------- |
| Uses `SyncOffset`      | Always                 | Only if "Pack.ini Offsets" is on. Default: off |
| Pack without a value   | Seen as ITG by default | Seen as NULL by default                        |
| Setting for such packs | `DefaultSyncOffset`    | "Default Sync Offset"                          |

**With default settings, the same ITG pack plays 9 ms apart in the two games.**

Read in ITGmania @ `8a3bf8884acdcb69363f7f0ea592138e398c71e4` (`Group.cpp`,
`PrefsManager.cpp`) and in DeadSync @ the commit in [its note](deadsync.md).

DeadSync can also edit files: it moves all offsets of a pack by 9 ms, or measures
each song and lets a person review the result. It keeps a `.old` copy. Single
songs and "Rip Packs" are always changed to NULL.

## How to detect it

- [nine-or-null](https://github.com/telperion/nine-or-null) compares the beats with
  the sound, and says NULL, +9 ms or unclear, with a confidence. Its author warns
  that it is not a tool for exact sync.
- [null-or-die](https://github.com/pnn64/null-or-die) is a Rust version, used by
  DeadSync. MIT. Its own decoder reads only Ogg Vorbis. Other audio needs FFmpeg.
  Default confidence limit: 0.80.
- StepManiaOnline has a sync column. Of 10,145 packs, 2,211 say `null` and 7,880
  say `n/a`. DeadSync treats everything except `null` as ITG.

## Measurements

A test library of about 16,000 songs, mostly from StepManiaOnline.

**Conventions**, by nine-or-null, for the 12,755 songs with a confidence of 0.80 or
more:

| Result  | Songs | Share |
| ------- | ----- | ----- |
| NULL    | 7,398 | 58%   |
| +9 ms   | 3,393 | 27%   |
| Neither | 1,964 | 15%   |

**Mixed packs.** 181 packs have at least 10 songs with a clear result. In 103 of
them, at least 95% of the songs agree. In 44, the smaller group is more than 20%.
One value for the whole pack is wrong for many songs in those.

**The same chart in two packs.** 1,482 songs share a chart with a song in another
pack, which gives 856 pairs. Offsets were read from the untouched files:

| Difference | Pairs |
| ---------- | ----- |
| Under 1 ms | 362   |
| 1 to 8 ms  | 155   |
| 8 to 10 ms | 239   |
| Over 10 ms | 95    |
| Not read   | 5     |

These pairs have the same chart hash, so **the hash does not depend on
`#OFFSET`**. A corrected offset keeps scores and favorites.

## Not checked

- If players can feel 9 ms, and which convention new packs use most.
- Sync drift from audio drivers and decoders. ITGmania pull request 1534 describes
  several cases.

## The same file in both games (2027-01-01)

From [DeadSync: sync](deadsync-sync.md) and [ITGmania: sync](itgmania-sync.md). "Right" is as a NULL song plays with no pack offset. The others
are 9 ms off.

| The notes of the song are        | `Pack.ini` says | DeadSync, default | DeadSync, "Pack.ini Offsets" on | ITGmania, default |
| -------------------------------- | --------------- | ----------------- | ------------------------------- | ----------------- |
| NULL                             | `NULL`          | Right             | Right                           | Right             |
| NULL                             | Nothing         | Right             | Right                           | **9 ms off**      |
| NULL, such as one corrected song | `ITG`           | Right             | **9 ms off**                    | **9 ms off**      |
| ITG                              | `ITG`           | **9 ms off**      | Right                           | Right             |
| ITG                              | Nothing         | **9 ms off**      | **9 ms off**                    | Right             |

- **Only one state is right everywhere:** all songs of the pack are NULL, and `Pack.ini` says so.
- So a file with a corrected offset needs the record too, or it is wrong in ITGmania.

## null-or-die (2027-01-01)

Version 0.2.1, commit `79aa21a32fd8be07dde2c01ed6fb23496e333bf0`. It finds where the sound gets louder near each beat, and gives that time in ms and
a confidence. Its command line says NULL from -4 to 4 ms, ITG from 5 to 13 ms, and unclear for all else or below 80%.

Our commit of DeadSync (`c0bff877`) uses an older one: version 0.2.0, commit `86083b25`. Both gave the same numbers for the [real songs](#real-songs).

**Test:** two sounds on each beat of 120 BPM, for 2 minutes, in Ogg. One starts at once, the other rises for 30 ms. Each has four files that differ only in
`#OFFSET`. `null-or-die analyze` with default options:

| `#OFFSET` | Sharp sound      | Soft sound       |
| --------- | ---------------- | ---------------- |
| 0 ms      | -5.3 ms, unclear | -1.5 ms, NULL    |
| 5 ms      | -0.2 ms, NULL    | 3.6 ms, NULL     |
| 9 ms      | 3.8 ms, **NULL** | 7.6 ms, ITG      |
| 20 ms     | 14.7 ms, unclear | 18.5 ms, unclear |

- **Differences are exact:** 9 ms more in the file gives 9.1 ms more in the result.
- **The zero point depends on the sound.** Here it moved by 4 ms, about half of the distance between the two conventions.
- **Confidence does not say that the name is right.** All eight have 91 to 93%, also the sharp sound with ITG sync that it calls NULL. It says only
  that the peak is clear.
- So one song is weak evidence. Many songs of one pack that agree are better, if their sounds are not all alike.
- **It is fast:** all 8 files took 1.2 s on one core of a desktop computer, decoding included. That is 0.15 s for 2 minutes of music in mono.

### Real songs

**Test:** published packs, songs picked by chance. First chart of the song, default options, decoded with `deadlib-audio-decode` as DeadSync does. A result is clear from a
confidence of 0.8. The last three columns are of the clear ones.

| Songs                                                            | Measured | Clear | Median  | Middle 80%      | -4 to 4 ms | 5 to 13 ms |
| ---------------------------------------------------------------- | -------- | ----- | ------- | --------------- | ---------- | ---------- |
| ITL Online 2025 and its Unlocks, 60 each: `Pack.ini` says `ITG`  | 120      | 98%   | 9.1 ms  | 8.2 to 10.2 ms  | 0%         | 99%        |
| Up to 3 of each pack whose `Pack.ini` says `NULL`                | 264      | 78%   | 0.0 ms  | -0.5 to 0.9 ms  | 96%        | 3%         |
| In The Groove and In The Groove 2, as StepMania packs, 40 each   | 80       | 70%   | 0.0 ms  | -1.9 to 3.2 ms  | 100%       | 0%         |
| Songs with MP3. None of their packs was checked for what it says | 125      | 56%   | -0.2 ms | -8.3 to 19.6 ms | 50%        | 10%        |

- **The two conventions are clearly apart.** No clear song of a pack that says ITG measures as NULL.
- **The measured value is good enough to write.** Of the songs that say NULL, the middle 80% are within 1 ms of 0. The zero point moves less than with made sounds.
- **A label can be wrong, or the measurement:** In The Groove H4X! says `NULL`, and its 3 songs measure about 12 ms.
- **A pack from In The Groove is not always ITG sync.** These two measure as NULL.
- **Every third to fifth song is not clear,** and with MP3 nearly every second one.
- **Songs with MP3 spread much more.** It can be the songs or the measurement: nobody knows their true sync.
  The project of `null-or-die` has an [open report](https://github.com/pnn64/null-or-die/issues/3) that its results for MP3 are off, perhaps because each decoder counts the start of the
  file differently. We decode as DeadSync does, and the median is near 0, so there is no fixed error here. A single MP3 is still weak evidence.
  [Issue #199](https://github.com/odsod/grooverr/issues/199) follows it up.
- **Time:** about 0.35 s of one core for each song, decoding included. So 10 000 songs take about an hour, if the disk is fast enough.
- **Some files cannot be decoded:** 16 of 281 songs of the packs that say `NULL`, mostly with "linear playback end granule". If DeadSync plays them was not checked.

## MP3 (2027-01-02)

**The spread of songs with MP3 is in the songs, and not in the measurement.** This answers [issue #199](https://github.com/odsod/grooverr/issues/199).
Measured with `null-or-die` 0.2.0 as Grooverr does it, and decoded as in DeadSync `c0bff877`. A result is clear from a confidence of 0.8.

### The format does not change the result

**Test:** 150 songs with Ogg, picked by chance. FFmpeg made MP3 files of each with LAME. `#OFFSET` was moved by the silence that this adds: 1105 samples, and 1152 more
with an `Info` header. Then the song was measured again. 122 songs are clear as Ogg, and the table has those.

| Copy                       | Median change | Middle 80%     | Largest | Still clear |
| -------------------------- | ------------- | -------------- | ------- | ----------- |
| WAV                        | 0.0 ms        | 0.0 ms         | 0.0 ms  | 100%        |
| MP3, 96 kbit/s, `Info`     | 0.2 ms        | -0.2 to 0.5 ms | 1.1 ms  | 98%         |
| MP3, 128 kbit/s, `Info`    | 0.0 ms        | -0.2 to 0.4 ms | 0.7 ms  | 99%         |
| MP3, 192 kbit/s, `Info`    | 0.0 ms        | -0.2 to 0.2 ms | 1.1 ms  | 99%         |
| MP3, 320 kbit/s, `Info`    | 0.0 ms        | -0.2 to 0.2 ms | 0.9 ms  | 100%        |
| MP3, variable rate, `Xing` | 0.0 ms        | -0.2 to 0.2 ms | 0.7 ms  | 99%         |
| MP3, 192 kbit/s, no header | 0.0 ms        | -0.2 to 0.2 ms | 1.1 ms  | 99%         |

- **A large error is measured right too.** The `#OFFSET` of the same 122 songs, as Ogg, was moved by 12, 25 and 40 ms in both directions. Of the 677 clear results, 674 are within 1 ms
  of the move. One is 105 ms wrong, with a move of 40 ms.

### Both games start an MP3 at the same place

- **From the code of ITGmania 1.3.0** (`RageSoundReader_MP3.cpp`): an `Info` frame is played as silence, and a `Xing` frame is left out. DeadSync does the same.
- **The decoders agree:** the first 30 s of 90 real files (50 without a header, 25 with `Info`, 15 with `Xing`) from the decoder of DeadSync and from libmad, which ITGmania uses. Libmad ran
  in SoX 14.4.2. All start at the same sample, but SoX also plays the `Xing` frame, which ITGmania leaves out.
- So a corrected MP3 is right in both games.

### Real songs with MP3

**Test:** all songs of one library whose folder has an MP3 and no Ogg, and 1,500 picked by chance that have only Ogg. The numbers are of the clear ones.

| Songs          | Measured | Clear | Median  | Middle 80%       | -4 to 4 ms | 5 to 13 ms | Over 13 ms off |
| -------------- | -------- | ----- | ------- | ---------------- | ---------- | ---------- | -------------- |
| Ogg            | 1,465    | 86%   | 0.4 ms  | -1.6 to 9.6 ms   | 67%        | 24%        | 5%             |
| MP3, all       | 2,413    | 64%   | 2.5 ms  | -10.0 to 27.2 ms | 33%        | 19%        | 33%            |
| MP3, `Info`    | 702      | 76%   | 0.0 ms  | -7.3 to 15.8 ms  | 45%        | 19%        | 17%            |
| MP3, `Xing`    | 73       | 67%   | -1.3 ms | -29.6 to 7.9 ms  | 63%        | 6%         | 24%            |
| MP3, no header | 1,637    | 59%   | 5.4 ms  | -12.2 to 32.1 ms | 26%        | 19%        | 42%            |

- **The header is not the cause.** Files without one spread the most.
- **It depends on the pack.** Of the 31 packs with at least 10 clear songs, 4 have 79 to 88% of them in sync, and 16 have less than 25%. Five packs have 55% of all clear songs.
- **Some are about 25 or 50 ms off,** most of them in one pack. That is near the silence that LAME adds, so their steps were perhaps timed in a program that cuts it off. Not proven.
- **The same chart with MP3 in one pack and Ogg in another:** 21 pairs are clear in both, and 6 agree to 4 ms. The others say nothing, because each copy has its own `#OFFSET`.

### Not checked

- What a person hears in the game for songs that measure as far off.
- ITGmania itself. Its code was read, and its decoder ran in another program.
- MP3 files from other encoders with a known sync. The made files are all from LAME.
- 212 more MP3 files could not be measured, 211 of them with "Truncated". If DeadSync plays them is not known.
- Why the report at `null-or-die` sees wrong results. Its own program can decode with other options than DeadSync.
