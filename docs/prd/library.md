---
status: accepted
updated: 2027-01-02
design:
  - ../adr/0004-original-files.md
  - ../adr/0051-measured-sync.md
  - ../adr/0025-refreshing-the-library.md
  - ../adr/0034-order-of-the-series.md
  - ../adr/0006-file-sync-is-external.md
  - ../adr/0043-movement-rating.md
  - ../adr/0044-convert-dwi.md
  - ../adr/0049-signs-in-the-top-bar.md
  - ../adr/0050-jobs.md
  - ../adr/0055-search.md
  - ../adr/0056-videos.md
---

# PRD: Library

## Problem

- A level means something else in each game and pack. So a search for level 12 in a mixed library finds charts that are far apart.
- Thousands of songs are easy to collect, and hard to keep in order. Many packs have no series, a wrong name, or a sync
  that is a little off, and the game shows them as they are.
- To correct them by hand is slow, and nobody knows later what was changed.
- Packs disappear from the internet. What a player has must stay safe.

## Behavior

- The library is all packs of one or more song folders. Games read the same folders. Downloads go to the first one, if the user chooses no other.
- Search for something to play → each result is a chart, with its level and if the player has played it.
- Search for a name in any of its spellings, such as `jpop`, `j-pop` or `j pop` → the same packs, songs and charts, and the same name comes first. The last word can be unfinished.
- Search for a kind of music → also the songs whose simfile names it as the genre. An agent can ask for several names at once, of which one is enough.
- A chart for one pad → beside its level, the page shows what it plays like: "12, plays like 11.4". It comes from the movement of the
  feet, on the scale of ITG, where 12.0 to 12.9 is a 12. The level of the step artist always stays.
- A (?) beside "Plays like" → what it means, and credit to the author of the method, with a link to their article.
- Sort charts by what they play like, or filter charts and songs by it → charts from different games are together if they are equally hard.
- Packs, songs and charts show how often all players of this server have played them. Sort charts by it → the most played are first.
- Copy a pack into it by hand → it shows by itself. If the disk does not report changes, it shows after a refresh, or
  the next day.
- A pack that is there only in part is marked as incomplete.
- Open a pack that is in Discover → it says which site its copy is from. If nobody knows, an Editor can choose it from the sites that offer the pack, with
  the number of songs and the size of each. No file changes. If that copy has more songs, the pack is incomplete, and "Get all" brings the rest.
- A song that is in several packs → one line in Grooverr, with its packs. In the game, it is in each of them.
- Open a song → its copies in other packs show, each with its levels. A level that the open song has too, with the same steps, is faint. Another sync or other music is named. A press
  opens the copy. It compares the levels of the kind that is open, such as singles.
- Select songs or charts in a search or in an open pack, one by one or all → they can be put on a playlist at once. So can all songs that a filter finds, such as "on no list".
- Refresh the library → it starts at once, and the page shows the progress.
- Grooverr reads the library or a site by itself → a sign in the top bar of each page says so. A press says what it reads, how far it is, and what it did before.
- Open "Background work" → what Grooverr did by itself in the last 30 days: when, how long, how many songs are new, changed or gone, and what failed.

### Grooverr Radar

- Open a chart → a shape with six axes shows its character: what it is about, and not how hard it is. The level says that.
- Each axis has its name and its value as text. A screen reader reads the same.

| Axis       | Is                                                                     | Outer edge | The popup says                                                                                                         |
| ---------- | ---------------------------------------------------------------------- | ---------- | ---------------------------------------------------------------------------------------------------------------------- |
| **Speed**  | The most notes in one second                                           | 16         | The most notes in one second, at the fastest place of the chart.                                                       |
| **Stream** | Measures of stream, as a part of all measures                          | 80%        | How much of the chart is stream: measures with 16 steps or more, or with 8 in a fast song, from 240 BPM.               |
| **Holds**  | Holds and rolls, for each step                                         | 25%        | How often an arrow must be held down, or tapped many times.                                                            |
| **Jumps**  | Jumps, as a part of all steps                                          | 20%        | How many of the steps are two or more arrows at once.                                                                  |
| **Twist**  | Crossovers, for each step                                              | 10%        | How often the legs cross, so that the body turns.                                                                      |
| **Tricks** | Footswitches, sideswitches, jacks and brackets together, for each step | 15%        | How often the feet do something special: change on one arrow, repeat an arrow fast, or press two arrows with one foot. |

