---
status: proposed
date: 2026-12-31
---

# ADR-0044: Old simfiles are converted

## Context

- Many old packs have songs with only a `.dwi`. DeadSync does not read it, so nobody can play them.
- The songs are good, and the packs are hard to get in another form.
- The games that read a `.dwi` do not agree on all of it, and two of them lose steps ([research](../research/dwi.md)).
- [ADR-0004](0004-original-files.md) lets Grooverr change files if a user asks, and keeps what was there.

## Decision

**Grooverr makes an `.sm` beside the `.dwi`. The `.dwi` never changes.**

- **Only if DeadSync has nothing to read:** a song with an `.sm` or `.ssc` stays as it is.
- **A download converts by itself,** before it comes into the library. It fails only if then no song of it has an `.sm` or `.ssc`.
- **For songs that are there,** an Editor calls ConvertSong or ConvertPack. No refresh converts anything.
- **ConvertPack converts what it can.** One bad file does not hold up a pack. Each other song says in its `problems` why not. ConvertSong fails with the
  same reason.

### It is a correction like the others

- The new file has an empty original, as a new `Pack.ini` has. So to restore deletes it, also without the database.
- Its sync can be corrected. The start is then not the original, which is empty, but the `.dwi`, converted again. So the same `.dwi` and music must always give
  the same `.sm`.
- `corrected` is true for the song. Its `sync` is `NULL_SYNC` only after a correction of the sync.
- If the file is not what Grooverr would make, a person changed it. Then to restore asks for `force`.

### What the converter does

- **The text of the format decides,** and not the code of a game. Where the text says nothing, such as for the names of difficulties, ITGmania decides.
- **An error, never a guess:** a step that nobody knows, a hold without an end, a tempo that is not above 0, or a stop below 0. The text of the
  format gives none of these a meaning. The error names the chart.
- **All charts are written,** also for solo, which ITGmania plays and DeadSync leaves out.
- **It names the music,** because an `.sm` must and few `.dwi` files do.
- **It is a crate of its own, `grooverr-dwi`,** which knows only the two formats ([ADR-0016](0016-code-structure.md)).

### Not now

- `.sma`: it needs an `.ssc`, and the ones that we know are only for Pump It Up ([research](../research/sma.md)).
- Background scripts, and a button in the web page.
- A batch: ConvertPack has all songs of a pack already.

## Alternatives considered

### Use the code of ITGmania or StepMania

- It is what most players know. But it loses steps in jumps, and it is C++ that hangs on the rest of the game.

### A module in `grooverr-core`

- One crate less. But `core` has the rules of Grooverr, and the converter has nothing to do with them.

### Only when a user asks, also for downloads

- One rule for all. But a download of such a pack could only fail, and the person has already asked for songs to play.

### Convert at each refresh

- No call at all. But then Grooverr writes into a library that a person only copied there.

### Teach DeadSync to read `.dwi`

- No new files. But it is not ours to decide, and older versions would still not play the songs.

## Consequences

- If a later version of Grooverr converts something in another way, or the music in the folder changes, a file from before looks as if a person had changed
  it. To restore it needs `force`, and its sync cannot be corrected again until then. The `.dwi` is still there, so nothing is lost.
- A strict converter leaves some songs out that a game would play with a guess.
