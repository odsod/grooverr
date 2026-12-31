---
date: 2026-12-28
sources:
  - https://arrowcloud.dance
  - https://api.arrowcloud.dance
---

# ArrowCloud

- Site: https://arrowcloud.dance (checked 2026-12-28)
- An online score service that DeadSync supports.

## Pack API

- `api.arrowcloud.dance/packs/<id>` and `/packs/<id>/simfiles` gave 404 for the
  one ID tried. If the site has other paths for packs is not known.

## Data model and API (2026-12-30)

Method: we read the addresses out of the code of the web page, and asked each one once or a few times, without a login. For players we looked only at the
names of the fields. There is no documentation that we know of, so all of this can change.

### The things in it

```mermaid
erDiagram
  PACK ||--o{ SIMFILE : has
  SIMFILE ||--o{ CHART : has
  CHART ||--o{ PLAY : "is played in"
  USER ||--o{ PLAY : makes
  USER ||--o{ SESSION : has
  PLAY ||--|{ SCORE : "has one per score system"
```

| Thing   | ID              | Has                                                                                                                    |
| ------- | --------------- | ---------------------------------------------------------------------------------------------------------------------- |
| Pack    | Number          | Name, banner, number of simfiles, popularity, trend, number of charts at each level, date added                        |
| Simfile | UUID            | Title, subtitle, artist, genre, banner, background, jacket, its pack, its charts                                       |
| Chart   | Hash, 16 digits | Type of steps, difficulty, level, step artist, length. Some charts are in no simfile, and have only a title and artist |
| Play    | Number          | Chart, user, date, and for each score system the score, grade, judgments and music rate                                |
| Session | Has an ID       | User, start, end, number of plays, steps hit                                                                           |
| User    | Has an ID       | Alias, country, picture, date of the last play, trophies                                                               |

- **The hash of a chart is [ours](chart-hash.md).** For three songs of one pack, the hashes from the files on StepManiaOnline were the same as here.
- The score systems are ITG, EX and HardEX.
- There were 356 packs, 83,162 charts and 1,048 users.

### Addresses

The base is `https://api.arrowcloud.dance`. All of these answered without a login.

| Path                              | Gives                                                                        |
| --------------------------------- | ---------------------------------------------------------------------------- |
| `/packs`                          | Packs. Order: `name`, `createdAt`, `updatedAt`, `simfileCount`, `popularity` |
| `/pack/<id>`                      | One pack, with the charts at each level and its last 5 plays                 |
| `/pack/<id>/recent-plays`         | All plays of the pack, the newest first                                      |
| `/simfiles?packId=<id>`           | Simfiles with their charts. Order: `title`, `artist`, dates, `chartCount`    |
| `/charts`                         | Charts. Order: `songName`, `artist`, dates, `rating`, `length`, `meter`      |
| `/chart/<hash>`                   | One chart, with its last 5 plays                                             |
| `/chart/<hash>/recent-plays`      | All plays of the chart, the newest first                                     |
| `/chart/<hash>/leaderboards`      | The best score of each player, 25 to a page, and how many there are          |
| `/scores/recent`                  | The last plays on the whole site                                             |
| `/sessions/recent`                | The last sessions on the whole site                                          |
| `/users`                          | Players, with a short profile                                                |
| `/user/<id>`                      | One player, with recent plays. One answer had 0.8 MB                         |
| `/user/<id>/sessions`             | Their sessions                                                               |
| `/user/<id>/pack-standings`       | Their rank in each pack                                                      |
| `/user/<id>/chart/<hash>/history` | Their plays of one chart                                                     |
| `/blueshift`                      | An event that ranks players, with its charts                                 |

- **Lists have pages:** `page` and `limit`. The most for plays was 100, and 50 for `/scores/recent`. `meta` has the `total`.
- `/scores/recent` and `/sessions/recent` say that they have 10 pages, whatever the limit is. So their `total` is not the real one.
- The page also has lists for rivals, sessions of a login and keys. We did not ask those.
- The API host has no `robots.txt`.

### Popularity

- **Only packs have it.** Simfiles and charts have no popularity, no number of plays, and no order by one.
- `popularity` is a number such as 6,498. The first pack had it 25 days after it was added, so it is not a count since the start. The formula is not known.
- `popularityTrend` has the plays and the players of each of the last 12 weeks, the oldest first. A week ends when the numbers were made, and not on a
  fixed day. The line on the web page looks like the players.
- Both were made at 06:00 UTC on the day we looked.

### Plays of a chart in the last days

- **No address counts them, but the lists of plays have a date and a chart.** So a client can count.
- `total` with `limit=1` gives all plays of a chart or a pack in about 6 kB. The `total` of a leaderboard is the number of players.
- 100 plays are about 0.6 MB and took one second. The first pack had 905 plays in the last week by its trend, so 10 requests at most.
- **The list has fewer plays than the trend says.** For the same 7 days it had between 700 and 800, and the trend 905. We do not know why.
- With `limit=1`, `page` is the number of a play. So a few requests find how many plays there were since a date.
- The whole site has about 2,000 plays a day, by the dates in `/scores/recent`. That is about 11 MB in that list.
- **Each play names its player and has their score.** Who only counts must drop them.

### Events

- **No address lists events.** Those of the site are written into its pages.
- **Blue Shift** has `/blueshift`, with its charts and its results. The page says in a sentence that it ran from December 2025 to February 2026.
- **In The Golf** has a site and an API of its own: `golf.arrowcloud.dance/api/courses`, without a login. For each of 7 courses it has the name, a description, a link to
  the zip, and the hash and the par of each chart. It has no dates. Its page says that it starts in December with 3 or 4 packs, and that more follow.
- StepManiaOnline had 12 packs whose names begin with `In The Golf`. The 5 that are not in the API have 9 songs each.

## Not checked

- How often one can ask before the site refuses.
- If a player can hide their plays, and what the lists show then.
- What the site thinks of clients that read these lists.
- How `/users` finds a player by name.

## What `/simfiles` says of a chart (2026-12-30)

- Each chart has `hash`, `stepsType` (`dance-single`), `difficulty` (`hard`, `challenge`) and `meter`. Each simfile has `title`, `subtitle`, `artist` and addresses of
  banners. Read with one song of pack 100.
- So one answer has the levels of all songs of a pack, with the hashes.

## What its source says (2026-12-31)

[Arrow-Cloud/arrow-cloud](https://github.com/Arrow-Cloud/arrow-cloud) has the source, with the license AGPL-3.0. We read it at `662d497` of 2026-10-16. The service is newer: its
`popularityTrend` is not in there.

- **No address orders songs or charts by plays.**
- **The popularity of a pack is a sum over its plays of the last 90 days.** A play of today counts 1, and that falls evenly to 0 after 90 days. It is made every 6 hours.
- It counts all plays. The lists of plays have only those with a score for ITG, EX or HardEX, and seem to leave out failed ones: of 600 plays, none had a grade below C, and the lowest score was 65 %.
  So the plays of songs are lower than those of their pack, and hard packs lack the most: 4 % of an easy one, and half of a hard one. The list of a single chart gives the same number as that of its pack.
- **`/scores/recent` has the plays of all packs.** It gives 50 to a page and 10 pages, on purpose. On one morning, 500 plays went back 8 hours.
- A list of plays cannot leave out fields, and the API does not compress. A play has about 6 kB, and most of that is about the chart.
- New features are first talked about on their Discord.