- Point at the name of an axis, press it, or reach it with the keyboard → a popup explains it, with the counts behind the value, such as "8 footswitches,
  2 jacks". Escape or a press beside it closes it.
- A measure is stream if it has 16 steps, or if it has 8 and takes one second or less, as from 240 BPM on. A fast song has its runs in eighths, and they feel the same.
  Stream of the game, such as in a breakdown, counts only those with 16.
- The axes are in this order, clockwise from the top. The edges are the same for all charts, so two shapes can be compared.
- A value above the edge → the shape stops at the edge, and the text has the real value.
- More than zero, but less than half a percent → the text is "<1%".
- Zero is on a small ring, at 10% of the way from the center to the edge, so that the shape stays whole. An axis at zero has no dot.
- On a phone, the radar is behind "More", with the other numbers.

### Columns

- Open the menu in the heading of a table → all its columns are there. Show, hide or move one → the table changes at once, and is the same after a reload in
  this browser.
- "Set back" → the columns of Grooverr are there again.
- Each kind of row has one choice, in all places that show it. The name always stays.
- A song shows the numbers of its charts, such as the average notes per second, as their range with a small bar for each difficulty. A
  full bar is the same number in all rows, so a person can compare songs. Point at the bars → the number of each difficulty. An edit
  counts in the range and has no bar.
- The format and the bitrate of the music, and the format of the simfile, are three columns of the songs, and do not show at first.
- There is no room for all columns → the last ones go to the line below the name, as a few words.

### Videos

- Some songs have a video behind the arrows. An Admin chooses if new downloads keep these videos. They do at first. To change it deletes nothing.
- "Delete videos from the disk" → it says how many there are and how much space they take, and that only a new download brings them back. After a yes, they are gone for
  everybody, and the game shows the still picture of each song.
- A video stays if it is the banner or the only background, or if the song has a script.
- The page says that this is about space on the disk, and that the game has its own option to hide videos.

### Corrections

- Correct the name, series, sort title or year of a pack → the game shows it after the sync and its next start.
- Correct the name, series or year on the page → it offers the series that are there, and a new name makes a new one. An empty field is as if the maker
  wrote nothing: the name is that of the folder. If it cannot be written, the page says why and keeps what the person typed.
- Give a pack a banner → the game shows it after the sync and its next start. The images of the pack stay.
- Correct many packs in one step → all of them change, or none.
- Ask an agent to put the packs into series → it shows which packs come into which series, and does it after a yes.
- Give the packs of a series a sort title → the game shows them in that order.
- Put the series in an order → the page says how many packs change. Save it → the game shows these series first, in that order, after the sync
  and its next start. All others follow by name. Hearts on them stay, for all players.
- Ask an agent for an order of the series → it shows the new order and how many packs change, and does it after a yes.
- Download a pack of a series that has a place → it is in that series.
- A song or a pack is in an old format that the game does not read → an Editor or an agent converts it, and the game shows it after the sync and "Reload
  Songs/Courses". The old file stays.
- A pack or song that Grooverr changed is marked → restore it, and all is as it was.
- Corrections need the Editor role.

### Sync of the songs

The page speaks of the arrows and the music, so that it is clear to a player who does not know the words below. NULL, ITG, offsets and `Pack.ini` are only in "Details" of a song and
"Advanced" of a pack.

- Grooverr measures each song from its music, in the background → the song says "In sync", or how early or late its arrows are, such as "Arrows 9 ms early". It can also say "Not
  sure", "Not checked yet" or "Cannot check". The page says that this is an estimate.
- Open "Details" of a song → its offset, the measured one, how clear the measurement is, if it is probably ITG, and what its pack says. Type an offset of your own → the page says how
  the arrows move, before it is set.
- A pack says how many of its songs are out of sync. If its songs are right, but the pack does not say NULL, it says that they are late in ITGmania.
- Filter songs by "Out of sync", "In sync" or "Not sure" → only those are in the list.
- Filter songs by the format of their music, or by its bitrate, such as MP3 and below 128 kbit/s → only those are in the list. They are two filters, because each is of use alone. A
  chart does not know its music or its sync, so with such a filter there are no charts.
