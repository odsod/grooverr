# PRD: Players

- Status: Draft
- Updated: 2026-12-28
- Design: [ADR-0005](../adr/0005-player-data.md),
  [ADR-0006](../adr/0006-file-sync-is-external.md),
  [ADR-0012](../adr/0012-users-and-rights.md)

## Problem

- Choosing songs on a dance pad is slow. A player wants to do it on a phone or
  computer, before they dance.
- People in one home share a game, but not a taste or a level.
- What a player likes and plays tells an agent what to suggest next. The player wants to try the
  suggestions in the game, and to get rid of bad ones.

## Behavior

- Each player from the game shows in Grooverr, with the same name.
- Make or rename a player in Grooverr → the game shows it after the sync and the next load of the profiles.
- A user edits the lists of their own player, and the lists for everybody. A user with the Editor
  role can edit all lists.
- Make, rename, order or delete a playlist → the game shows it after the sync
  and the next load of the profile.
- A playlist can have sections, and keeps its order.
- Add a song of the catalog to a playlist or to favorites → it comes into the game too, if the filter of the game
  asks for lists and hearts, as Grooverr proposes. This works for every user who can edit the list. A song
  that must be downloaded first needs the Editor role.
- Heart a song in Grooverr → it is a favorite in the game, at every difficulty.
- Heart a song that is in several packs → every copy shows the heart. Remove it from one →
  it is gone from all.
- Finish a song → the score shows on every copy.
- Heart or unheart a song in the game → Grooverr shows the same after the sync.
- Finish a song in the game → the score shows in the player's history after the
  sync.
- Take a song off its last list → it leaves the game too, with the same filter.

### Suggestions

- An agent or a friend adds songs to a playlist, such as `Suggestions` → the player finds it in
  the game and in Grooverr, and can try the songs. Section titles say why they are there.
- A good song → the player hearts it, or moves it to another list.
- A bad song → the player moves it to a list such as `Not for me`. Agents are told to read that
  list first.

### When something fails

- A player changes favorites in Grooverr while they dance → the change is kept,
  and the game shows it after the next load of the profile.
- A favorite is added in Grooverr and then removed in the game → it can come
  back once. Remove it again.
- A playlist names a song that is not in the game → Grooverr marks the song, and
  the rest of the playlist works.
- The game machine is off → changes wait, and arrive when it is on again.

## Acceptance criteria

1. **AC-1** DeadSync's own code reads each playlist that Grooverr writes, with
   the same songs, sections and order. _Check: system test._
2. **AC-2** A favorite added in Grooverr during a game session is still there
   after the player hearts another song in that session. _Check: system test._
3. **AC-3** A favorite removed in the game is gone in Grooverr within 60 s after
   the file arrives. _Check: system test._
4. **AC-4** Grooverr never changes a score file. In `profile.ini` it changes only the name and the initials,
   and only when a user does. _Check: system
   test._
5. **AC-5** The database is deleted and Grooverr starts again → all favorites,
   playlists and scores are there. _Check: system test._
6. **AC-6** The setup guide leaves the login keys for GrooveStats and ArrowCloud
   on the game machine. _Check: manual._
7. **AC-7** A heart set on one copy of a song shows on all its copies, and is gone from
   all after it is removed from any. _Check: system test._
8. **AC-8** A Member can edit the lists of their own player and those for everybody, and not
   those of another player. _Check: system test._
9. **AC-9** The same call with the same role gives the same result for a person and for an API
   key. _Check: system test._
10. **AC-10** A key cannot do more than its user, also after the user's role is lowered.
    _Check: system test._

## Boundaries

### Covered by other PRDs

- Which songs the game shows → the [catalog](catalog.md) PRD.

### Not planned

- Change speed, noteskin and other play options. The game owns them
  ([ADR-0005](../adr/0005-player-data.md)).
- Suggestions with approval, votes or comments. A playlist does most of it.
- An agent inside Grooverr. Agents are outside and use the API.
- Send scores to GrooveStats or ArrowCloud. The game does that.
