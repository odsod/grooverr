---
status: done
done: 2026-12-31
design:
  - ../adr/0042-numbers-of-sites.md
  - ../adr/0037-one-catalogue.md
  - ../adr/0039-step-artists.md
  - ../prd/discovery.md
---

# Plan: Numbers of sites as fields

Issue: [#116](https://github.com/odsod/grooverr/issues/116)

## Goal

- A number that only one site measures is a field with the name of the site, on the pack or the step artist. `Ranking` and `RankingEntry` are gone.

## Scope

### Fields

| Resource          | Field                                                                        | Today                                               |
| ----------------- | ---------------------------------------------------------------------------- | --------------------------------------------------- |
| `Publication`     | `arrowcloud_popularity`                                                      | `score` of an entry                                 |
| `Publication`     | `arrowcloud_weekly_play_count`, `arrowcloud_weekly_player_count`             | `weekly_play_count`, and `player_count` of an entry |
| `Publication`     | `arrowcloud_weekly_play_counts`, `arrowcloud_weekly_player_counts`, 12 weeks | The same names without the site, in an entry        |
| `Publication`     | `etterna_online_play_count`                                                  | `play_count` of an entry, for only 200 packs        |
| `PublicationSong` | `arrowcloud_weekly_play_count`                                               | `weekly_play_count`                                 |
| `StepArtist`      | `itgcontent_score`                                                           | `score` of an entry                                 |
| `StepArtist`      | `arrowcloud_weekly_play_count`                                               | `publication_weekly_play_count`                     |
| `Event`           | `arrowcloud_weekly_play_count`                                               | `publication_weekly_play_count`                     |

- Each single number can be sorted and filtered by. The two lists of 12 weeks are only to look at.
- The numbers in the last two rows are sums of ours, over the packs of a step artist or an event. The comment of the field says so. They have the name of the site because
  they add up only its counts.

### What goes away

- `RankingService`, `RankingEntryService`, `Ranking`, `RankingEntry`, `ranking_entries`, `in_ranking()`, and `RANKINGS` of `Indexer.provides`.
- The tables `publication_ranking` and `step_artist_ranking`, `ranking.rs`, and the order that `in_ranking()` gives in `filter.rs`.
- The lists of random songs of itgcontent.net, the songs that came only from them, and AC-24.
- The filter "Top list", the order "As in the list", the column "Place", and "Place 3" in the details of a pack.

### How a site gives its numbers

- **`Indexer::rankings()` goes, and nothing new comes in its place.** The full list that a site gives, `all-packs`, also has `packs` and `step_artists`: a `Publication` or a
  `StepArtist` with only what the site knows. A pack there also has its ID at the site, and when it last changed.
- **Etterna Online already has the plays of each pack in its full list.** So one request less, and all of its packs have the number.
- ArrowCloud and itgcontent.net get a full list without releases. `RANKINGS` of `Indexer.provides` has no successor: itgcontent.net gives step artists.
- **The join copies the fields without a rule for each site,** because each field belongs to one site. It finds the publication by the release of the same site, else by name and number of
  songs.
- The IDs of a pack at the sites are saved with the publication. The plays, the charts and the songs of a pack are found by them.
- An old database keeps its charts and plays. The old answers of rankings go by themselves after 30 days.

### The page

- **Packs:** the orders "Most played", "Most players", "Popularity on ArrowCloud" and "Most played on Etterna Online".
- **Step artists:** the order "Score on itgcontent.net".
- An order of a site that is off is not offered.
- **The column of plays shows the number of the chosen order,** with its own heading, so a person sees why a row is where it is. On a phone, the line below the name has it.
- The details of a pack have one line for ArrowCloud and one for Etterna Online.
- **Songs say "Passed this week"** in place of "Plays this week", because the lists of ArrowCloud seem to leave out failed plays.

### Out

- A new number from a site that we read already, or a new site.
- GrooveStats. It knows few new packs, and has no number for a week ([research](../research/groovestats.md)).
- One number made of several sites.
- Players of a song or a step artist.

## Steps

One pull request. Each commit passes `mise run build`.

1. **Design:** a new ADR takes the place of ADR-0030, and keeps two of its rules: a site without files is an indexer too, and no data about players is read. Changes in
   ADR-0009, 0022, 0037 and 0039, the PRD and the domain model.
2. **Fields:** the schema, the readers of the three sites, the join, the lists and the guide for agents. The rankings are still there.
3. **Page:** orders, columns and details from the fields. The filter "Top list" goes.
4. **Removal:** all of "What goes away", with its tests. Tests of something that stays, such as a site that is down, move to the tests of publications.

## Open questions

- None.

## Done when

- `mise run build` and `mise run check:image` pass, and `mise run criteria` shows each criterion of the PRD as proven.
- `rg -i ranking` finds nothing in the schema, the code and the guides, but for other uses of the word.
- **Real sites:** each number is equal to that of its site for 10 packs and 10 step artists. A start with an old database asks for each list once, and for no charts or plays again.
- A site that is turned off takes only its own fields away.

## Progress log

Newest first.

- 2026-12-31: Checked with the real answers of the three sites: the numbers are the same, and the sums of step artists and events are right. If a site writes one step
  artist in two ways, the first score counts.
- 2026-12-31: Rankings are gone. A test with the name of AC-24 stays without it, because a preview still comes from the first site that works.
- 2026-12-31: The page shows two numbers of a pack: the one that the list is sorted by, and the first other one, both only of sites that are on. If ArrowCloud is off,
  the usual order is the next one that is there.
- 2026-12-31: The maintainer approved the design. ADR-0042 has it.
- 2026-12-31: The design was made twice, apart from each other, and joined: the full list of a site has its numbers, and there is no new kind of reading.
- 2026-12-31: GrooveStats is not a source, and [#73](https://github.com/odsod/grooverr/issues/73) is closed as not planned.
- 2026-12-31: The fields of the sums have no `publication_` before their name. Songs say "Passed this week".
