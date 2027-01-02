---
status: accepted
updated: 2027-01-02
design:
  - ../adr/0024-inside-or-outside-the-game.md
  - ../adr/0004-original-files.md
  - ../adr/0018-deployment.md
---

# PRD: Existing library

## Problem

- A person who tries Grooverr has a library already: years of packs, in a folder that the game
  reads, in an order that works.
- They do not trust a new program with it. A tool that first wants to move, rename or import
  everything is not tried at all.
- They decide in the first minutes if it is worth keeping.

This PRD is about a library on the machine of the game. With a library on a server that syncs to the
game, all steps are the same.

## Behavior

The user goes one step at a time. Each step has a value of its own, and nobody must take the next.

### Step 1: Look

Grooverr only reads. The game does not notice it.

- Start Grooverr with the folder of the game → make the first user → the library shows, and fills
  while Grooverr reads it. There are no other questions.
- The page says what it found: packs, songs, players, and songs that it could not read.
- The packs folder is set too high or too low → the page says what it found there, and which folder
  is probably right. It does so only if it is clear: the packs are all in a folder `Songs`, or nothing is found here but one level up or down.
- From then on, without a change to any file:

| A player wants to             | Gets                                                                        |
| ----------------------------- | --------------------------------------------------------------------------- |
| Find a song from the sofa     | Search and filters over all packs, on a phone                               |
| Know if a chart is good       | A [preview](preview.md) with music and arrows                               |
| Play something new            | Songs at their level that they have never played                            |
| Know the state of the library | Songs that cannot be read, copies in several packs, and packs with ITG sync |
| Get advice                    | An agent that knows their songs, hearts and scores                          |
| Find new packs                | [Search on sites](discovery.md), which shows what they have already         |

### Step 2: Lists

- Make a playlist or set a heart → it shows in the game, as in the [players](players.md) PRD.
- The playlists and hearts that were there before → they show in Grooverr, and stay as they are.

### Step 3: Corrections

- Correct the series of some packs, or the sync of a song → the game shows it, as in the [library](library.md) PRD. Until then, Grooverr
  has changed no pack.
- Restore it → the files are as before.

### Leave

- Stop using Grooverr → the game works as before. The playlists, hearts and corrections stay.

### When something fails

- Grooverr may not write in a folder → all that only reads works. What needs to write is off, and
  says why and how to change it.
- No songs, players, courses or playlists for everybody are left in their folder, such as with a disk that is not connected → the page
  says so, and shows what was there before. Who did delete the last course or playlist deletes it in Grooverr too.
- There are no players, such as with only ITGmania → songs, preview and search work. The page of
  players says that it needs a profile of DeadSync.

## Acceptance criteria

1. **AC-1** After step 1, with a full refresh, a search and a preview, the folders of the game have the
   same files, with the same content, names and times. _Check: system test._
2. **AC-2** All of step 1 works when Grooverr can only read the folders. _Check: system test._
3. **AC-3** From the first start to a page with songs, the user fills in one form: the name and
   password of the first user. _Check: system test._
4. **AC-4** The first songs show within 10 s of the first start, in a library of 10,000 songs
   (target; bench confirms). _Check: bench._
5. **AC-5** After step 3 and a restore of all, the packs have the same files with the same content as before. _Check: system test._
6. **AC-7** After Grooverr and all its own folders are deleted, DeadSync's own code finds the same
   songs, playlists and hearts in the folders of the user. _Check: system test._
7. **AC-8** A folder that is empty at a refresh removes no song from Grooverr and no
   line from a playlist. _Check: system test._
8. **AC-9** Playlists and hearts that were there before Grooverr are byte-identical until a user
   edits them. _Check: system test._
9. **AC-10** A packs folder that has the folder with the packs in it, or that is itself one pack, gives a health issue that names the right folder. A normal and an empty library
   give none. _Check: system test and page flow._
10. **AC-11** The folders of the players, courses and playlists are gone, are empty, or have only the files of a sync tool → all stay, and a health issue names each
    folder. While others are left, one that is deleted is gone. _Check: system test._

## Boundaries

### Covered by other PRDs

- Correct packs and songs → the [library](library.md) PRD.

### Not planned

- Move, rename or clean up an existing library.
- Change the settings of the game. Grooverr says what to change.
- Take over data from other tools.
