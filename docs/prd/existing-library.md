# PRD: Existing library

- Status: Draft
- Updated: 2026-12-28
- Design: [ADR-0024](../adr/0024-inside-or-outside-the-game.md),
  [ADR-0004](../adr/0004-packs-and-projections.md),
  [ADR-0018](../adr/0018-deployment.md)

## Problem

- A person who tries Grooverr has a library already: years of packs, in a folder that the game
  reads, in an order that works.
- They do not trust a new program with it. A tool that first wants to move, rename or import
  everything is not tried at all.
- They decide in the first minutes if it is worth keeping.

This PRD is about a library on the machine of the game. With a library on a server that syncs to the
game, steps 1 and 2 are the same, and in step 3 the sync tool gets the second folder.

## Behavior

The user goes one step at a time. Each step has a value of its own, and nobody must take the next.

### Step 1: Look

Grooverr only reads. The game does not notice it.

- Start Grooverr with the folder of the game → make the first user → the library shows, and fills
  while Grooverr reads it. There are no other questions.
- The page says what it found: packs, songs, players, and songs that it could not read.
- A folder is one level too high or too low → the page says what it found there, and which folder
  is probably right.
- From then on, without a change to any file:

| A player wants to             | Gets                                                                        |
| ----------------------------- | --------------------------------------------------------------------------- |
| Find a song from the sofa     | Search and filters over all packs, on a phone                               |
| Know if a chart is good       | A [preview](preview.md) with music and arrows                               |
| Play something new            | Songs at their level that they have never played                            |
| Know the state of the library | Songs that cannot be read, copies in several packs, and packs with ITG sync |
| Get advice                    | An agent that knows their songs, hearts and scores                          |
| Find new packs                | [Search in indexers](discovery.md), which shows what they have already      |

### Step 2: Lists

- Make a playlist or set a heart → it shows in the game, as in the [players](players.md) PRD.
- The playlists and hearts that were there before → they show in Grooverr, and stay as they are.

### Step 3: Choose what the game shows

For a player who wants to hide songs, or to have the same sync in all of them.

- Turn it on → Grooverr makes a second song folder for the game, with every song in it. The page
  says which setting of the game to change, and how to change it back.
- The user changes the setting → the game shows the same songs as before. Playlists, hearts and
  scores are there.
- Now a list such as `Hidden` takes songs out of the game, and a filter can do more, as in the [catalog](catalog.md) PRD.
- Copy a pack into the old folder by hand → it is in the game after the next refresh, as before.
- Songs stay as published until the user chooses a sync. The page explains when to do that.
- Turn it off → change the setting back. The second folder can go, and nothing is lost.

### Leave

- Stop using Grooverr → the game works as before. The playlists and hearts stay.

### When something fails

- Grooverr may not write in a folder → all that only reads works. What needs to write is off, and
  says why and how to change it.
- The folder is empty or gone, such as a disk that is not connected → the page says so. Grooverr
  does not take songs out of lists or out of the game because of it.
- There are no players, such as with only ITGmania → songs, preview and search work. The page of
  players says that it needs a profile of DeadSync.
- The second folder cannot share the disk space of the first → Grooverr says so before it makes
  anything, with the space that copies would take.
- The game still reads the old folder too → hidden songs still show. The guide names this as the
  first thing to check.

## Acceptance criteria

1. **AC-1** After step 1, with a full refresh, a search and a preview, the folders of the game have the
   same files, with the same content, names and times. _Check: system test._
2. **AC-2** All of step 1 works when Grooverr can only read the folders. _Check: system test._
3. **AC-3** From the first start to a page with songs, the user fills in one form: the name and
   password of the first user. _Check: system test._
4. **AC-4** The first songs show within 10 s of the first start, in a library of 10,000 songs
   (target; bench confirms). _Check: bench._
5. **AC-5** After step 3 is turned on, DeadSync's own code finds the same packs, songs and chart
   hashes in the second folder as in the first. _Check: system test._
6. **AC-6** Steps 1 to 3, with songs hidden and corrected, change, move and delete no file in the
   folder that was there. _Check: system test._
7. **AC-7** After Grooverr and all its own folders are deleted, DeadSync's own code finds the same
   songs, playlists and hearts in the folders of the user. _Check: system test._
8. **AC-8** A library folder that is empty at a refresh removes no song from the second folder and no
   line from a playlist. _Check: system test._
9. **AC-9** Playlists and hearts that were there before Grooverr are byte-identical until a user
   edits them. _Check: system test._

## Boundaries

### Covered by other PRDs

- Hide, add and correct songs → the [catalog](catalog.md) PRD.

### Not planned

- Move, rename or clean up an existing library.
- Change the settings of the game. Grooverr says what to change.
- Take over data from other tools.
