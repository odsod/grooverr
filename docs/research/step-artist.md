---
date: 2026-12-28
sources:
  - https://github.com/itgmania/itgmania
  - https://github.com/pnn64/deadsync
  - https://github.com/Simply-Love/Simply-Love-SM5
---

# Step artist

Studied 2026-12-28. Who made the steps of a chart, as simfiles say it. We have the three texts of
a chart as they are, and `has_step_artist()` looks in all of them.

- Nothing identifies a step artist: there is no ID, no list and no format.

## In simfiles

| Format | Where                                                                                 |
| ------ | ------------------------------------------------------------------------------------- |
| `.ssc` | `#CREDIT` of the chart. `#DESCRIPTION` and `#CHARTNAME` are beside it, for other text |
| `.sm`  | Only the description, the second value of `#NOTES`                                    |

- `#CREDIT` of a song is another tag: it is about the whole simfile.

## How they read it

- **ITGmania and DeadSync** take the one text of an `.sm` for all three: credit, description and chart name. So
  what their code gives for an `.sm` does not show what the file has.
- **Simply Love** shows each of the three that is not empty for 2 seconds, in the order credit, description, chart
  name. In a course it shows one text for each song: the description, or else the credit. A comment there says that the
  description is "where stepartists seem to put chart info".
- **DeadSync** does the same as Simply Love for a song, but shows a repeated text only once.

## In real files

A library of 56,805 charts:

- "Step artist" here is the credit in an `.ssc` and the description in an `.sm`.
- 34,686 have a step artist, with 3,520 different texts. 146 names have more than one spelling, only by capitals and
  marks.
- Some name several people, with `&`, `,`, `/` or `x` between them. Others are no person, such as `Copied from`.
- 7,688 have a description that differs from the step artist. Many are the techniques in the steps, such as
  `BR+ FS XO-`.
- 2,392 charts are there more than once, and 669 of them do not have the same step artist each time (or the
  same description, where there is no step artist).

In 3,652 `.ssc` files of the same collection, with 14,096 charts (some files are copies):

| Text          | Charts that have it |
| ------------- | ------------------- |
| `CREDIT`      | 10,295              |
| `DESCRIPTION` | 6,839               |
| `CHARTNAME`   | 5,317               |

- **2,559 charts, 18 in 100, have a chart name that differs from both others.** It is a short form of the step artist
  and slot (`Feraligatr SN`), the slot of another game (`EXPERT`), points of an event (`3600 pts`), or a rating
  (`Tech Rating: 5/10`).
- 90 charts have only a chart name.
- In an `.ssc` below version 0.74, ITGmania reads `DESCRIPTION` as the chart name. Only 2 of the files are that old.

## What follows

- No single field is the step artist, and no rule finds it in all files. The best is to show all texts, and to search in
  all of them.
- Texts are not people: one person has several spellings, and one text can name several people. To join them needs a
  list that somebody keeps, and there is none.
- The credit belongs to the steps in one song, not to the chart, because the same chart can have another one in
  another pack.

## Sources

- [NotesLoaderSM.cpp](https://github.com/itgmania/itgmania/blob/release/src/NotesLoaderSM.cpp) and
  [NotesLoaderSSC.cpp](https://github.com/itgmania/itgmania/blob/release/src/NotesLoaderSSC.cpp) of ITGmania
- `GetStepsCredit` in
  [SL-Helpers.lua](https://github.com/Simply-Love/Simply-Love-SM5/blob/itgmania-release/Scripts/SL-Helpers.lua)
- `deadsync-simfile/src/song.rs` and `step_artist_values` in `select_music.rs` of
  [DeadSync](https://github.com/pnn64/deadsync)