- Filter songs by the format of their simfile: SSC, SM, DWI or SMA → only those are in the list, so that a person sees how many old ones the library has. The game cannot read a DWI or
  SMA, so those songs are there in each style, and say why they have no steps.
- Open "Details" of a song → the format of its simfile, the format of its music and its average bitrate, such as MP3 and 192 kbit/s, also if the file has the wrong name. So a person sees why the game does not play an MP3 that is named
  `.ogg`. A song without music has neither, one whose length the game cannot read has no bitrate, and a format that Grooverr does not know says so.
- Songs are being measured → the sign in the top bar and the page "Background work" say how many are done.
- "Fix sync" on a pack → the songs that are out of sync, each with a tick. Agree → these songs get the measured offset, or none, and the pack says NULL. The other songs are
  behind one press.
- "Advanced" there → all songs, with the offset they have and the new one. Take the measured ones, take 9 ms off, type an offset, or change only the pack.
- Songs of the pack are not sure, not checked, or off and not chosen → the page names them before the person agrees. It says that they do not change, and that ITGmania will play their
  arrows 9 ms earlier than before, if the pack did not say NULL.
- All songs of a pack are right already → "Fix sync" says so, and only the pack changes.
- "Fix sync" on one song, or an offset of your own → only that song changes. Do it again with another offset → the last one counts.
- The pack of that song does not say NULL → the page first says that the song will be 9 ms late in ITGmania, and offers to fix the whole pack. The person can still change only the
  song. The pack then keeps what it says, because another label would move all its songs.
- Play the preview of a song → the arrows are as early or late as in its file, and after a fix they are in time with the music.
- After a fix → "Restore original" on the song, and in the menu of the pack, at any time. For the pack it asks first, because its name, series, year and banner go
  back too.
- A corrected pack plays in sync with all others. The game shows it after the sync and "Reload Songs/Courses".
- An Admin turns the measuring off in Settings → it stops, and what was measured stays. Turn it on → only what is missing is measured. It is on at first.

### Files that go and come

- Open Settings → the library says how much space its packs take, and how much is free. A press on the first number shows the largest packs.
- The column "Size" says how much space all files of a pack take, also the originals that Grooverr keeps. In the tab "Packs", a press on a heading sorts the packs by it. They then
  have no series between them.
- Delete a song or a pack → its files are gone, after a clear question that says how many of its songs are on a playlist or in a course, and for a pack how much space it frees. It needs the
  Admin role. Scores and hearts stay, and the lists keep their lines, so all is there again if it comes back.
- Make, change or delete a course → the game shows it after the sync and its next start.

### When something fails

- A simfile cannot be read → the song is listed with the reason.
- The game can read no song of a pack → the pack is listed, and each song says why. If the pack itself cannot be read, the health issues name it.
- Something on the server needs a person, such as a disk that is gone or a site that has changed → an Admin sees a sign with a red dot in the top bar of each
  page. A press says what is wrong, what to do, and the way there. It goes when the cause is corrected.
- The disk of the packs has less than 10 GB free, and less than 10% of its size → an Admin sees it in the health issues, with the way to the largest packs. All else goes on. It goes
  when there is room again. Grooverr looks when it reads the library: after a change, and once a day.
- A song cannot be measured, such as one without music → it says why, and the others are measured. It can still get another offset.
- The songs of a pack are fixed, but its `Pack.ini` cannot be written → the page says that the songs are fixed and the pack is not, and offers to try again. Until then, ITGmania plays
  them 9 ms late.
- A song is not measured yet → the page says so, and never shows zero.
- An old song cannot be converted → it stays as it is and says why. The others of its pack are converted.
- What a chart plays like is not known, such as for two pads, for an easy chart or for a keyboard → the page says so, and never shows zero.
  A filter by it does not find the chart.
- An axis of the radar is not known, such as Twist and Tricks for a pad where nobody knows which foot takes an arrow → its line is dashed, its text says
  "not known", and the shape is open there. It never looks like zero.
- The steps of a chart are not counted, or it has none → the page says so in place of the radar, and shows no empty shape.
- The library cannot be written → all else works. A correction says so, and changes nothing.
- A pack of a series cannot be written → the order is not saved, nothing changes, and the page names the pack.
- A player saved another sync in the game, in a song that Grooverr had corrected → Grooverr leaves it alone until a person chooses another one. To restore the original asks first, because the
  sync of the player goes.
