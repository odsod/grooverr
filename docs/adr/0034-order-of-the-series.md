---
status: accepted
date: 2026-12-29
---

# ADR-0034: The order of the series is a number in their names

## Context

- A player wants the series that they play most at the top of the list in the game.
- DeadSync sorts series by name, together with the packs that have none. It compares the names as text in small letters, so `10` comes
  before `2`. It reads no other order.
- A series is only a name that its packs share. If one pack gets another name, there are two series.
- A heart on a series is saved by the name of the series.

## Decision

**A number at the start of the name in the files gives the order, such as `03 ITL Online`. The API never shows it in a name.**

- **The number has two digits and a space after it,** from `01` to `99`. These series come first, and all others follow by name.
- **In the API it is `position` of the series,** and its name is `ITL Online`. The path is made from that name, so it stays the same in each
  order. So does the path of a heart on it.
- **Names that differ only in the number are one series.** If its packs have different numbers, the lowest counts, as in the game.
- **Grooverr adds the number itself** when a pack comes into a series that has one, with UpdatePack or with a download. The `Pack.ini` from the
  site is kept as the original.
- **A pack that a person copies into the library is not changed,** because a refresh changes no pack ([ADR-0004](0004-original-files.md)). In Grooverr it is in its series. In the
  game it is so after the next OrderSeries.

### The packs in a series

- **`SortTitle` in `Pack.ini` gives their order.** The game reads it, so we need no number of our own. Without one, the name of the pack counts.
- **It is in the API as it is in the file, as `sort_title`,** and a client writes it with UpdatePack. The game compares text, so numbers need the same
  number of digits, such as `ITL 02` and `ITL 10`.
- No list of the game shows it, so the names stay as their makers wrote them.

### One call: OrderSeries

- **It takes the series that come first, in order. All others that have a place follow, in the order that they have.** So one series alone moves to
  the top, a full list is a full order, and nobody loses a place because a call did not name it.
- To take a place away, a call names the series for that.
- **It writes `Series` in the `Pack.ini` of each pack** that needs another number, by the rules of [ADR-0004](0004-original-files.md).
- **All or nothing.** All files are checked before the first write, and the error names the one that is wrong. If a write fails later,
  Grooverr puts back what it changed.
- **If the server stops in the middle,** the same call again does the rest. So the packs are written in a sequence that never changes the order of the
  series that the call does not name.
- **It can be asked first.** With `validate_only`, it gives the same answer: the new order, and how many packs change. An agent shows this to the
  person before it goes on.
- It needs the Editor role, also for the hearts of other players: they mean the same as before.

### Hearts follow

- The index and our own edits have the name of the series without the number.
- **When Grooverr reads the hearts of a player, it writes the line of a series again if its number is wrong.** This happens at the end of OrderSeries, and every 30 s. So
  a game that saves its old list is no special case ([ADR-0005](0005-player-data.md#lost-edits-in-favorites)).
- A line for a series that the library does not have stays as it is.

## Alternatives considered

### UpdatePack for each pack, from the page

- No new call. But a page that is closed in the middle leaves a series in two parts, and it cannot move the hearts of other players.

### The number as a part of the name in the API

- Nothing is hidden. But each new order gives new paths, so what an agent has just read is wrong after its own call. And each client would have to take
  the number off.

### A list that must name each series with a place

- One list, and no second field. But an agent that wants to move one series sends only that one. Then all others lose their place, or it gets an
  error first.

### An `etag`, so that nobody writes over a newer order

- The order that is written is the one that the person agreed to. A series that got a place in between follows after it.

### The order only in the database

- No file changes. But the game does not see it.

### Numbers with gaps, such as `010` and `020`

- To move one series changes fewer packs. But the files are small, and the numbers say less to a person who sees them in the game.

### A refresh gives new packs their number

- Then all new packs are the same. But Grooverr would change files that a person put there, without a question.

## Consequences

- To move a series to the top changes a small file in each pack of the series below it, and the file sync sends them all.
- The game shows the new order at its next start, after the sync.
- A pack that is restored gets its old name back. In the game, it leaves its series until the next OrderSeries.
- A series whose own name starts with two digits and a space, such as `10 Years`, has the name `Years` in Grooverr, and place 10.
- If the game takes its series from folders (`SelectMusicSeriesSource`), it does not see the numbers.
