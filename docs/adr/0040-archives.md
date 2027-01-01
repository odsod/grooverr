---
status: accepted
date: 2026-12-30
---

# ADR-0040: Archives

## Context

- Packs and songs come as archives: from sites, from links, and as uploads. People made them by hand over 20 years, in several [layouts](../research/archives.md).
- A game that unpacks a wrong layout shows nothing, and does not say why. Grooverr must say it, or do it right.
- An archive is untrusted ([ADR-0009](0009-sites.md)).

## Decision

**Grooverr takes an archive if it is clear which pack and which songs are in it. What is not a part of them is left out. If it is not clear, it is refused with a reason.**

### Formats

- **Zip only,** with "stored" and "deflate". An `.smzip` is a zip.
- The content says what a file is, and not the end of its name.
- `.rar`, `.7z` and a zip with a password are refused. A person can unpack it, and upload a zip.

### One rule for the layout

1. Take off an outer `Songs/`.
2. **The songs are the folders with a simfile that are nearest to the top,** all as `Song/` or all as `Pack/Song/`.
3. All in the folder of the pack, or of a song that has no pack folder, comes along as it is. **A simfile in a deeper folder is only a file,** as in the games.
4. All beside it is left out, such as a readme, `smzip.ctl` or a theme. Only if the archive of a release has no pack folder, loose files beside the songs come along, because they are those of
   the pack, such as its banner.

- The rule is the same for sites, links and uploads. No site has a rule of its own.
- **A release gives the name of the pack folder:** its own name for a pack, and the name of its pack for a song. So the library has the pack under the name that it has in the
  catalogue, also if the archive says `[22] DDR A`.
- **If the library has the pack already, its folder stays,** also under another name.
- A link or an upload has no release. Then `Pack/Song/` gives the name, and with `Song/` its song goes into `Singles`.

### What is refused

- An archive without a simfile, with only `.dwi` files of which none can be converted ([ADR-0044](0044-convert-dwi.md)), or with songs still deeper than `Pack/Song/`.
- **Two packs in one archive,** also if one of them is deeper. One download is one pack. So a simfile beside the pack is never left out without a word.
- Several songs without a pack folder in a link or an upload, because nothing names the pack.
- **What is not safe:** a path that leads outside, a link, a special file, two entries with one path, or more files or bytes than the limits. Then nothing is written.

## Alternatives considered

### A rule for each site

- Each could be exact. But the same pack is on several sites, and people upload files from any of them.

### Unpack all, and let the scan find the songs

- This is what the games do. Then a pack in a wrong place is only missing, and files that are no songs stay in the library.

### Deeper simfiles as songs

- An archive has old copies there more often than songs. They would be duplicates in the library.

### Unpack `.rar` too

- Few packs have it, and it needs a library with another licence, or a program beside Grooverr.

### Two packs as two downloads

- One of our sites has such an archive. A person can upload each pack.

## Consequences

- A few packs have songs that nobody sees, in folders such as `Extras/`. They are in the library as files.
- A new layout changes one rule, and the research has the example.
