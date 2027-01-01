---
status: draft
design:
  - ../adr/0046-players-of-sites.md
  - ../adr/0048-one-play-from-several-records.md
  - ../prd/players.md
  - ../prd/discovery.md
---

# Plan: Players of sites

## Goal

- A player links their player on ArrowCloud, and has the plays from there among their own, each once.
- Discover shows what chosen players of ArrowCloud play.

## Scope

### Schema

```proto
// A person on a site, such as ArrowCloud. Not a Player, who has a profile of the game here.
message IndexerPlayer {
  string path = 1;                // indexers/arrowcloud/players/{the ID of the site}
  string display_name = 2;        // The name on the site now
  State state = 3;                // CREATING, ACTIVE, UPDATING, FAILED. Not set if Grooverr does not read them
  repeated Problem problems = 4;
  string site_url = 5;
  string country = 6;             // Not set if the site does not say
  int32 play_count = 7;           // As the site counts
  Timestamp last_play_time = 8;
  bool monitored = 9;             // The only field that a client writes
  Timestamp read_time = 10;
}
```

| Method                 | Who    | Does                                                                                          |
| ---------------------- | ------ | --------------------------------------------------------------------------------------------- |
| `GetIndexerPlayer`     | Member | Gets one                                                                                      |
| `ListIndexerPlayers`   | Member | Those that Grooverr reads, or what the sites find for `search()`. Parent `indexers/-` for all |
| `UpdateIndexerPlayer`  | Editor | Sets `monitored`                                                                              |
| `RefreshIndexerPlayer` | Member | Reads new plays now                                                                           |

| Resource                         | Change                                                            |
| -------------------------------- | ----------------------------------------------------------------- |
| `Player`                         | `indexer_players`, at most one of each indexer, with UpdatePlayer |
| `Play`                           | `indexers` and `from_game`, both also in the filter               |
| `Indexer`                        | `PLAYERS` in `provides`                                           |
| `Publication`, `PublicationSong` | `played_by()` in the filter                                       |

### Out

- Any other site. [BoogieStats](../research/boogiestats.md) fits best, and needs the permission of its author first.
- Scores of monitored players, and an order by how many of them play a song.
- A list of players for each user.
- Plays of courses from a site.

## Steps

Each step is a commit that works by itself. It also corrects the documents that it makes wrong.

1. **Schema.** The resource, its service and the fields above. In the same commit: the order and the tables of ADR-0022, and `order` in `buf-plugin-grooverr`, which a test compares.
2. **Reader.** ArrowCloud finds players by name, and reads the plays of one, page by page. `provides` in ADR-0009.
3. **Worker and tables.** First reading, daily reading, the check by number, and what happens when nobody chooses a player any more. ADR-0021 and ADR-0028.
4. **Plays.** One `Play` from several records, and DeletePlay that remembers.
5. **Catalogue.** `played_by()`. ADR-0037 says that plays are only counted, which is then not the only use.
6. **Page.** Link in the settings of a player. In Discover a tab for players, with search. ADR-0033.
7. **Guides.** How to link, and that the key stays in the game.

## Tests

- **All data in the repo is made up.** No answer of a site with a real player goes into it, because the repo is public.
- While we develop, a player with many plays on the site is the source for a test player. Its pages are read once, slowly, and kept outside of the repo.
- Copies of such plays as score files, with times a little off, test that they become one `Play`. Real plays must confirm it.

## Open questions

- **How far apart can the two times be?** The game saves the play when it ends, and ArrowCloud notes when the play arrives. Measure it with at least 5 real plays, two of them on
  one chart in a row, and one that was sent late.
- **How late can a play be sent by hand?** The game [tries again for about a minute](../research/arrowcloud.md#when-the-game-sends-a-play-again) by itself.
- **What are the plays without a score?** They seem to be failed plays, and plays at another rate.
- **Are the judgments of ArrowCloud and of the file always the same?** ArrowCloud has two windows for Fantastic, and the file one count. Compare their sum.
- **How many pages a minute is kind to ArrowCloud?** One page of 100 plays is up to 1 MB.

## Done when

- The new acceptance criteria of both PRDs pass: AC-16 to AC-22 of players, and AC-30 to AC-35 of discovery.
- Real plays that are in the game and on ArrowCloud are each one `Play`.

## Progress log

- 2027-01-01: Plan written.
