---
date: 2027-01-02
sources:
  - https://codeberg.org/jbruchon/jdupes
  - https://github.com/pauldreik/rdfind
---

# Equal files in a library

How much space would a library save if Grooverr stored equal files once, with hardlinks? The numbers are from a test library of 17,700 songs and 158 GB.
Music is 60% of it, videos 30% and pictures 9%.

## Files with the same content

Each file was compared with all others of the same size, by its complete content.

| Kind     | Extra files | Saves  | Of the library |
| -------- | ----------- | ------ | -------------- |
| Music    | 1,123       | 8.6 GB | 5.4%           |
| Pictures | 6,886       | 1.4 GB | 0.9%           |
| Videos   | 69          | 1.1 GB | 0.7%           |

- The equal music is mostly in packs of the same event in two years, and in collections of older songs.

## Songs with the same steps and another music file

The idea: use the best file in all packs. 240 groups of songs share a chart, but not the music file. One file for each group saves 1.3 GB more, 0.8% of the library.

**The same steps do not mean that the files can be exchanged.** Steps are on the beats of the song. Where the song starts in the file is in the `#OFFSET` of each
simfile, and belongs to its own music file.

- 200 of 253 pairs were compared by their sound. 156 are clearly the same recording.
- In 140 of those, the music starts at the same moment, to 2 ms. In 11, it is more than 10 ms apart, which a player notices.
- The name of the file in `#MUSIC` can also be another one, such as `.mp3` and not `.ogg`. So the simfile would have to change.

## Why Grooverr does not do it

- **It saves little.** To leave out the videos behind songs saves five times as much ([research](song-videos.md#measured)).
- **The saving can be lost:** a sync tool can send each link as a full file, so the machine of the game may save nothing.
- **It brings a new risk.** A tool that writes into a music file in place, such as a tag editor, changes it in all packs that share it.
- **Other tools do it already.** `rdfind -makehardlinks true` and `jdupes --link-hard` make hardlinks. On a disk that can share equal blocks, such as Btrfs, `jdupes --dedupe` does it without links, so
  a later change of one file leaves the others alone.
