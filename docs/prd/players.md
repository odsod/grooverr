---
status: accepted
updated: 2027-01-02
design:
  - ../adr/0005-player-data.md
  - ../adr/0006-file-sync-is-external.md
  - ../adr/0012-users-and-rights.md
  - ../adr/0046-players-of-sites.md
  - ../adr/0048-one-play-from-several-records.md
---

# PRD: Players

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
- Add a song of the library to a playlist or to favorites → it is on that list in the game. This works for every user who can edit the list. A song
  that must be downloaded first needs the Editor role.
- Heart a level of a song in Grooverr → the song is a favorite in the game.
- Select many songs in Library and give them hearts → the page asks at which levels, one difficulty for all or another for a song, or all levels. Selected charts get them at once.
- Select many songs in Library and put them in a course → the page asks for the course, and then for the levels in the same way. A course takes no edits, and the page says how many songs
  are left out.
- Heart a song that is in several packs → every copy shows the heart. Remove it from one →
  it is gone from all.
- Heart a pack in Library → it is a favorite in the game, and the filter "Hearts" finds it. Its songs get no heart from it. ITGmania has no hearts on packs.
- Finish a song → the score shows on every copy.
- Heart or unheart a song in the game → Grooverr shows the same after the sync.
- Finish a song in the game → the score shows in the player's history after the
  sync, with its grade, score, EX score and misses. A play that failed says how far it came.
- Finish a course in the game → the history shows it with the name of the course. If the game has the courses in another
  folder than Grooverr, as with Docker or on another machine, an Admin must first say where, in the settings of the game.

### Progress

- Open the scores → singles and doubles each have the number of plays of each level, and a line for each level with the
  typical score of each day. The style that was played last is first.
- Choose a level → its line stands out, and the list has only its plays.
- Pass a level that is higher than all passed before in that style → the play and the line say so. The first pass of
  all in a style does not count, and neither does slower music.
- Pass a chart that failed before, or beat the best score on it → the play says so. Another speed of the music is another task. Where a site does not say the
  speed, or if a play was passed, Grooverr does not know if a later play is better. Then it says nothing, because a missed win is better than a false one.

### A play of somebody else

- Somebody danced with the profile of another person → a user deletes the play, and it is gone from the history, the lines and
  the best scores. A user with the Editor role can do so for all players.

### Plays from a site

- Search for your name on a site, such as ArrowCloud, and choose yourself → the plays from there show among your own, the newest first. No login to the site is needed.
- Play a song that the game also sends to the site → it shows once.
- Each play says if it is from the game, from a site, or both. If only a site has it, it says when the site received it, because nobody knows when it was danced.
- Plays that come to the site later → they are here within a day, or at once with a button.
- Take the link away → the plays that only the site had are gone. Those of the game stay.
- Delete a play that the site has too → it does not come back. On the site it stays.
- The game does not show the plays of a site.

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
- The only Admin forgot the password → the login says how to get a new one on the server, which an agent can do too. The old logins end, and nothing
  else is lost.
- The game machine is off → changes wait, and arrive when it is on again.
- The player and Grooverr changed the same favorites while the machines were not connected, and a sync tool such as Syncthing kept
  both files → Grooverr names the second file and the songs that have a heart only there. The player sets them again, and deletes that file.
- The same for a playlist or a name → Grooverr names the second file. It does not show as another playlist in Grooverr.
- The site of a link is down → the plays that came before still show, and new ones come when it is back.
- The linked player is gone from the site → the player says so.

## Acceptance criteria

1. **AC-1** DeadSync's own code reads each playlist that Grooverr writes, with
   the same songs, sections and order. _Check: system test._
2. **AC-2** A favorite added in Grooverr during a game session is still there
   after the player hearts another song in that session. _Check: system test._
3. **AC-3** A favorite removed in the game is gone in Grooverr within 60 s after
   the file arrives. _Check: system test._
4. **AC-4** Grooverr never changes a score file, and deletes one only when a user does. In `profile.ini` it changes only the name and the initials,
   and only when a user does. _Check: system
   test._
5. **AC-5** The database is deleted and Grooverr starts again → all favorites,
   playlists and scores of the game are there. _Check: system test._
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
11. **AC-11** Each level that was passed has a line with the middle score of its passed plays of each day, apart for
    singles and doubles. _Check: page flow._
12. **AC-12** The first pass at a level above all those passed before in the same style has a mark in the list and on
    the line. _Check: page flow._
13. **AC-13** A deleted play is gone in Grooverr, and in the game after it loads the profile. The best score is then that of the
    other plays. _Check: system test._
14. **AC-14** A conflict copy of favorites gives a health issue with the songs that have a heart only there, and one of a playlist gives a
    health issue and no playlist. The issue is gone within 60 s after the file is deleted. _Check: system test._
15. **AC-15** An Admin gets a new password on the server while it runs → they log in with it and not with the old one, all their old logins have ended, and
    all API keys work as before. _Check: system test._
16. **AC-16** A play that is in a file of the game and on a linked site shows once, whichever comes first. _Check: system test._
17. **AC-17** Two plays of one chart in a row with the same result stay two plays. _Check: system test._
18. **AC-18** A deleted play does not come back after the site is read again, also if the site got it after that. _Check: system test._
19. **AC-19** After a link is taken away, only the plays from files of the game are left. _Check: system test._
20. **AC-20** A first reading that is stopped at any point has all plays, each once, after the next start. _Check: system test._
21. **AC-21** Grooverr asks for no login key of a site, and sends nothing to it about a play. _Check: system test._
22. **AC-22** A play that only a site has shows when the site received it, and is never shown as danced at that time. _Check: system test and page flow._
23. **AC-23** A play of a course has its name, also if the game has the courses in another folder or on Windows. After the course is
    deleted, the play is still there. _Check: system test._
24. **AC-24** Two quick changes of a playlist or a course both stay. _Check: page flow._
25. **AC-25** A player sets a heart on a pack on the page → the filter "Hearts" finds it, and a second press takes it back. _Check: page flow._
26. **AC-26** A person gives hearts to many songs, and chooses the level of each, or all levels → exactly those charts have a heart. Many charts get theirs without a question. If all have one, a
    press takes them away. _Check: page flow._
27. **AC-27** An Editor puts many songs in a course, or in a new one, and chooses the level of each → they are at its end at those levels. Many charts go in without a question. What is in
    it already stays where it is. _Check: page flow._

## Boundaries

### Covered by other PRDs

- Packs and songs → the [library](library.md) PRD.

### Not planned

- Change speed, noteskin and other play options. The game owns them
  ([ADR-0005](../adr/0005-player-data.md)).
- Suggestions with approval, votes or comments. A playlist does most of it.
- An agent inside Grooverr. Agents are outside and use the API.
- Correct the typical score for how hard each chart is within its level.
- Send scores to GrooveStats or ArrowCloud. The game does that.
- Prove that a player of a site is you. The plays there are public, and a link changes only what Grooverr shows.
