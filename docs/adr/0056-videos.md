---
status: accepted
date: 2027-01-02
---

# ADR-0056: A library without the videos behind its songs

## Context

- Few songs have a video, but these videos can be a quarter of a library ([research](../research/song-videos.md#measured)).
- Many players turn videos off in the game, or cover them, to see the arrows. They could have many more songs on the same disk.
- Without the file, the game shows the still picture of the song ([research](../research/song-videos.md#what-a-game-does-without-the-file)).
- Sites offer a pack as one archive. So the videos always come along with a download.

## Decision

**An Admin chooses if new downloads keep their videos. Apart from that, one call deletes those that are on the disk.**

- **This is about files, and not about what a game shows.** All texts say "keep" and "delete", and never that videos are disabled, off or hidden. They name the option of the game
  for who only wants to see no videos.
- **The choice never deletes anything that is there,** and the call never changes the choice.

### Which videos

One function of `grooverr-deadsync` says it for the folder of a song, for a download and for the library. A video goes only if:

- it is directly in the folder of a song,
- it is not the banner or the background of the song,
- the song has a still picture as its background, so that the game does not get black,
- and the song has no script, which could need the video.

All other videos stay, and so do those in a song folder that Grooverr cannot write ([ADR-0057](0057-games-and-song-folders.md)).

### In the API

| What                            | Is                                                                                                                        |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| `Library.videos_kept`           | If new downloads keep their videos. On by default. Changed with UpdateLibrary                                             |
| `Library.deletable_video_count` | How many videos PurgeLibraryVideos would delete                                                                           |
| `Library.deletable_video_bytes` | How much space that frees                                                                                                 |
| PurgeLibraryVideos              | Deletes them. Only for an Admin. A call that was stopped is called again, and does the rest. It is an activity of its own |

- **A download unpacks the archive, and then deletes the videos,** before the pack goes to its place. So it saves space on the disk, and no time.
- **A refresh writes the names and sizes of these videos for each song** into the index. So the numbers need no work, and the call deletes exactly what was counted. It
  leaves out a song whose simfile has changed since.
- **A video that cannot be deleted stays in the count,** and the others go. Only if none could be deleted does the call fail, with the reason.
- **No simfile changes.** If the video comes back, the game plays it again.
- **There is no original of a deleted video,** because keeping it would save nothing. This is an exception to [ADR-0004](0004-original-files.md), and a person must ask for it.
- **The pack stays complete,** because that is about its songs. To get the videos back, delete the pack and download it again, if a site still has it.

## Alternatives considered

### One switch that also deletes

- Simpler to explain, but a switch looks as if it can be turned back. This one could not.

### A choice for each pack or each download

- More exact, and one more question at each download. Who wants the videos of one pack can turn the choice on for it.

### Delete all videos

- It frees a little more. But some songs then have a black background, no banner or a broken script.

### Smaller videos

- They would stay, and need less space. But it needs a video encoder and hours of work for each library.

## Consequences

- A pack without its videos is not the same as the published one. A torrent client that shares the same files finds that they are gone.
- Videos that a person copies in by hand stay, until somebody deletes them with the call.
- A sync tool deletes the videos on the game machine too, because it copies what is in the library.
