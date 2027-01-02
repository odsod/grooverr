---
status: accepted
date: 2026-12-29
---

# ADR-0004: Files can be corrected, and originals are kept

## Context

- Songs are published as packs. A pack must stay whole, so that we can check it against its source.
- Packs have mistakes that a player notices: no series, a wrong name, or a sync that is 9 ms off
  ([ADR-0051](0051-measured-sync.md)).
- DeadSync reads `Pack.ini` and simfiles, and nothing else that could hold a correction.
- Packs disappear from the internet. What a player has must stay safe.
- The first design never changed a pack. It made a second folder for the game, a **projection**, with hardlinks and corrected
  copies. It worked, but nobody could explain it in one sentence.

## Decision

**The game reads the same files as Grooverr. When a user corrects something, Grooverr changes the file and keeps the original.**

```
packs/<Pack>/Pack.ini                        what the game reads
packs/<Pack>/<Song>/song.ssc
packs/<Pack>/._grooverr/Pack.ini             as it was before Grooverr changed it
packs/<Pack>/._grooverr/<Song>/song.ssc
```

- **The files are the truth.** What is corrected is the difference between a file and its original. The database only has an
  index of that. If it is wrong or lost, it is made again from the files ([ADR-0021](0021-database-model.md)).
- **The originals are in the pack.** So they follow when a person renames, moves, copies or deletes it. DeadSync skips names that
  start with `._`.
- **Only small text files change:** `Pack.ini` and simfiles. Never music, images or steps. An `.sm` of a `.dwi` is a new file. A new banner is a file of its own beside the
  images of the pack.
- **Videos behind songs can be deleted, without an original:** see [ADR-0056](0056-videos.md).
- **Only because a user asked,** with a call that says so. No refresh and no download changes a file that is there. A new pack from a
  download gets the number of its series ([ADR-0034](0034-order-of-the-series.md)).

### Corrections

| Correction                       | File                                                                                  | Call                         |
| -------------------------------- | ------------------------------------------------------------------------------------- | ---------------------------- |
| Name, series, sort title or year | `Pack.ini`                                                                            | UpdatePack, BatchUpdatePacks |
| Banner                           | A new image, and `Pack.ini`                                                           | UploadPackBanner             |
| Order of the series              | `Pack.ini` of each pack                                                               | OrderSeries                  |
| An old `.dwi`                    | A new `.sm` ([ADR-0044](0044-convert-dwi.md))                                         | ConvertPack, ConvertSong     |
| Sync of a song                   | All simfiles of the song ([ADR-0051](0051-measured-sync.md#how-an-offset-is-written)) | UpdateSong, BatchUpdateSongs |
| Sync that a pack states          | `Pack.ini`                                                                            | UpdatePack, BatchUpdatePacks |
| Back to the original             | All of these                                                                          | RestorePack, RestoreSong     |

### Rules

1. **Keep first, then change.** The original is written, complete, before the file is replaced. It is never written again.
2. **A simfile is always corrected from its original,** or from what we make of the `.dwi` ([ADR-0044](0044-convert-dwi.md)). So two corrections give the same file as only the
   second one ([ADR-0051](0051-measured-sync.md#how-an-offset-is-written)). Only if a person changed more than the offset since, it starts from their file.
3. **`Pack.ini` can be edited again and again.** Each edit changes only its own lines, and the first original stays.
4. **A pack without a `Pack.ini`** gets one. Its original is an empty file, and to restore it deletes ours.
5. **A banner is a new file,** `grooverr-banner-<hash>.png` or `.jpg`, and `Banner=` in `Pack.ini` names it. Its original is an empty file
   too, so to restore the pack deletes it. Another banner takes the place of ours, and never of an image of the pack.
6. **Work of a person is not lost.** The game can save another offset in a corrected simfile. Then to restore fails with `FILE_CHANGED`, until the user says `force`. Another offset that a
   person chooses is written, because they saw the present one.
7. **Whole files only.** A file is written beside the old one and renamed over it. So a hardlink to it in another folder, such as that of a
   torrent client, keeps the old content.
8. **To correct a pack: the songs first, then `Pack.ini`. To restore: `Pack.ini` first.** So each state in between is true. A call that
   was stopped is called again, and does the rest.
9. **All is checked before the first write:** the folder can be written, and each simfile can be read.

### What goes with what

- **A pack that is deleted is gone,** with its originals. That needs the Admin role and a clear question.
- **A download adds only the songs that a pack does not have.** All that is there stays, with its corrections. To get a fresh copy, delete
  the pack first. A pack that is another copy adds nothing: see [ADR-0037](0037-one-catalogue.md#the-release-of-a-pack).
- A pack that we have only in part is marked as incomplete in the database.
- The same song in two packs stays twice: they were published two times. They share hearts and scores
  ([ADR-0020](0020-duplicates.md)). Each has its own files, so each is corrected by itself.

### Choosing songs

- **The game shows all packs of the library.** DeadSync cannot hide songs ([research](../research/deadsync-songs.md#hiding-songs)). A player
  chooses with playlists, hearts and the series in its list ([ADR-0005](0005-player-data.md)).

## Alternatives considered

### Projections: a second folder with hardlinks, chosen by a filter

- Originals never change, and a filter can hide songs. We built it and took it out again.
- It costs a concept that each user must learn, a change in the settings of the game, one filesystem and one mount for all, a worker,
  a state, and rules so that a mistake in a playlist does not empty the game.
- The need was smaller than we thought. Players choose from playlists, and a correct series is worth more than hidden songs.

### Corrections only in the database

- No file changes. But the game does not see them, and a lost database loses them.

### All originals in one place, beside the packs

- One hidden folder and not one in each corrected pack. But if a person renames a pack, its originals stay under the old name. Then the songs look
  as if they were never corrected, and the next correction takes 9 ms off again.

### A copy beside each file, such as `song.ssc.old`

- DeadSync does so when it changes the sync. But the folder of a song fills up, and a tool that reads all files finds two songs.

### Git, or snapshots of the disk

- They keep more than one version. But a user must have them, and they do not say what Grooverr changed.

## Consequences

- Grooverr must be able to write in a folder to correct it. All else works without that ([ADR-0024](0024-inside-or-outside-the-game.md)).
- A corrected pack is not the same as the published one, byte for byte, until it is restored. A torrent client that shares the same files
  in the same place finds that they are different.
- A tool that copies packs also copies the hidden folder. It is small.
- A person can restore a pack by hand, without Grooverr: copy the files back.
- A person who deletes `._grooverr` keeps the corrected files, and Grooverr then sees them as the originals.
