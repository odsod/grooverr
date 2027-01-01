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

## Players and their plays (2027-01-01)

Method: a few requests without a login, for two players with many plays, and the source at `662d497`. We kept no names.

### Find a player

- **`/users?search=<text>` finds all whose alias has the text,** with small or capital letters, 25 to a page and at most 100. Each has `id`, `alias`, `country`, `profileImageUrl`,
  `createdAt`, `lastPlayedAt`, and `card` with the number of plays. Without `search` it lists all: 1,056 players.
- `country` is the name of the country in the list, and `{id, name, code}` with an ISO 3166 code such as `SE` in `/user/<id>`.
- **The ID of a player is a UUID,** and the source calls it `userId`. The name is the `alias`. It is unique, and a player can change it.

### The plays of a player

- **`/user/<id>?page=<n>&limit=<n>` lists all plays, the newest first.** `limit` is at most 100. `recentPlaysMeta` has `total` and `totalPages`. Other parameters in the source: `search`, `leaderboard`,
  `minMeter`, `maxMeter`, `includeUnknown`, `orderBy` and `orderDirection`.
- **The total is right:** it was the same as the plays of each year in `stats`, added up, for both: 1,301 and 8,420.
- 100 plays were 0.7 to 1 MB and took 1 to 1.3 s. About 0.5 MB of that is the profile, and comes with each page.
- A play has `playId`, the chart with its hash, `createdAt` and `leaderboards`. Each of those has the score, the grade, `musicRate`, all judgments, and holds, rolls and mines. Fantastic has two
  windows, such as 15 ms and 23 ms.
- **A play can have no scores at all.** Of the newest 200 plays of one player, 81 had only the chart and the time. Of the newest 300 of the other, none. By the source, a play that failed, was slower than
  normal, or was played by the game itself gets no score. We did not check which of these it was.
- Of the 300 plays, 59 had no level and no type of steps. All were at the normal rate, and 26 times the same chart was played again within 5 minutes.
- **Plays from before the end of August 2026 have no `musicRate`,** in any of their `leaderboards`. So a play without it is at a rate that nobody knows, and not at another one.
- **`/user/<id>/chart/<hash>/history`** has the plays of one chart. `/v1/retrieve-scores` takes up to 1,000 hashes and gives only the best scores of the player whose key it gets. Without a key
  it answers 401.

### How a play gets there

- **The site notes the time when the play arrives.** Only a client that says `wasPending` can give another one. DeadSync 0.6.1743 sends no time and no ID of its own.
- The same play sent twice within 30 days is saved once.
- **A login gives a key that can do all that the player can with the API,** also send scores. There is no key that can only read.
- A device gets the key by itself: it starts a login, shows a link, and asks until the player has allowed it. The link is good for 5 minutes.

### When the game sends a play again

Read in the source of DeadSync 0.6.1743.

- It saves the time of the file when it writes the score, at the end of the song, and sends the play after that.
- If sending fails, it tries 5 more times by itself, after 2, 4, 8, 16 and 32 seconds. So the last try starts about a minute after the first, and later if each one has to time out. It does this only while the page with the results is open.
- The player can also try again by hand.
- **What was not sent is only in memory.** It is gone when the game closes, or when the same player plays the same chart again. So no play is sent days later.
- **A play that is sent at once arrives about a second after the time in the file.** Checked with a session of more than 20 real plays. The judgments were the same on both sides.

### Not checked

- How late a play that was sent by hand arrives.
- If a player can delete a play, and what the lists show then.
