---
status: accepted
date: 2026-12-29
---

# ADR-0030: Rankings

## Context

- An indexer tells what there is to download. It does not tell what is good.
- Other sites do, and most of them have no files. We looked at these, without a login:

| Site                                       | Lists                                                               | Needs a login       |
| ------------------------------------------ | ------------------------------------------------------------------- | ------------------- |
| [ArrowCloud](https://arrowcloud.dance)     | About 320 packs by popularity, with plays and players for each week | No                  |
| [itgcontent.net](https://itgcontent.net)   | 300 step artists with a score. The latest packs of random songs     | No                  |
| [GrooveStats](https://www.groovestats.com) | The charts of the event ITL Online, with points for each            | 2025: no. 2026: yes |

- DeadSync shows the popular packs of ArrowCloud in its song browser.
- Agents and the web page need all of this in one form, with links to what the library has.

## Decision

### A site is an indexer, also without files

- **There is one resource for a site, `Indexer`.** On and off, the cookie, the state and the wait after a failure are the same for both kinds.
- **An indexer says if it has releases** ([ADR-0009](0009-indexers.md)). If it has rankings is not listed: one without lists has none.
  ListRankings for `indexers/-` shows what there is.

### Two resources

| Resource         | Is                                                 | Path                                       |
| ---------------- | -------------------------------------------------- | ------------------------------------------ |
| **Ranking**      | A list that a site publishes                       | `indexers/{id}/rankings/{id}`              |
| **RankingEntry** | One line in it: a pack, song, chart or step artist | `indexers/{id}/rankings/{id}/entries/{id}` |

- **All lists have this one form:** popular packs, an event with points, liked step artists, and a pack of random songs. `description` says what the order and the
  score mean.
- **A week and all time are two rankings.** So each number in an entry has one meaning, and no call needs a period.
  `period_days` says how many days a list counts, so that a client does not read it out of an ID or a name.
- **All entries of a ranking are of one type.**
- **An indexer reads all rankings of its site at once, with their entries,** because a site gives them in a few requests.
- **An entry has its own resource,** because a list can be long, and the usual question is a filter on it.

### From an entry to a song

- **A pack, song or chart is linked if the library has it.** The link is made at each read, so a new download shows at once. A pack is matched as for a release:
  by its name and number of songs. A chart has its hash, and is `unresolved_chart` if the library lacks it ([ADR-0013](0013-api.md)).
- **`releases` says where to get it,** from all indexers that are on. So the best packs that we lack, and can get, are one call.
  - Grooverr asks each indexer once for its full list of packs, and saves it. It does not search for each entry.
  - A pack is found by its name. For a song or a chart, it is the pack that it is in, if the site names it.
  - If an indexer fails, the entries are still there, and `unreachable` names it.
- **A step artist has no resource** ([ADR-0022](0022-api-schema.md#songs-and-charts)). The name goes into the filter `has_step_artist()`.

| Question                                        | Calls                                                                                 |
| ----------------------------------------------- | ------------------------------------------------------------------------------------- |
| Which popular packs can we get?                 | ListRankingEntries with `pack == null && size(releases) > 0`, then CreateDownload     |
| Which charts of an event can I play at level 9? | ListRankingEntries with `chart != null && level == 9`                                 |
| What do we have of a liked step artist?         | ListRankingEntries, then ListCharts with `has_step_artist("...")`                     |
| Which songs of a random pack do we have?        | ListRankings with `entry_type == "SONG"`, then ListRankingEntries with `song != null` |

### Only to look at

- **Nothing is downloaded because of a ranking,** as in [ADR-0009](0009-indexers.md).
- **No filter of songs or charts knows rankings.** They come from a site, which can be slow or down. A person or an
  agent puts the songs on a playlist.
- **Rankings are saved as releases are,** and asked again after the same time ([ADR-0009](0009-indexers.md#saved-answers)). They are an answer of a site, and never part
  of the library.

### No data about players

- **Grooverr does not read names or scores of players on these sites,** and no field can hold them. It asks for no leaderboard and no list of plays.
- Step artists are credited in the files that they publish, so their names stay.
- **A site that needs a login uses the cookie of its indexer.** Grooverr does not take the API key of a player: the key can send scores in their name, and the file with it is
  never opened ([ADR-0005](0005-player-data.md)).

## Alternatives considered

### A resource of its own for sites that rank

- It would repeat on and off, cookie, state, problems and test. And a site that has both would be there twice, with two states.

### Fields on Release, such as its popularity

- Then a list can hold only what an indexer offers. The sites that rank know charts and people, and often packs that no indexer of ours has.

### A type for each list, such as `EVENT` or `POPULAR`

- No client does something else because of it. The name and the description say it to a person and to an agent.

### `in_ranking()` in the filter of songs

- "All of this event" would follow the site by itself. It lets a site decide what the game shows. It can come later, from a saved copy that a
  person asks for.

### All lists in one call

- Simple for one screen. But an event has hundreds of charts, and most calls want one list.

## Consequences

- A new list from a site that Grooverr knows needs only its reader.
- A score has a meaning only inside its ranking. Two lists cannot be compared by number.
- A pack with another name on the ranking site is not linked: it shows as one that we do not have and cannot get. A client can still search for it.
- An indexer must be able to give its full list of packs in a few requests. StepManiaOnline and Zenius -I- vanisher give it in one.
