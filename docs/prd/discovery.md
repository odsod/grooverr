---
status: accepted
updated: 2027-01-02
design:
  - ../adr/0009-sites.md
  - ../adr/0042-numbers-of-sites.md
  - ../adr/0037-one-catalogue.md
  - ../adr/0038-events.md
  - ../adr/0036-files-on-another-host.md
  - ../adr/0033-places-and-patterns.md
  - ../adr/0004-original-files.md
  - ../adr/0044-convert-dwi.md
  - ../adr/0046-players-of-sites.md
  - ../adr/0049-signs-in-the-top-bar.md
  - ../adr/0055-search.md
---

# PRD: Discovery

## Problem

- Packs are spread over many sites, and each site works in its own way.
- A player wants to know if they already have a pack before they download it.
- Getting a pack into the game by hand takes many steps.

## Behavior

- Open Discover without a search → the events that are active, then the packs, songs and step artists that people play most. Each list has all that there is. The songs are those that people play most this week, each
  once, whatever pack they are in.
- Press a kind of pack there, such as technical, stream or double → all packs that a site says are of this kind, those that people play most first. The words
  come from the sites, so a pack that no site sorts is not there, and the page says so.
- Where a site says it, a popular pack shows its plays and players of this week, how the players changed from week to week, and its popularity. Where a site does not, nothing takes that place.
- Search → results from all enabled sites in one list. Each result shows its
  site, size, number of songs if known, and whether the library has it.
- Each pack says how large its download is, where a site says it, and a list can show the smallest first. It is the size of the archive, so the pack takes more space in the library.
- The same pack on several sites → one result that names each of them. A download uses the first in the order that an Admin
  chose, and the person can choose another.
- Download needs the Editor role. Another user sees who can do it.
- Get a pack → it shows in the queue with its progress, and then in the library.
- On each page, the top bar shows how many downloads are at work, also those that somebody else started → press it, and the queue opens over the page, with its progress and who started each. An Editor can stop, clear
  and retry there, and choose an archive to upload.
- Get one song, where the site offers it → only that song is downloaded. Its
  pack shows as incomplete. "Get all" brings the rest from the same place.
- The pack that is there is another copy, with songs that the download does not have → nothing is added, and the queue says why.
- Paste a link or upload an archive → it goes through the same queue.
- A download has songs in an old format that the game does not read → they are converted, and can be played like all others.
- Paste a link to a pack on StepManiaOnline, or to a file on Google Drive or Dropbox → Grooverr gets the file behind it.
- A new pack is in the game after the sync and the next start or reload. The player can put its songs on a list at once.
- Open a pack in the results → its songs with their levels show, where the site offers them. Each can be
  played as a preview, or downloaded by itself.
- There are several song folders → a person chooses where new songs go, and the page remembers it. Each download in the queue says where it goes.
- A download is done → a link goes to its pack, or to its song. It can go on a playlist at once.
- Open Discover again on the same day, also after the server started again → the lists are there at once, and no site is asked.
- "Look again" → the sites are asked now.
- Search for a player of a site, such as somebody from a stream, and follow what they play → Discover can show the packs and songs that they play, the last played first. The
  Editor role is needed, and the list of such players is for everybody.
- See what these players played, the last first: who, which song, when and how well → get a song from there.
- Choose one of these players, or all → with the other filters, such as what the library does not have.
- Sites page → turn sites on and off, test them, and see their status.
- Open your account in Settings → the end of the page thanks DeadSync, whose code Grooverr is built from, with a link to buy its author a coffee, and
  each site that Discover can ask, with a link to it. Each user sees it, and a site that is off is there too.

### When something fails

- A site is down → the other results still show, and the site is named with
  the reason. What it answered before still shows, with its age.
- A site blocks programs → its packs stay, with the age of its lists. The site says so, and when Grooverr asks again. A download from it stops at once, and names the page of the file.
- A song cannot be found in the archive of its pack → the queue says so, and to get the whole pack.
- A download stops → the queue shows the reason and a way to try again.
- A download has failed → the top bar shows a red dot on the downloads on each page, until an Editor retries or clears them. A Member sees the reason in the queue, and no red
  dot.
- A link has no file that Grooverr can get, such as one to Mega or to a web page → the queue says so, and to get the file in a browser and upload it.
- An archive has no songs, none that the game can play, or is not safe to open → it stays in the queue with the
  reason, and nothing is added to the library.
- A song that one of these players plays is in no pack that Grooverr knows → it shows in what they played, but cannot be got there.
- The server restarts during a download → the item is still in the queue.

## Acceptance criteria

1. **AC-1** With one site down, a search returns the results of all others.
   _Check: system test._
2. **AC-2** No pack or song is downloaded without a request from a person or an
   agent. _Check: system test._
