---
status: accepted
updated: 2027-01-02
design:
  - ../adr/0014-chart-preview.md
  - ../adr/0009-sites.md
  - ../adr/0033-places-and-patterns.md
  - ../adr/0052-exact-preview-sync.md
  - ../adr/0053-cel.md
---

# PRD: Preview

## Problem

- Many charts have a good song and bad steps, or the other way around. Level and BPM do
  not show it.
- A player wants to judge a song before they download it, and before they stand on the
  pad.

## Behavior

- Press play on a song, anywhere in Grooverr → the music plays and the arrows scroll up
  to their targets in time with it. They look and move as in Cel, a noteskin that players know from the game: the colors
  flow through the arrows, the mines turn and the targets pulse with the beat.
- The device asks for less motion → the arrows go up, and nothing else moves but a short flash on each step.
- It starts at the part that the song's maker chose as sample → a player can jump to any
  other part.
- Choose another difficulty → the arrows change, and the music goes on.
  - The levels to choose from are in the panel of the open song. They are above the arrows only if another song or page is open, or on a phone, where the arrows cover the panel.
- A graph shows how dense the steps are over the whole song. Press in it → jump there.
- Change the scroll speed → it stays for the next song.
- Turn on the clap → a sound on each step, to hear if the steps fit the music. It stays on for the next song.
- The sound comes late, such as in Bluetooth headphones → set an offset in the preview. This device keeps it.
- Go to the next or the previous song from the bar → its preview starts, with the same difficulty if the song has it. The list is the one that
  the preview came from: a pack, a playlist, the hearts, or the results of a search, in the order that shows.
  - Songs that have no preview, or no steps in the chosen style, are left out.
  - If a song is open in the page with the list, the page opens the new one. So the heart and the plus are for what plays.
  - On another page, the preview still goes through its list.
- Heart the song, or add it to a playlist or the game, without leaving the preview.
- It works for songs in the library, and for songs on a site that allows it.

### When something fails

- The site cannot give a preview → the song says so, and has no play button.
- The music cannot be played in this browser → the arrows still scroll, and a message
  says why there is no sound.
- The chart cannot be read → the reason shows, and the music still plays.
- There is no other song in that direction → the button says so, and cannot be pressed.
- The site is slow → a message says that the song is loading. The arrows and the music start together.

## Acceptance criteria

1. **AC-1** The notes of a preview are the same as DeadSync's own code gives for the song in the game, in time,
   column and type. _Check: system test._
2. **AC-2** Each picture shows the arrows within 5 ms of where the sound is, as the browser reports its output. This
   is also so after a pause, a jump and another difficulty, and at the end of a song of 10 minutes (target; bench confirms). When the screen
   shows the picture is not in this number. _Check: bench._
3. **AC-3** A preview from the library starts within 1 s on a home network (target; bench
   confirms). _Check: bench._
4. **AC-4** A page with a list of songs from a site fetches no preview until a user
   presses play. _Check: system test._
5. **AC-5** A preview of a song that is not in the library adds nothing to the library.
   _Check: system test._
6. **AC-6** All controls work with touch on a screen 360 px wide. _Check: manual._
7. **AC-7** Next and previous go through a pack, a playlist and the results of a search in the order that shows, and stop at the first and the
   last song. _Check: page flow._
8. **AC-8** In Discover, next and previous fetch only the song that they go to. _Check: page flow._
9. **AC-9** Each clap is within 1 ms of its step in the music (target; bench confirms). _Check: bench._
10. **AC-10** The offset of a device moves the arrows against the sound, and not the claps against the music. _Check: page flow._

## Boundaries

### Covered by other PRDs

- Search on sites → the [discovery](discovery.md) PRD.

### Not planned

- Play the game in the browser, with scores.
- Edit steps.
- Show the game's effects or videos, or a choice of noteskins.
