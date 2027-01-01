---
status: accepted
updated: 2027-01-01
design:
  - ../adr/0014-chart-preview.md
  - ../adr/0009-indexers.md
  - ../adr/0033-places-and-patterns.md
---

# PRD: Preview

## Problem

- Many charts have a good song and bad steps, or the other way around. Level and BPM do
  not show it.
- A player wants to judge a song before they download it, and before they stand on the
  pad.

## Behavior

- Press play on a song, anywhere in Grooverr → the music plays and the arrows scroll up
  to their targets in time with it.
- It starts at the part that the song's maker chose as sample → a player can jump to any
  other part.
- Choose another difficulty → the arrows change, and the music goes on.
- A graph shows how dense the steps are over the whole song. Press in it → jump there.
- Change the scroll speed → it stays for the next song.
- Turn on the clap → a sound on each step, to hear if the steps fit the music. This comes after the basic features, because it must be exact.
- Go to the next or the previous song from the bar → its preview starts, with the same difficulty if the song has it. The list is the one that
  the preview came from: a pack, a playlist, the hearts, or the results of a search, in the order that shows.
  - Songs that have no preview, or no steps in the chosen style, are left out.
  - If a song is open in the page with the list, the page opens the new one. So the heart and the plus are for what plays.
  - On another page, the preview still goes through its list.
- Heart the song, or add it to a playlist or the game, without leaving the preview.
- It works for songs in the library, and for songs in an indexer that allows it.

### When something fails

- The indexer cannot give a preview → the song says so, and has no play button.
- The music cannot be played in this browser → the arrows still scroll, and a message
  says why there is no sound.
- The chart cannot be read → the reason shows, and the music still plays.
- There is no other song in that direction → the button says so, and cannot be pressed.
- The indexer is slow → a message says that the song is loading. The arrows and the music start together.

## Acceptance criteria

1. **AC-1** The notes of a preview are the same as DeadSync's own code gives for the song in the game, in time,
   column and type. _Check: system test._
2. **AC-2** Arrows reach their target within 20 ms of the beat in the sound, on a
   computer and on a phone (target; bench confirms). _Check: bench._
3. **AC-3** A preview from the library starts within 1 s on a home network (target; bench
   confirms). _Check: bench._
4. **AC-4** A page with a list of songs from an indexer fetches no preview until a user
   presses play. _Check: system test._
5. **AC-5** A preview of a song that is not in the library adds nothing to the library.
   _Check: system test._
6. **AC-6** All controls work with touch on a screen 360 px wide. _Check: manual._
7. **AC-7** Next and previous go through a pack, a playlist and the results of a search in the order that shows, and stop at the first and the
   last song. _Check: page flow._
8. **AC-8** In Discover, next and previous fetch only the song that they go to. _Check: page flow._

## Boundaries

### Covered by other PRDs

- Search in indexers → the [discovery](discovery.md) PRD.

### Not planned

- Play the game in the browser, with scores.
- Edit steps.
- Show the game's effects, videos or noteskins.