- Work in the background fails → the list says why. If a person must correct something, it is also a health issue.
- The server stops in the middle of a correction or a new order → no file is broken. Do the same again, and the rest follows.
- A video cannot be deleted → the others go, and the page still counts it. To try it again says why.
- The database is lost → names, series and sync are as before, because they are in the files.
- The game machine is off → changes wait, and arrive when it is on again.

## Acceptance criteria

1. **AC-1** After corrections of the name, series, year and sync of a pack, and a restore, each of its files is
   byte-identical to before, and no file is left over. _Check: system test, validate._
2. **AC-2** A song gets another offset → every offset in its files moves by the same amount, to 1 ms, also those of single charts, the same call again
   changes nothing, and the chart hashes are the same. _Check: system test, validate._
3. **AC-3** A correction or a restore that is stopped at any point leaves only complete files. The same call again ends as if
   nothing had happened. _Check: system test._
4. **AC-4** The database is deleted and Grooverr starts again → names, series, years and sync are the same, and a restore works.
   _Check: system test._
5. **AC-5** DeadSync and Grooverr list the same songs and chart hashes for the same folder. _Check: system test, validate._
6. **AC-6** A library of 10,000 songs is ready within 60 s of the first start
   (target; bench confirms). _Check: bench._
7. **AC-7** A corrected song gets another offset from the game → a restore fails until it is forced, and another correction writes the offset that the person chose. _Check:
   system test._
8. **AC-8** In a library that cannot be written, a correction fails with the name of the folder, and no file changes. _Check: system test._
9. **AC-9** Three packs that share a song: Grooverr lists the song once. _Check: system test._
10. **AC-10** For a player who has played only the easy chart of a song, a search for charts not played
    finds its other charts. _Check: system test._
11. **AC-11** A pack is copied to a local disk → its songs show within 60 s after the last file. _Check:
    system test._
12. **AC-12** A corrected pack is renamed by hand → it is still marked as corrected, a second correction moves nothing, and a restore works. _Check:
    system test._
13. **AC-13** After a new order of the series, all packs of each series have the same name with its number, each heart on a series is on the
    new name, and the same order again changes no file. This is also so after a
    call that was stopped at any point, and after the game wrote its old list of hearts. _Check: system test._
14. **AC-14** One pack of a series cannot be written → a new order changes no pack and no heart. _Check: system test._
15. **AC-15** A pack is downloaded, and its series has a number → it is in that series, and a restore gives its own `Pack.ini` back. _Check:
    system test._
16. **AC-16** An agent asks what a new order would change → the answer is the same as that of the change itself, no file changes, and all paths are the same after the
    order. _Check: system test._
17. **AC-17** Many packs get a series and sort titles in one call → the preview has the same answer as the change and changes no file, and a restore of
    each pack gives its own files back. _Check: system test._
18. **AC-18** One request of many is wrong, or one pack cannot be written → no file changes, and the error names each wrong request. _Check: system
    test._
19. **AC-19** A pack gets a banner, and then another one → the game shows the last one, and a restore gives its own files back and leaves no
    other file. _Check: system test._
20. **AC-20** A pack that was copied in by hand is linked to a release with more songs → no file changes, it is incomplete, and a download of that release
    brings the rest. _Check: system test and page flow._
21. **AC-21** The archive of a release lacks a song of the pack that is there → the download adds nothing, and says which song. _Check: system test._
22. **AC-22** A chart for one pad that plays like 7 or more → the page shows it beside the level, with one decimal, rounded down. _Check: system
    test, page flow._
23. **AC-23** A chart for two pads, one that plays like less than 7, and one where 10% of the steps or more are hands → each has no rating, and the
    page says that it is not known. _Check: system test, page flow._
24. **AC-24** Charts sorted by what they play like are in that order. A filter from 11 to 12 finds all charts and songs from 11.0 to 12.9, and no other. _Check:
    system test, page flow._
25. **AC-25** For charts up to level 20, in packs with ITG levels that the rating was not made from, the rating is the level of the step artist for at least 60% of the
    charts, and at most one level away for at least 98%. _Check: bench._
