---
date: 2027-01-02
sources:
  - https://github.com/pnn64/deadsync
  - https://github.com/itgmania/itgmania
---

# Videos behind songs

DeadSync at `c0bff877`, and the `release` branch of ITGmania. The numbers are from a test library of 17,000 songs.

## What a game does with them

- A simfile names a video in `#BGCHANGES`, with the beat where it starts. If it names none and the folder has exactly one video, both games play that one from the
  start.
- DeadSync has an option for it, `VideoBackgrounds`. It is on by default. A new profile also covers the background by 95%.

## What a game does without the file

- **DeadSync** shows the still picture of the song. It looks for the file when it reads the song, and again when it plays it (`gameplay_background_path_for_changes`).
- **ITGmania** takes a random background of its own if it has one, and else the still picture (`BackgroundImpl::LoadFromSong`). This was only read in its code, not tried.
- Without a still picture, the background of DeadSync is black.

## Measured

The code of DeadSync read each of the 1,373 songs with an `.ssc` or `.sm` and a video in their folder, with the video and without it.

- All songs could be read, and all charts were the same.

| Without the videos that are no banner and no background         | Songs | Size    |
| --------------------------------------------------------------- | ----- | ------- |
| The still picture shows all the time                            | 1,243 | 41.2 GB |
| The background is black                                         | 61    | 2.4 GB  |
| The song has a script, which can need the video                 | 38    | 0.9 GB  |
| Nothing goes: each video is the banner or the background itself | 32    | 0       |

- The 1,243 songs are 7% of the library, and their videos are 26% of its size.
