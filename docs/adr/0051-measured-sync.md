---
status: accepted
date: 2027-01-01
---

# ADR-0051: Sync is measured, and corrected in the files

Supersedes [ADR-0010](0010-sync-correction.md).

## Context

- Simfiles follow two sync conventions, 9 ms apart: NULL and ITG ([research](../research/9ms-sync.md)). Some follow neither.
- `Pack.ini` can name the convention, but only for a whole pack. Many packs are mixed, and most say nothing.
- **The games disagree about a pack that says nothing.** ITGmania counts it as ITG, and DeadSync as NULL. Only one state is right in both: all songs
  are NULL, and `Pack.ini` says so ([research](../research/9ms-sync.md#the-same-file-in-both-games-2027-01-01)).
- DeadSync measures songs with `null-or-die`, and writes the measured value after a person agrees
  ([research](../research/deadsync-sync.md#measure-with-null-or-die)).
- A change of `#OFFSET` does not change the chart hash. So hearts and scores stay.

## Decision

**A song has an offset, and Grooverr suggests a better one. A person decides which one is written. A pack has a label, and it says NULL when its songs are right.**

### The model

| Thing                   | Is                                                           | Changed with                 |
| ----------------------- | ------------------------------------------------------------ | ---------------------------- |
| `Song.offset_seconds`   | `#OFFSET` in the simfile                                     | UpdateSong, BatchUpdateSongs |
| `Song.sync_measurement` | Its state, the suggested offset, the bias and the confidence | Nobody: it is measured       |
| `Pack.sync`             | `SyncOffset` in `Pack.ini`                                   | UpdatePack                   |

- **Bias** is how far the steps are before the sound. ITG sync is a bias of 9 ms, and NULL is none.
- **Confidence** is how clear the measurement is, from 0 to 1. It does not say that the suggestion is right.
- **NULL, ITG and measured are only ways to choose the offset,** and not things in the API. To take ITG sync off a song is to write 9 ms less.
- **A song has no NULL or ITG of its own.** That was a guess from the pack, the site and our correction, and it is wrong as soon as a person chooses an offset. The measurement says
  more, and what the site says is at its release.
- **A preview plays the offset of the file,** as DeadSync does by default, and takes no 9 ms off for ITG. So a person hears what the page says, and a fix can be heard.
- **To correct a pack is two steps:** the offsets of its songs in one batch, and then `NULL_SYNC` for the pack. The songs come first, as in
  [ADR-0004](0004-original-files.md#rules). The page does both with one button. If the
  second fails, the songs stay corrected, and the page offers to try again: both calls can be repeated.

### How an offset is written

- **Only because a person asked.** No measurement, download or refresh changes a file.
- **All `#OFFSET` of the song move by the same amount,** also those of single charts, in all `.ssc` and `.sm` files. To 1 ms.
- **The caller sends the offset itself.** So a person gets the number that they saw, also if the song was measured again meanwhile, and the same call again changes nothing.
- **The original is kept** ([ADR-0004](0004-original-files.md)). To clear the field gives the offset of the original back.
- **Other changes of a person stay.** If somebody changed more than the offset in a simfile after our correction, the next offset goes into their file, and not into the original.
  To restore it needs `force`.
- **What we wrote is beside the original,** in a small file in `._grooverr/<Song>/`. If the simfile has another offset, a player saved it in the game, and a restore needs
  `force`. Without the small file nobody could tell, also after the database is lost. If there is none, we took off 9 ms.

### The measurement

- **With `null-or-die-core`,** at the commit that our commit of DeadSync uses, and with the options that are the default there. The music is decoded as in the game. So both say
  the same number for the same chart.
- **One chart for each song:** the first one with steps.
- **Its state says what the numbers mean:** in sync from -4 to 4 ms, else out of sync, and uncertain with a confidence below 0.8. These are the limits of `null-or-die`. Only the
  server knows them, so the page, a filter and an agent all say the same.
- **An MP3 that measures as out of sync is uncertain,** also with a high confidence. The values of MP3 spread much more than those of Ogg, and nobody knows yet why
  ([research](../research/9ms-sync.md#real-songs)). So no MP3 is corrected unless a person chooses it.
- **The content of a file says if it is an MP3,** and not its name. `Song.audio_format` says it with the same code, so that a person or an agent sees why, and can filter by it.
  Most files with the wrong name cannot be measured at all, because DeadSync goes by the name.
- **A song that cannot be measured says why,** in its measurement. Nothing is wrong with the song in the game, so it is not in the `problems` of the song.
- **Music of more than 30 minutes is not measured,** because all of it is in memory meanwhile.
- **A file that cannot be read now, such as on a disk that is gone, is no result.** The next round tries it again.
- **The result is in a lasting table,** by the hash of the simfile and the music, and the version of the method. So an upgrade or a new name of a pack does not measure again. A
  changed file, also by a correction, does.

### The work

- **A worker of its own measures all songs, one after the other, on one core.** It starts with the server, after a refresh that changed songs, and when it is turned on. A refresh or a
  download never waits for it. Each result is saved at once.
- **Its job type is `LIBRARY_SYNC_MEASUREMENT`,** and its resource is the library. It passes the four rules of [ADR-0050](0050-jobs.md#what-a-job-is). Its progress is a number of songs.
- **A song that cannot be measured does not fail the job.**
- The library stays `ACTIVE` meanwhile, because all else can be used.

### The switch

- **`Library.sync_measurement_enabled`, on by default.** UpdateLibrary changes it, for an Admin. It belongs to the library, so it is a field there, as
  [ADR-0018](0018-deployment.md#settings) wants.
- **Off:** the worker ends the song that it is at, and the job is `STOPPED`. What was measured stays visible and can be used.
- **On again:** only what is missing is measured.

### What the player must do

- **DeadSync shows a changed offset only after "Reload Songs/Courses".** By default (`FastLoad`), a normal start takes the song from its cache
  and does not look at the file. The answer of the API cannot know this, so the comments of the calls and the guide say it.
- A person who set the global offset of the game by ITG songs must set it again once.

### Division of responsibility

- Grooverr: the sync of the files.
- The game: the delay of the machine, its screen and its sound (global offset).

## Alternatives considered

### Only 9 ms or nothing

- It was our rule until now. But some songs have another bias, and DeadSync corrects those too. The reason was that a measured value replaces the work of the maker. We keep the
  original, so it can be taken back.

### Correct by itself what is measured clearly

- The zero point of a measurement depends on the sound, and the confidence does not show it
  ([research](../research/9ms-sync.md#null-or-die-2027-01-01)). A song that is right can get worse.

### Measure only when a person asks

- No work that nobody needs. But then no list can be searched for songs that are off, and a person waits for each pack.

### A call that corrects the sync, with the kind of correction

- CorrectSongSync and CorrectPackSync with "ITG" or "measured". An ITG pack would be one call, and the pack and its songs would change together. But it needs a word for
  each way to choose a number, a rule for songs that are not named, and errors for a song that is not measured or was measured again. The offset alone says all of it.

### Only write `SyncOffset` in `Pack.ini`

- DeadSync ignores it by default, and it cannot describe a mixed pack.

### A setting: NULL, ITG or as published

- Each library would need a decision that few can make, and a change of it changes thousands of files.

### A variable of the server for the switch

- A person could not turn it off on the page, and the library is there to have it.

## Consequences

- The offset is rounded to 1 ms, by DeadSync's own function.
- A first start reads all music of the library. That takes long on a slow disk, and the switch is the way out.
- If a person takes 9 ms off a song that was NULL, its steps come 9 ms after the sound, until it is restored.
- **A client must work out the offset of each song of an ITG pack.** The page has a button for it, and the guide a command.
- If only the songs of a pack are written and not its label, ITGmania can play them 9 ms off, until the label is written too.
- A wrong number can be written. That is why the original is kept.
- To restore one song of a corrected pack makes `Pack.ini` wrong about it.
- A new version of the method measures all songs again.