26. **AC-26** Grooverr is updated from a version without ratings → all songs get them without help, and hearts and playlists stay. _Check: system
    test._
27. **AC-27** A converted song has the same steps at the same time as its old file, in the game. _Check: system test._
28. **AC-28** A pack is converted, and then restored → each of its files is byte-identical to before, and no file is left over, also if the database was deleted
    in between. To convert it twice changes nothing. _Check: system test._
29. **AC-29** One song of a pack cannot be converted → it says why, no file of it changes, and the others are converted. _Check: system test._
30. **AC-30** An opened chart with counted steps → the radar has the six axes in their order, and the value of each as text that a screen reader reads.
    _Check: page flow._
31. **AC-31** A value of zero is on the inner ring without a dot, half of the edge is halfway between the ring and the edge, and a value above the edge is on the
    edge with its real value as text. _Check: page flow._
32. **AC-32** A chart without counts of the feet → Twist and Tricks say "not known", and the shape is open there. A chart without counted steps → a text and no
    shape. _Check: page flow._
33. **AC-33** The radar can be read in light and dark, and on a screen 360 px wide. _Check: manual._
34. **AC-34** Each axis has a popup with its explanation and its counts. It opens with the mouse, by touch and with the keyboard, and Escape closes it. _Check: page
    flow._
35. **AC-35** Measures of 8 steps are stream at 240 BPM, and not at 239 BPM. In a song that changes its tempo, only the fast measures are. _Check: system test._
36. **AC-36** A person hides, shows and moves a column, with the mouse and with the keyboard only → the table shows it so, also after a reload, and "Set back"
    undoes all of it. _Check: page flow._
37. **AC-37** On a screen 360 px wide, no table scrolls sideways, and the first columns without room are in the line below the name. _Check: page flow._
38. **AC-38** Two players played a chart that is in two packs, one of them without passing → its number of plays is 2 in both packs. A song and a pack add up their
    different charts, and a play of a course adds nothing. _Check: system test._
39. **AC-39** A chart with four even steps in two seconds after a long intro has an average of 2 notes per second. A break in the middle
    lowers it, and a chart with one step has no average. A song shows the range of its charts. _Check: system test, page flow._
40. **AC-40** A site that has changed → the top bar shows it to an Admin on each page, and to nobody else. A download that failed does not count there.
    _Check: page flow._
41. **AC-41** A new song is copied into the library → one job says that one song is new. A refresh that changes nothing and that nobody asked for leaves no job.
    _Check: system test._
42. **AC-42** The server stops during a refresh → after the next start, no job of before runs, and the new one brings the rest. _Check: system test._
43. **AC-43** A site that fails ten times for the same reason is one job. _Check: system test._
44. **AC-44** While the library is read, the sign is in the top bar, and it is gone when the library is read. _Check: page flow._
45. **AC-45** For the same song, Grooverr and DeadSync measure the same value, to 0.1 ms. _Check: system test._
46. **AC-46** Two files of a song whose offsets are 9 ms apart measure 9 ms apart, to 0.5 ms. _Check: system test._
47. **AC-47** A song gets the suggested offset → it has exactly that offset, and a restore gives the original, also if the database was deleted in between. _Check: system
    test._
48. **AC-48** A song gets one offset and then another → its file is the same as with only the second one. _Check: system test._
49. **AC-49** Three songs of a pack get offsets on the page → each has its own, and `Pack.ini` says `NULL`. If one of the songs cannot be written, no file changes. _Check: system test, page
    flow._
50. **AC-50** All songs are measured → no file of the library has changed. _Check: system test._
51. **AC-51** One new song comes into a measured library → only that song is measured, and a job says so. _Check: system test._
52. **AC-52** The server stops while it measures → after the next start, no song that was done is measured again. _Check: system test._
53. **AC-53** An Admin turns the measuring off → it stops after the song it is at, and no new song is measured until it is on again, also after a
    restart. _Check: system test, page flow._
54. **AC-54** A song without music says why it has no measurement, and the job does not fail. _Check: system test._

55. **AC-55** One song gets an offset on the page, in a pack that does not say NULL → the page warns before the change, and the pack keeps what it says. In a pack that says NULL, there
    is no warning. _Check: page flow._
