---
status: accepted
updated: 2027-01-02
design:
  - ../adr/0024-inside-or-outside-the-game.md
  - ../adr/0004-original-files.md
  - ../adr/0018-deployment.md
  - ../adr/0057-games-and-song-folders.md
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

- Start Grooverr with the folder of the game → make the first user → the page shows the game and the songs that it found, with what is in them → confirm →
  the page asks who of the players you are → choose one, or nobody → the library shows, and fills while Grooverr reads it. There are no other questions.
- Several games or song folders are found → each is in the list, and the user takes away what they do not want.
- Nothing is found → the page says what is in the folder that it was given, and how to give it another one. The user can also make an empty song folder.
- Give the prompt of the README to an agent → it finds the game, starts Grooverr, and asks the same questions in the conversation. The person needs the page only for
  the password, or not at all if the agent has a store of secrets.
- Stop halfway → the page or an agent goes on with the next step.
- With one game and one song folder, no page names them, except Settings. With two or more, the page says which one a thing is in.
- The page says what it found: packs, songs, players, and songs that it could not read.
- A song folder is set too high or too low → the page says what it found there, and which folder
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

### More than one

- Settings has a list of games and a list of song folders. Add another → its players or its packs show beside the others. Take one away → it is gone from
  Grooverr, and its files stay as they are.
- Turn off "Count the plays" of a game, such as a version for development → its plays are gone from scores and numbers, and its files stay as they are. Turn it on → they are back.
- The same person plays in two games → join the two profiles → their plays, hearts and lists are together. A copy of a profile is joined by itself.

### ITGmania, StepMania and Project OutFox

- Add the data folder of one of them → its players show with their scores, hearts and playlists. Grooverr changes nothing there, and offers nothing that would.
- The game keeps only the best scores of each chart, as ITGmania does → Settings says at the game that plays can be missing, and which setting of the game keeps them from now on.
- A play or heart is of a song that is not in the library → it shows with the folder of the song. Add the song → it shows as any other.
- Play in ITGmania and in DeadSync → both show for one player, by itself if DeadSync imported the profile, else after the two are joined.

### Only look

- Mount all folders, or only the songs, as read-only → Grooverr works, with no warning. The page says one time what that means, and offers nothing that cannot work there.
- Find a pack in Discover → a link to its page on the site, in place of "Get".
- Mount the folder so that it can be written, and start again → all is offered, with nothing to set in Grooverr.

### When something fails

- The folder is not connected to the computer, so that all is lost with the container → the page says so before anything is made there.
- The rights of a folder do not let Grooverr write → all that only reads works. The page warns, and says which user owns the folder and which one runs Grooverr.
- No songs, players, courses or playlists for everybody are left in their folder, such as with a disk that is not connected → the page
  says so, and shows what was there before. Who did delete the last course or playlist deletes it in Grooverr too.
- There are no players, such as with only Etterna → songs, preview and search work. Where
  hearts and scores would be, the page says which games it can read.

## Acceptance criteria

1. **AC-1** After step 1, with a full refresh, a search and a preview, the folders of the game have the
   same files, with the same content, names and times. _Check: system test._
2. **AC-2** All of step 1 works when Grooverr can only read the folders. _Check: system test._
3. **AC-3** From the first start to a page with songs, the user fills in one form, the name and
   password of the first user, confirms what was found, and
   chooses who they are. _Check: system test._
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

11. **AC-12** To add and then take away a game and a song folder leaves each file with the same content, name and time. _Check: system test._
12. **AC-13** With one game and one song folder, no page but Settings and the first start shows the word game or song folder as a choice, filter or label. With two,
    each pack, playlist and course says which one it is in. _Check: page flow._
13. **AC-14** A play that is in two games, such as after a copy of the data folder, counts once. _Check: system test._
14. **AC-15** In a container without a mount for the data or the database, a health issue says so before the first download. _Check: system test._

15. **AC-16** An agent with only the prompt of the README gets from a computer with DeadSync to a library with its songs and a linked player. It asks before it starts
    anything or adds anything, and no password or key is in the conversation. _Check: manual, before a release that changes the guide._
16. **AC-17** A start with no mount, an empty folder, a folder of another user, and a folder with something else each gives its own hint, the same in the API and on the
    page. _Check: system test and page flow._

17. **AC-18** With all folders mounted as read-only, there is no health issue, no error in the log in an hour of work, and no button that fails. _Check: system test and page flow._
18. **AC-19** With songs that are read-only and profiles that are not, a heart and a playlist reach the game, and a correction fails with `READ_ONLY`. _Check: system test._
19. **AC-20** A folder that the rights close gives one health issue with the numbers of both users. _Check: system test._

20. **AC-21** The plays of a game that do not count are in no list and no number, unless another game or a site has them too. No file changes. _Check: system test._

21. **AC-22** A profile of each of ITGmania, StepMania and Project OutFox shows the name, the scores with judgments and times, the hearts and the playlists that are in their files. No file changes, and no file with
    login keys is opened. _Check: system test._
22. **AC-23** A profile of ITGmania and its import in DeadSync are one player, and each play that both have counts once. _Check: system test._

## Boundaries

### Covered by other PRDs

- Correct packs and songs → the [library](library.md) PRD.

### Not planned

- Move, rename or clean up an existing library.
- Change the settings of the game. Grooverr says what to change.
- Take over data from other tools.
