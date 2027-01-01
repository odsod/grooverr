---
date: 2027-01-01
sources:
  - https://boogiestats.andr.host
  - https://github.com/florczakraf/boogie-stats
---

# BoogieStats

Method: the source at `82a50e7` of 2026-12-02, and a few requests to the site.

## Result

- **It has what Grooverr would need of a player, but no way for programs to read it.** Ask its author before we build a reader.

## What it is

- A site between the game and [GrooveStats](groovestats.md). The game sends a score to it, it passes the score on, and saves a copy. A player can turn off that it passes scores on.
- **It has a database of its own,** and does not read old scores from GrooveStats. So it has only the plays that went through it.
- It takes scores of all charts, also those that GrooveStats does not rank.

## What it knows

- A chart by its hash of 16 digits, version 3 of GrooveStats, which is [ours](chart-hash.md).
- A player by a number, with a name and a short name.
- A play with its chart, player, date, ITG and EX score, music rate, all judgments, holds, rolls and mines, and if it was played with CMod.

## Access

- The web pages show players and their plays to everybody in a browser.
- **`robots.txt` forbids all programs to read any page.** Requests for the page of a player got status 403, from a check for browsers.
- The only call for programs, beside those of the game, says if a player is live on Twitch.
