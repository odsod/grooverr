---
status: accepted
date: 2027-01-01
---

# ADR-0048: One play from several records

## Context

- The game writes a file for each dance, and can also send it to a site such as ArrowCloud. Then there are two records of one dance, and both come to Grooverr
  ([ADR-0046](0046-players-of-sites.md)).
- No ID joins them. The game sends none, and the site gives one of its own.
- Their times differ. The file has the time of the play. The site has the time when it received it, which is later: by seconds, or by minutes if the game had to try again. DeadSync forgets a play that it could not send
  ([research](../research/arrowcloud.md#when-the-game-sends-a-play-again)).
- They come in any order: the site can be read before the file is synced, and a link can bring years of old plays.

## Decision

**A `Play` is one dance. Grooverr makes it from all records of that dance, and the records alone decide the answer.**

| Record             | Is                                          | Has                                                     | Home      |
| ------------------ | ------------------------------------------- | ------------------------------------------------------- | --------- |
| **Score file**     | What the game wrote                         | `play_time`, all values                                 | The files |
| **Play on a site** | What a linked site lists, a `SitePlay`      | `receive_time`, the ID of the site, most values or none | Database  |
| **Deleted play**   | What DeletePlay remembers, so it stays away | Chart, rate, judgments, and the time that the play had  | Database  |

### Two times, two names

- **`play_time` is when it was danced,** and only the game knows it. **`receive_time` is when a site received it.** No field has one in place of the other.
- A play from a file has a `play_time`. One that a site has too, or only a site, has a `receive_time`: that of the site that received it first.
- **Where one time is needed,** such as for the order of a list, the day in the page and the last play in PlayerStats, it is `play_time`, or else `receive_time`. The page says when it is the
  second.

### When two records are the same dance

All of this must be so:

1. **The player is the same:** the site is one that this player is linked to.
2. **The chart and the music rate are the same.** A rate that a site does not say is no difference: ArrowCloud
   [has none for older plays](../research/arrowcloud.md).
3. **The judgments are the same.** A site can split Fantastic into two, so their sum counts. Percentages are not compared, because each side rounds in its own way.
4. **The times fit.** A site receives a play after it was danced, and not later than a limit. Before it, only as much as two clocks can differ. Two sites must have received it within the limit of each
   other.

- **A record of a site without judgments matches nothing,** and makes no `Play`. It stays a `SitePlay`.
- **The limit is 10 minutes after the dance, and 2 minutes before it.** The game tries again by itself for about a minute, and a person can do it by hand while the results show. The
  numbers are in the code. Real plays that were sent at once arrive in [about a second](../research/arrowcloud.md#when-the-game-sends-a-play-again). Late ones were only
  tested with made-up plays. If the limit is too short, such a play shows twice, and a user can delete one.

### One to one

- **A dance has at most one record of each source,** so a file takes at most one play of each site. Two equal plays in a row have two files and two plays on the site, and stay two.
- **If several fit, the closest times go together first.** If they are equally close, the older ones do.
- **If one side has more records, those that are left stay plays of their own.** Grooverr shows a dance twice rather than hide one that was real.

### What the play then says

| Records               | `play_time` | `receive_time` | `games`  | `sites`  | Values from             |
| --------------------- | ----------- | -------------- | -------- | -------- | ----------------------- |
| File                  | Set         | Not set        | The game | None     | File                    |
| File and site         | Set         | Set            | The game | The site | File                    |
| Site                  | Not set     | Set            | None     | The site | Site                    |
| Two sites             | Not set     | The first      | None     | Both     | The site of more weight |
| Any of these, deleted | No play     |                |          |          |                         |

- **The file wins,** because it says the most. If several games have one, that of the first game by `position` does. Between sites, the `priority` of the site decides. Values are never mixed.
- **The title is the one thing that comes from elsewhere.** The library has it for its songs. For others it is what a site says, because years of plays without a title help nobody.

### The ID

- **It is made from the chart and the time:** `play_time`, or else `receive_time`. If a site received two plays of a chart in the same millisecond, the second one also has the ID of the site in it. So a file always gives the same ID, also after the database is lost.
- **So an ID can change once:** when a site was read before the file came. Only the path changes: there is never a second play.

```mermaid
sequenceDiagram
  participant game as Game
  participant site as Site
  participant grooverr as Grooverr
  game->>site: the play, at once
  grooverr->>site: read new plays
  Note over grooverr: a Play with receive_time, without games
  game->>grooverr: the score file, when the sync brings it
  Note over grooverr: the same Play with play_time and the game, and the ID of the file
```

### When it is worked out

- **Again for each chart whose records changed:** a file came or went, a site was read, a link was made or taken away, or a play was deleted. It looks at all records of the player on that chart.
- **No decision is saved, only the records.** So the order in which they came makes no difference, and a better rule corrects old plays too.
- **Who changes a record only marks the chart,** in the same transaction. A [worker](0028-background-work.md) makes the plays again. A player comes before a play in the
  [order](0022-api-schema.md#order), so a link cannot do it itself. A change of files and DeletePlay do it at once.
- **A change of `priority` does not do it yet.** Only one site has players, so it makes no difference. The second one needs it.

### A deleted play

- **It matches by the same rule as the others.** So it hides the copy of a site that comes days later, or with a later link, but not another dance of the same chart.
- It takes one record of each source, as a play does. Deleting one of two equal plays leaves the other.

## Alternatives considered

### `play_time` with the time of the site

- One field less, and each play has it. But then it sometimes means something else, and a time that nobody measured shows as if it were a fact.

### Save which records belong together

- Quick to read, and an ID could stay. But then the order of arrival decides, a mistake stays for ever, and the database would know something that no record says.

### Keep the first ID

- A saved path would always work. But it needs a table that maps old to new, and after the database is lost the ID would change all the same.

### Show a play of a site only after some time

- Then the file has mostly come, and the ID rarely changes. But a play shows later for no reason that a person can see, and for old plays there is nothing to wait for.

### Match by time alone, or by judgments alone

- By time, a play of a friend on the same account, or the next try, can take its place. By judgments, two perfect plays of a chart years apart would be one.

### Let the game send its time or an ID

- It would be exact. But it is a change to DeadSync and to the site, and helps none of the plays that are there already.

## Consequences

- If a play was sent later than the limit allows, it shows twice. If the limit is too long, a play that only the site has can be taken for another with the same judgments. Some minutes are enough
  for DeadSync.
- Perfect plays are the weakest case, because their judgments are always the same. Only the time keeps them apart. It goes wrong only if one record is missing on each side.
- Without the database, deleted plays are forgotten. The file is gone, but a copy on a site comes back with the next link.
- Each client must handle a play without a `play_time`.