56. **AC-56** A pack is corrected with one song that is not certain and one that is not measured → the page names both before the change, and both keep their offset. _Check: page
    flow._
57. **AC-57** A song and a pack are out of sync → the page says it without the words NULL, ITG, offset or `Pack.ini`, until "Details" or "Advanced" is open. _Check: page flow._
58. **AC-58** Songs with music in each format, one with the wrong name, one with a format that nobody knows and one without music → each says the right one, and a filter finds the
    songs with MP3. The page shows it in "Details". _Check: system test, page flow._
59. **AC-59** An MP3 with 128 kbit/s and an image of 1 MB in its tags → the song says 128 kbit/s. A list can be filtered and sorted by it. The page shows it in "Details". _Check: system
    test, page flow._
60. **AC-60** Songs as MP3 and as WAV → the filters "Music" and "Bitrate" each find the right ones, and the columns "Music" and "Bitrate" show them when a person turns them on.
    _Check: page flow._
61. **AC-61** Songs with an `.ssc` and an `.sm`, only an `.sm`, only a `.dwi` and only an `.sma` → each says the file that is read, also if it is broken, and a filter finds each. A
    `.dwi` that was converted says SM. The page has the filter, a column and a line in "Details". _Check: system test, page flow._
62. **AC-62** An Admin deletes a pack on the page → it asks first and says what is on a list, then the pack is gone. If the files cannot be deleted, the question stays and says why. _Check: page flow._
63. **AC-63** An Admin deletes one song on the page → the others of its pack stay. _Check: page flow._
64. **AC-64** An Editor opens a pack → there is no way to delete it. A Member cannot change it either. _Check: page flow._
65. **AC-65** An Editor gives a pack another name, series and year on the page → it shows them and says "Corrected". If it cannot be written, the page says why. Empty fields
    take them away. _Check: page flow._
66. **AC-66** A pack was corrected on the page, and is restored there → it has its first name, series and year again. _Check: page flow._
67. **AC-67** A pack says how much space all its files take, also those that the game does not use and its originals. The library has the sum, and a list can be filtered and sorted
    by it. _Check: system test, page flow._
68. **AC-68** A press on the size of the library shows the largest pack first, and the question before a delete says how much it frees. _Check: page flow._
69. **AC-69** A disk of 8 GB gives a health issue below 0.8 GB free, and one of 22 TB below 10 GB. The issue leads to the largest packs. _Check: unit test, page flow._
70. **AC-70** A song is in two packs, and one has a level more → each shows the other with its levels, and a press opens it at the same chart. A song without copies shows nothing for
    this. _Check: unit test, page flow._
71. **AC-71** A person selects songs of a search, all songs of a pack, or charts, and puts them on a playlist → it has their songs, each once. _Check: page flow._
72. **AC-72** A search finds more songs than are loaded → the box in the heading selects all of them, and another search starts an empty selection. _Check: page flow._
73. **AC-73** `hardcore`, `hard-core` and `hard core` find the same packs, songs and charts. A song with that name comes first, and one that has it only in the artist or the pack comes last. _Check: unit test, system test, page flow._
74. **AC-74** One call finds what has one of several words. _Check: system test._
75. **AC-75** New downloads keep no videos → a pack comes with all its other files, the same as published, and the videos of packs that are there stay. _Check: system test._
76. **AC-76** An Admin deletes the videos on the page → it first says how many and how much, then these are gone, and the library says 0. An Editor sees no button. _Check: system test, page flow._
77. **AC-77** A video that is the banner, one in a song without a still picture, and one in a song with a script → each stays. _Check: system test._
78. **AC-78** The videos are deleted → DeadSync reads the same songs and charts, each with its still picture. _Check: system test._

## Boundaries

### Covered by other PRDs

- Find and download new packs → the [discovery](discovery.md) PRD.
- Playlists and favorites → the [players](players.md) PRD.

### Not planned

- Rate how hard a chart is to read, or to score well on. The rating is only about movement.
- Two charts in one radar, a radar for a whole pack, and one for what a player is good at. They can follow.
- Hide songs in the game. A player chooses with playlists.
- Edit steps or make simfiles, but for a copy of an old one in a format that the game reads.
- Merge songs from several packs into a new pack
  ([ADR-0003](../adr/0003-upstream-formats-first.md)).