3. **AC-3** A download that is stopped at any point leaves no partial song in the
   library. _Check: system test._
4. **AC-4** An archive with a path outside its folder, or a symlink, adds nothing
   to the library. _Check: system test._
5. **AC-5** Getting one song and then its pack gives the same files as getting the
   pack at once. _Check: system test._
6. **AC-7** To list the songs of a pack reads no archive of the site. _Check: system test._
7. **AC-8** To download a song after its preview fetches no file twice. _Check: system test._
8. **AC-9** The same list asks no site again within 24 hours, also after a new start of the server. _Check: system test._
9. **AC-10** With a site down, what it answered before shows with its age, and the site is named. _Check: system test._
10. **AC-11** A pack that several sites have is one result, with each of them. _Check: system test._
11. **AC-12** With a site down, also after 30 days, its packs stay, and it is named. With it turned off, they go. _Check: system test._
12. **AC-13** After the first reading, a list of all packs asks no site. _Check: system test._
13. **AC-14** A pack of an event shows under it in Discover and in the library, also if it was there before. _Check: system test._
14. **AC-16** A filter by level leaves out packs whose levels are not known, and the page says so. _Check: system test._
15. **AC-17** A pack that was in the library before gets its tags and its event without an action of a person, and keeps them with the sites down and after
    a new start. _Check: system test._
16. **AC-15** After the plays of a pack were counted, no name, ID or score of a player that nobody chose is in the database, a log or an answer. _Check: system test._
17. **AC-18** A song in a folder of a person's own names the packs of the catalogue that have the same chart. A song that no site knows says nothing. _Check: system test._
18. **AC-19** A site that refuses with status 403 keeps its lists, is named as blocked, and is asked again by itself, also after a new start. _Check: system test._
19. **AC-20** A site that is slow or blocked does not hold up the reading of another one, and a person does not wait for a reading in the background. _Check: system test._
20. **AC-21** Another order never changes how many packs there are. _Check: page flow._
21. **AC-22** A pack shows the same facts in Packs, Events, Step artists and Library, but the plays in Library are those of the players of this server. _Check: page flow._
22. **AC-23** An empty list names the filter that caused it, and says that the library has all only if that is so. _Check: page flow._
23. **AC-25** The plays of the most played packs are counted first, and those of a pack not again within 7 days, also after a new start. _Check: system test._
24. **AC-26** A song that is in several packs can show once, and names its other packs. _Check: system test and page flow._
25. **AC-27** Discover opens on "All", with only the active events as cards. _Check: page flow._
26. **AC-28** A download with only songs in an old format → those that can be converted can be played, and the others say why. _Check: system test._
27. **AC-29** One press on a kind of pack where Discover opens shows only packs of that kind, and the back button goes back. _Check: page flow._
28. **AC-30** A filter by a player of a site gives exactly the songs of the catalogue with a chart that they played. _Check: system test._
29. **AC-31** A search for a player saves nobody. _Check: system test._
30. **AC-32** When nobody has chosen a player of a site any more, none of their plays is in the database. _Check: system test._
31. **AC-33** A player who was read today is not asked for again by itself within 24 hours, also after a new start. _Check: system test._
32. **AC-34** What a player of a site played has each play once, the last first, also those without a result. _Check: system test._
33. **AC-35** A play of a song that the library does not have, but the catalogue does, leads to a download of it. _Check: system test and page flow._
34. **AC-36** A download that was started in Discover shows its progress in the top bar of Library, and one that failed shows there as a red dot for an Editor and not for a
    Member. _Check: page flow._
35. **AC-37** Until the first lists of a site are in the catalogue, the page says that it is being read, and each list names it. So also after it was turned on, and after
    "Look again". A site that fails is named as down in its place. _Check: system test and page flow._
36. **AC-38** Each user finds DeadSync and all sites in the thanks of their account, and each link opens in a new tab. _Check: page flow._
37. **AC-39** A pack says the size of the download that "Get" starts, without a question to a site. A list can be filtered and sorted by it, and a pack whose size no site says comes
    last. _Check: system test, page flow._
38. **AC-40** Somebody else gets a pack while the Library is open → the top bar shows the download within some seconds, the queue says who started it, and the Library has the pack when it is done. _Check: page flow._
39. **AC-41** With two song folders, a person chooses once where downloads go. "Get" and an upload go there, the queue names it, and the rest of an incomplete pack goes to where the pack is. With one, no choice shows. _Check: page flow._

## Boundaries

### Covered by other PRDs

- Correct a pack → the [library](library.md) PRD.
- Hear and see a song before the download → the [preview](preview.md) PRD.

### Not planned

- A wanted list, or automatic download of new packs
  ([ADR-0009](../adr/0009-sites.md)).
- Upload packs to a site.
- Approval of downloads. Only trusted users get the right to download.
