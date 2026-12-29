---
date: 2026-12-28
sources:
  - https://itgwiki.dominick.cc/en/packs-and-simfiles/the-9ms-bias
  - https://wiki.clubfantastic.dance/Sync
  - https://web.archive.org/web/2023/https://meow.garden/killing-the-9ms-bias
  - https://github.com/itgmania/itgmania/issues/266
  - https://github.com/telperion/nine-or-null
  - https://github.com/pnn64/null-or-die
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
