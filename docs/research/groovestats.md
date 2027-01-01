---
date: 2026-12-31
sources:
  - https://groovestats.com/ (as a member, 9 pages, 2026-12-31)
  - https://groovestats.com/robots.txt
---

# GrooveStats

## Result

- **Grooverr does not use GrooveStats as a source.** Its one useful number is the count of score entries of a song. It has few new packs, no number for a week, and needs a login.

## What it is

- A site for scores of In the Groove and Pump It Up. A person must log in for nearly all of it.
- The pages are HTML made by a server, without data for programs in them. A login is a form with a name and a password, and then cookies.
- **`robots.txt` asks for 999 seconds between requests,** and closes the site to the large search engines.

## What it counts

All are pages of `index.php?page=`.

| Page                                    | Has                                                                                          |
| --------------------------------------- | -------------------------------------------------------------------------------------------- |
| `songscores&gameid=<pack>`              | One pack: title, artist, **number of score entries**, highest and average score of each song |
| `songscores&chartid=<id>&gameid=<pack>` | One chart: one line for each player, with name, score and date                               |
| `songsearch`                            | 8,446 songs with their pack, 25 on a page                                                    |
| `customsongs`                           | About 430 uploaded songs with date, downloads and rating, and a top list by score entries    |
| `recentscores`                          | The last 50 scores with song, player, pack and day                                           |
| `topten`                                | Records of players, such as the most taps. Nothing about songs or packs                      |

- **The page of a pack is the only useful one.** An entry is the best score of one player, so it counts players since the song was added, and not plays. It has one difficulty at a
  time (`modeid`) and singles or doubles (`typeid`), so all singles of a pack can need four requests. It can be sorted, also by entries.
- No page has the plays of a pack, a number for a week, or a count of step artists.

## Why it says little about what is popular now

- **It has 315 packs and series in the list to choose from,** and their IDs go up with time. The newest is "Valex Sims 2022".
- 249 of the 315 have the same name as a pack of our catalogue, which has more than 10,000. **Of the 50 packs that people play most on ArrowCloud now, one is there.**
- The 430 uploaded songs are from 2006 to 2010. Their files are the only ones that the site has.

## What it would cost

- One reading of the 315 packs, only for Expert, takes 3.6 days at the speed that `robots.txt` asks for.
- Each Admin needs an account, and Grooverr must keep its password or cookie.

## Not checked

- If the page of a pack stops at 50 songs. The one that we read had exactly 50, and no link to more.
- The API that games use to send and read scores. It takes the key of a player, which Grooverr does not read ([ADR-0005](../adr/0005-player-data.md)).
- The sites of its events, such as ITL Online and Stamina RPG.
- If a person agrees to rules at sign-up that forbid programs.

## What games can ask (2027-01-01)

Method: read in the source of [BoogieStats](boogiestats.md), which passes the calls on, and of DeadSync 0.6.1743. We did not call the API.

- There are four calls: `newSession`, `playerScores`, `playerLeaderboards` and `scoreSubmit`.
- **All that is about scores is for one chart, and needs the key of a player.** That key can also send scores.
- **None of them finds a player, or lists the plays of one.** There can be others that these two programs do not use.
