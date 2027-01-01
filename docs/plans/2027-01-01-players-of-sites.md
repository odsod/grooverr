---
status: done
done: 2027-01-01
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

- New: [`IndexerPlayer`](../../proto/grooverr/v1/indexer_player.proto) and [its service](../../proto/grooverr/v1/indexer_player_service.proto), with Get, List, Update and Refresh.
- New: [`IndexerPlay`](../../proto/grooverr/v1/indexer_play.proto) and [its service](../../proto/grooverr/v1/indexer_play_service.proto), with Get and List.
- `Player` gets `indexer_players`, and `Play` gets `from_game`, `indexers` and `receive_time`.
- `Indexer.provides` gets `PLAYERS`, and `Problem` the reason `INDEXER_PLAYER_MISSING`.
- ListPublications and ListPublicationSongs get `played_by()` in the filter.

### Out

- Any other site. [BoogieStats](../research/boogiestats.md) fits best, and needs the permission of its author first.
- An order by how many of the monitored players play a song.
- Judgments and grades in `IndexerPlay`. Its table has them, because a `Play` needs them.
- A list of players for each user.
- Plays of courses from a site.

## Steps

Each step is a commit that works by itself. It also corrects the documents that it makes wrong.

1. **Schema.** The resource, its service and the fields above. In the same commit: the order and the tables of ADR-0022, and `order` in `buf-plugin-grooverr`, which a test compares.
2. **Reader.** ArrowCloud finds players by name, and reads the plays of one, page by page. `provides` in ADR-0009.
3. **Worker and tables.** First reading, daily reading, the check by number, and what happens when nobody chooses a player any more. ADR-0021 and ADR-0028.
4. **Plays.** ADR-0048: one `Play` from several records, and DeletePlay that remembers. The table of the cases there is the list of tests.
5. **Catalogue.** ListIndexerPlays and `played_by()`. ADR-0037 says that plays are only counted, which is then not the only use.
6. **Page.** Link in the settings of a player. In Discover a tab for players, with search and what they played last. ADR-0033.
7. **Guides.** How to link, and that the key stays in the game.

## Tests

- **All data in the repo is made up.** No answer of a site with a real player goes into it, because the repo is public.
- While we develop, a player with many plays on the site is the source for a test player. Its pages are read once, slowly, and kept outside of the repo.
- Copies of such plays as score files, with times a little off, test that they become one `Play`. Real plays must confirm it.

## Open questions

- **How far apart can the two times be?** About a second for more than 20 real plays that were sent at once. Two equal plays in a row, a late one and one that was never
  sent are tested with made-up plays only.
- **How late can a play be sent by hand?** The game [tries again for about a minute](../research/arrowcloud.md#when-the-game-sends-a-play-again) by itself.
- **What are the plays without a result?** They seem to be failed plays, and plays at another rate.
- **Are the judgments of ArrowCloud and of the file always the same?** They were for all of those real plays.
- **How many pages a minute is kind to ArrowCloud?** One page of 100 plays is up to 1 MB.

## Done when

- The new acceptance criteria of both PRDs pass: AC-16 to AC-22 of players, and AC-30 to AC-35 of discovery.
- Real plays that are in the game and on ArrowCloud are each one `Play`.

## Progress log

- 2027-01-01: Plan written.
- 2027-01-01: Schema written, for review. No code is generated from it yet.
- 2027-01-01: Schema accepted. Steps 1 to 5 are built, and tested against a made-up site.
- 2027-01-01: Steps 6 and 7 are built. The page has no button to delete a play yet, so nothing there says that the copy on the site stays. Left: real plays must confirm the limit of ADR-0048.
- 2027-01-01: A session of real plays is in the game and on ArrowCloud, and each is one `Play`. Late plays have tests with made-up data.
